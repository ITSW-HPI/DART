use std::path::Path;

use dartsim::config as scenario;
use dartsim::dist::{all_pairs_shortest_paths, PathInfo};
use dartsim::topology::Topology;
use serde::Deserialize;

use crate::duration::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Variability {
    pub interarrival_cv: f64,
    pub service_cv: f64,
}

impl Default for Variability {
    fn default() -> Self {
        Self {
            interarrival_cv: 1.0,
            service_cv: 1.0,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Scenario {
    #[serde(default, rename = "meta")]
    _meta: scenario::Meta,
    system: scenario::System,
    arrivals: scenario::Arrivals,
    service: scenario::Service,
    priorities: scenario::Priorities,
    topology: scenario::TopologyConfig,
    #[serde(default)]
    variability: Variability,
}

#[derive(Clone)]
pub struct Network {
    pub name: String,
    pub size: usize,
    pub arrival_rates: Vec<f64>,
    pub service_rates: Vec<f64>,
    pub loads: Vec<f64>,
    pub weights: Vec<f64>,
    pub variability: Variability,
    pub topology: Topology,
    pub mean_times: Vec<Vec<f64>>,
    pub paths: PathInfo,
    pub path_durations: Vec<Vec<Duration>>,
}

impl Network {
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let name = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("scenario");
        Self::parse(name, &text).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn parse(name: &str, text: &str) -> Result<Self, String> {
        let file: Scenario = toml::from_str(text).map_err(|e| e.to_string())?;
        let size = file.system.n_queues;
        let (arrival_rates, service_rates) = (file.arrivals.rates, file.service.rates);
        let weights = file.priorities.weights;
        let mean_times = file.topology.switchover_times.clone();

        let one_per_class =
            |values: &Vec<f64>| values.len() == size && values.iter().all(|&value| value > 0.0);
        if ![&arrival_rates, &service_rates, &weights]
            .into_iter()
            .all(one_per_class)
        {
            return Err("rates and weights need one positive entry per class".into());
        }
        if mean_times.len() != size || mean_times.iter().any(|row| row.len() != size) {
            return Err("switchover_times needs one row and one column per configuration".into());
        }
        let loads: Vec<f64> = (0..size)
            .map(|i| arrival_rates[i] / service_rates[i])
            .collect();
        if loads.iter().sum::<f64>() >= 1.0 {
            return Err("the total load must be below one".into());
        }

        let family = file.topology.resolve_global_dist()?;
        let exceptions = file.topology.resolved_edge_overrides()?;
        let topology = Topology::from_matrix_with_overrides(&mean_times, family, &exceptions);
        let paths = all_pairs_shortest_paths(&topology);
        if paths
            .dist
            .iter()
            .flatten()
            .any(|distance| !distance.is_finite())
        {
            return Err("every configuration must be reachable from every other one".into());
        }

        let mut network = Self {
            name: name.to_string(),
            size,
            arrival_rates,
            service_rates,
            loads,
            weights,
            variability: Variability::default(),
            topology,
            mean_times,
            paths,
            path_durations: Vec::new(),
        };
        network.path_durations = (0..size)
            .map(|from| {
                (0..size)
                    .map(|to| network.path_duration(from, to))
                    .collect()
            })
            .collect();
        if network
            .path_durations
            .iter()
            .flatten()
            .any(|duration| !duration.variance.is_finite())
        {
            return Err("every reconfiguration time needs a finite variance".into());
        }
        network.with_variability(file.variability)
    }

    pub fn with_variability(mut self, variability: Variability) -> Result<Self, String> {
        let Variability {
            interarrival_cv,
            service_cv,
        } = variability;
        if !(interarrival_cv >= 1.0 && interarrival_cv.is_finite()) {
            return Err("interarrival_cv must be at least one".into());
        }
        if !(service_cv == 0.0 || service_cv >= 1.0 && service_cv.is_finite()) {
            return Err("service_cv must be zero or at least one".into());
        }
        self.variability = variability;
        Ok(self)
    }

    pub fn total_load(&self) -> f64 {
        self.loads.iter().sum()
    }

    pub fn distance(&self, from: usize, to: usize) -> f64 {
        self.paths.dist[from][to]
    }

    pub fn next_hop(&self, from: usize, to: usize) -> usize {
        self.paths.next_hop[from][to].expect("every configuration is reachable")
    }

    pub fn has_edge(&self, from: usize, to: usize) -> bool {
        from != to && self.mean_times[from][to] >= 0.0
    }

    fn path_duration(&self, from: usize, to: usize) -> Duration {
        let mut total = Duration::default();
        let mut at = from;
        while at != to {
            let next = self.next_hop(at, to);
            let mean = self.mean_times[at][next];
            let variance = self.topology.edge_distribution(at, next).std(mean).powi(2);
            total = total.then(if variance == 0.0 {
                Duration::constant(mean)
            } else {
                Duration::random(mean, variance)
            });
            at = next;
        }
        total
    }
}
