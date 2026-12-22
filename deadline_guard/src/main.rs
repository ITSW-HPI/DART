use std::path::Path;
use std::process::ExitCode;

use deadline_guard::network::Network;
use deadline_guard::simulation::Protocol;
use deadline_guard::statistics;
use deadline_guard::study::Study;

const USAGE: &str = "usage:
  deadline-guard study <study.toml> <results directory>
  deadline-guard simulate <scenario.toml> <scheduler>";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let result = match arguments[..] {
        ["study", file, results] => study(Path::new(file), Path::new(results)),
        ["simulate", scenario, scheduler] => simulate(Path::new(scenario), scheduler),
        _ => Err(USAGE.to_string()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn study(file: &Path, results: &Path) -> Result<(), String> {
    Study::load(file)?.run(results)
}

fn simulate(scenario: &Path, scheduler: &str) -> Result<(), String> {
    let network = Network::load(scenario)?;
    println!(
        "{}",
        statistics::simulate(&network, scheduler, &Protocol::default())?
    );
    Ok(())
}
