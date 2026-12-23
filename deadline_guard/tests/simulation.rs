use std::path::{Path, PathBuf};

use dartsim::config::Config;
use dartsim::simulation::run_parallel;
use dartsim::stats::Aggregate;
use deadline_guard::mdp::{MdpOptions, MdpSearch};
use deadline_guard::network::Network;
use deadline_guard::simulation::Protocol;
use deadline_guard::statistics::simulate;

fn path(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)
}

#[test]
fn agrees_with_the_published_simulator() {
    let protocol = Protocol {
        horizon: 200_000.0,
        ..Protocol::default()
    };
    for scenario in ["A_bridge", "C_return_trap"] {
        let file = path(&format!("../scenarios/stress/{scenario}.toml"));
        let network = Network::load(&file).unwrap();
        for (scheduler, policy) in [
            ("dart", "kind = \"dart\""),
            ("dvo", "kind = \"dvo\""),
            ("tian", "kind = \"tian\"\nk = 4"),
            ("tian_transit", "kind = \"tian_transit\"\nk = 4"),
        ] {
            let text = format!(
                "{}\n[simulation]\nhorizon = {:?}\nwarmup = {:?}\nn_replications = {}\nseed = {}\n\n[policy]\n{policy}\n",
                std::fs::read_to_string(&file).unwrap(),
                protocol.horizon,
                protocol.warmup,
                protocol.replications,
                protocol.seed
            );
            let config_file =
                std::env::temp_dir().join(format!("deadline_guard_{scenario}_{scheduler}.toml"));
            std::fs::write(&config_file, text).unwrap();
            let published = run_parallel(&Config::load(&config_file).unwrap());
            let index = Aggregate::pct_idx(0.99);
            let (p99, half_width) = (
                published.weighted_sojourn_pct_mean[index],
                published.weighted_sojourn_pct_ci95[index],
            );

            let summary = simulate(&network, scheduler, &protocol).unwrap();
            assert!(
                (summary.p99.mean - p99).abs() <= 1.5 * (summary.p99.half_width + half_width),
                "{scheduler} on {scenario}: {} instead of {p99}",
                summary.p99.mean
            );
        }
    }
}

#[test]
fn reproduces_the_stored_results() {
    let results = std::fs::read_to_string(path("results/comparison.csv")).unwrap();
    let network = Network::load(&path("scenarios/small/two_equal_time2.toml")).unwrap();
    for scheduler in ["dart", "guard:dart", "guard:round_trip"] {
        let row = results
            .lines()
            .map(|line| line.split(',').collect::<Vec<_>>())
            .find(|row| row[0] == network.name && row[1] == scheduler)
            .unwrap();
        let stored: f64 = row[8].parse().unwrap();
        let summary = simulate(&network, scheduler, &Protocol::default()).unwrap();
        assert!(
            (summary.p99.mean / stored - 1.0).abs() < 1e-3,
            "{scheduler}: {} instead of {stored}",
            summary.p99.mean
        );
    }
}

#[test]
fn class_shares_follow_the_arrival_rates_and_sum_to_one() {
    let network = Network::load(&path("scenarios/small/two_loads9to1_time2.toml")).unwrap();
    let classes = simulate(&network, "dart", &Protocol::default())
        .unwrap()
        .classes;
    let total_rate: f64 = network.arrival_rates.iter().sum();
    for (shares, rate) in classes.iter().zip(&network.arrival_rates) {
        assert!((shares.jobs - rate / total_rate).abs() < 0.001);
    }
    let above_p99: f64 = classes.iter().map(|shares| shares.jobs_above_p99).sum();
    assert!((above_p99 - 1.0).abs() < 1e-9);
    assert!(classes[1].jobs_above_p99 > 0.95);
}

#[test]
fn mdp_policy_has_a_lower_p99_than_the_guard() {
    let network = Network::load(&path("scenarios/small/two_loads9to1_time2.toml")).unwrap();
    let protocol = Protocol {
        horizon: 200_000.0,
        ..Protocol::default()
    };
    let options = MdpOptions {
        cells_per_deadline: 40.0,
        ..MdpOptions::default()
    };
    let guard = simulate(&network, "guard:dart", &protocol)
        .unwrap()
        .p99
        .mean;
    let mdp = MdpSearch::new(&network, &options, &protocol, guard)
        .unwrap()
        .map(|round| round.summary.p99.mean)
        .fold(f64::INFINITY, f64::min);
    assert!(mdp < guard, "{mdp} against {guard}");
}
