use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::fixed_deadline::best_fixed_deadline;
use crate::leaving_regions::leaving_regions;
use crate::mdp::{MdpOptions, MdpSearch, Round};
use crate::network::{Network, Variability};
use crate::simulation::Protocol;
use crate::statistics::{simulate, Summary};

const MDP: &str = "mdp";
const BEST_FIXED_DEADLINE: &str = "guard+best_fixed_deadline:";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Study {
    #[serde(skip)]
    name: String,
    #[serde(skip)]
    directory: PathBuf,
    scenarios: Vec<PathBuf>,
    schedulers: Vec<String>,
    #[serde(default)]
    without_mdp: Vec<String>,
    #[serde(default)]
    variants: BTreeMap<String, Variability>,
    #[serde(default)]
    leaving_regions: BTreeMap<String, usize>,
    #[serde(default)]
    shares_by_class: bool,
    #[serde(default)]
    simulation: Protocol,
    #[serde(default)]
    mdp: MdpOptions,
}

impl Study {
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let study: Self = toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        let name = path.file_stem().and_then(|stem| stem.to_str());
        Ok(Self {
            name: name.ok_or("the study file needs a name")?.to_string(),
            directory: path.parent().unwrap_or(Path::new(".")).to_path_buf(),
            ..study
        })
    }

    pub fn run(&self, results: &Path) -> Result<(), String> {
        let mut rows = format!("{}\n", Summary::HEADER);
        let mut class_rows = format!("{}\n", Summary::CLASS_HEADER);
        for network in self.networks()? {
            println!("{} (load {:.2})", network.name, network.total_load());
            let mut summaries = Vec::new();
            for scheduler in &self.schedulers {
                if scheduler == MDP && self.without_mdp.contains(&network.name) {
                    continue;
                }
                let summary = self.evaluate(&network, scheduler, &summaries, results)?;
                println!("  {scheduler}: {summary}");
                rows += &format!("{}\n", summary.csv_row());
                class_rows += &summary.class_csv_rows();
                summaries.push(summary);
            }
        }
        if self.shares_by_class {
            let file = results.join(format!("{}_classes.csv", self.name));
            write(&file, &class_rows)?;
        }
        write(&results.join(format!("{}.csv", self.name)), &rows)
    }

    fn networks(&self) -> Result<Vec<Network>, String> {
        let mut networks = Vec::new();
        for path in &self.scenarios {
            for file in scenario_files(&self.directory.join(path))? {
                let network = Network::load(&file)?;
                if self.variants.is_empty() {
                    networks.push(network);
                    continue;
                }
                for (suffix, &variability) in &self.variants {
                    let mut variant = network.clone().with_variability(variability)?;
                    variant.name = format!("{}_{suffix}", network.name);
                    networks.push(variant);
                }
            }
        }
        Ok(networks)
    }

    fn evaluate(
        &self,
        network: &Network,
        scheduler: &str,
        earlier: &[Summary],
        results: &Path,
    ) -> Result<Summary, String> {
        if let Some(wrapped) = scheduler.strip_prefix(BEST_FIXED_DEADLINE) {
            let best = best_fixed_deadline(network, wrapped, &self.simulation)?;
            return Ok(Summary {
                scheduler: scheduler.to_string(),
                ..best
            });
        }
        if scheduler != MDP {
            return simulate(network, scheduler, &self.simulation);
        }
        let best = self.solve_mdp(network, earlier)?;
        if let Some(&configuration) = self.leaving_regions.get(&network.name) {
            let file = results
                .join(&self.name)
                .join(format!("{}.csv", network.name));
            write(&file, &leaving_regions(network, &best, configuration)?)?;
        }
        Ok(Summary {
            deadline: Some(best.deadline),
            ..best.summary
        })
    }

    fn solve_mdp(&self, network: &Network, earlier: &[Summary]) -> Result<Round, String> {
        let lowest_p99 = earlier
            .iter()
            .filter(|summary| summary.stable)
            .map(|summary| summary.p99.mean)
            .reduce(f64::min)
            .ok_or("the MDP needs a stable scheduler before it in the list")?;
        let mut best: Option<Round> = None;
        for round in MdpSearch::new(network, &self.mdp, &self.simulation, lowest_p99)? {
            println!(
                "  {MDP} with deadline {:.2}, {} after {} sweeps: {}",
                round.deadline,
                if round.converged {
                    "converged"
                } else {
                    "stopped"
                },
                round.sweeps,
                round.summary
            );
            let lowest_p99 = best
                .as_ref()
                .map_or(f64::INFINITY, |best| best.summary.p99.mean);
            if round.summary.stable && round.summary.p99.mean < lowest_p99 {
                best = Some(round);
            }
        }
        best.ok_or_else(|| format!("no stable MDP policy for {}", network.name))
    }
}

fn scenario_files(path: &Path) -> Result<Vec<PathBuf>, String> {
    if !path.is_dir() {
        return Ok(vec![path.to_path_buf()]);
    }
    let entries = std::fs::read_dir(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut files: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|file| {
            file.extension()
                .is_some_and(|extension| extension == "toml")
        })
        .collect();
    files.sort();
    Ok(files)
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    let directory = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(directory).map_err(|e| format!("{}: {e}", directory.display()))?;
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}
