use std::fmt;

use rayon::prelude::*;

use crate::network::Network;
use crate::schedulers::{build, Scheduler};
use crate::simulation::{replicate, replication_seed, Protocol};

const STUDENT_T_95: [f64; 31] = [
    f64::NAN,
    12.706,
    4.303,
    3.182,
    2.776,
    2.571,
    2.447,
    2.365,
    2.306,
    2.262,
    2.228,
    2.201,
    2.179,
    2.160,
    2.145,
    2.131,
    2.120,
    2.110,
    2.101,
    2.093,
    2.086,
    2.080,
    2.074,
    2.069,
    2.064,
    2.060,
    2.056,
    2.052,
    2.048,
    2.045,
    2.042,
];
const NORMAL_95: f64 = 1.96;
const MAX_SHARE_OF_JOBS_LEFT: f64 = 0.02;

#[derive(Debug, Clone, Copy)]
pub struct Estimate {
    pub mean: f64,
    pub half_width: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct ClassShares {
    pub jobs: f64,
    pub jobs_above_p99: f64,
}

#[derive(Debug, Clone)]
pub struct Summary {
    pub scenario: String,
    pub scheduler: String,
    pub deadline: Option<f64>,
    pub stable: bool,
    pub mean: f64,
    pub p50: f64,
    pub p90: f64,
    pub p95: f64,
    pub p99: Estimate,
    pub p999: Estimate,
    pub serving: f64,
    pub reconfiguring: f64,
    pub idle: f64,
    pub classes: Vec<ClassShares>,
}

impl Summary {
    pub const HEADER: &'static str = "scenario,scheduler,deadline,stable,mean,p50,p90,p95,p99,p99_ci95,p999,p999_ci95,serving,reconfiguring,idle";
    pub const CLASS_HEADER: &'static str =
        "scenario,scheduler,class,share_of_jobs,share_of_jobs_above_p99";

    pub fn csv_row(&self) -> String {
        format!(
            "{},{},{},{},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4}",
            self.scenario,
            self.scheduler,
            self.deadline
                .map_or(String::new(), |deadline| format!("{deadline:.4}")),
            self.stable,
            self.mean,
            self.p50,
            self.p90,
            self.p95,
            self.p99.mean,
            self.p99.half_width,
            self.p999.mean,
            self.p999.half_width,
            self.serving,
            self.reconfiguring,
            self.idle
        )
    }

    pub fn class_csv_rows(&self) -> String {
        self.classes
            .iter()
            .enumerate()
            .map(|(i, shares)| {
                format!(
                    "{},{},{},{:.5},{:.5}\n",
                    self.scenario,
                    self.scheduler,
                    i + 1,
                    shares.jobs,
                    shares.jobs_above_p99
                )
            })
            .collect()
    }
}

impl fmt::Display for Summary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "P99 {:.2} ± {:.2}, P99.9 {:.2} ± {:.2}, mean {:.2}, reconfiguring {:.1}% of the time{}",
            self.p99.mean,
            self.p99.half_width,
            self.p999.mean,
            self.p999.half_width,
            self.mean,
            100.0 * self.reconfiguring,
            if self.stable { "" } else { ", unstable" }
        )
    }
}

struct ClassCounts {
    jobs: usize,
    jobs_above_p99: usize,
}

struct RunStatistics {
    mean: f64,
    p50: f64,
    p90: f64,
    p95: f64,
    p99: f64,
    p999: f64,
    serving: f64,
    reconfiguring: f64,
    idle: f64,
    jobs_left: f64,
    classes: Vec<ClassCounts>,
}

pub fn simulate(
    network: &Network,
    scheduler: &str,
    protocol: &Protocol,
) -> Result<Summary, String> {
    build(network, scheduler)?;
    let build = || build(network, scheduler).expect("built before");
    Ok(evaluate(network, scheduler, &build, protocol))
}

pub fn evaluate(
    network: &Network,
    name: &str,
    build: &(dyn Fn() -> Box<dyn Scheduler> + Sync),
    protocol: &Protocol,
) -> Summary {
    let runs: Vec<RunStatistics> = (0..protocol.replications)
        .into_par_iter()
        .map(|replication| {
            let seed = replication_seed(protocol.seed, replication);
            let run = replicate(network, build().as_mut(), protocol, seed);
            let observed = protocol.observation_time();
            let mut times = run.weighted_sojourn_times.concat();
            times.sort_unstable_by(f32::total_cmp);
            let p99 = percentile(&times, 0.99);
            RunStatistics {
                mean: times.iter().map(|&x| x as f64).sum::<f64>() / times.len().max(1) as f64,
                p50: percentile(&times, 0.50),
                p90: percentile(&times, 0.90),
                p95: percentile(&times, 0.95),
                p99,
                p999: percentile(&times, 0.999),
                serving: run.serving / observed,
                reconfiguring: run.reconfiguring / observed,
                idle: run.idle / observed,
                jobs_left: run.jobs_left as f64,
                classes: run
                    .weighted_sojourn_times
                    .iter()
                    .map(|times| ClassCounts {
                        jobs: times.len(),
                        jobs_above_p99: times.iter().filter(|&&x| x as f64 > p99).count(),
                    })
                    .collect(),
            }
        })
        .collect();
    let estimate =
        |value: fn(&RunStatistics) -> f64| estimate(&runs.iter().map(value).collect::<Vec<_>>());
    let expected_arrivals = network.arrival_rates.iter().sum::<f64>() * protocol.observation_time();
    Summary {
        scenario: network.name.clone(),
        scheduler: name.to_string(),
        deadline: None,
        stable: estimate(|run| run.jobs_left).mean < MAX_SHARE_OF_JOBS_LEFT * expected_arrivals,
        mean: estimate(|run| run.mean).mean,
        p50: estimate(|run| run.p50).mean,
        p90: estimate(|run| run.p90).mean,
        p95: estimate(|run| run.p95).mean,
        p99: estimate(|run| run.p99),
        p999: estimate(|run| run.p999),
        serving: estimate(|run| run.serving).mean,
        reconfiguring: estimate(|run| run.reconfiguring).mean,
        idle: estimate(|run| run.idle).mean,
        classes: class_shares(&runs),
    }
}

fn class_shares(runs: &[RunStatistics]) -> Vec<ClassShares> {
    let shares = |count: fn(&ClassCounts) -> usize| -> Vec<f64> {
        let totals: Vec<usize> = (0..runs[0].classes.len())
            .map(|class| runs.iter().map(|run| count(&run.classes[class])).sum())
            .collect();
        let all = totals.iter().sum::<usize>() as f64;
        totals.iter().map(|&total| total as f64 / all).collect()
    };
    shares(|class| class.jobs)
        .into_iter()
        .zip(shares(|class| class.jobs_above_p99))
        .map(|(jobs, jobs_above_p99)| ClassShares {
            jobs,
            jobs_above_p99,
        })
        .collect()
}

fn percentile(sorted: &[f32], p: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let position = p * (sorted.len() as f64 - 1.0);
    let (below, above) = (position.floor() as usize, position.ceil() as usize);
    let fraction = position - below as f64;
    sorted[below] as f64 * (1.0 - fraction) + sorted[above] as f64 * fraction
}

fn estimate(values: &[f64]) -> Estimate {
    let n = values.len() as f64;
    let mean = values.iter().sum::<f64>() / n;
    if values.len() < 2 {
        return Estimate {
            mean,
            half_width: f64::NAN,
        };
    }
    let variance = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1.0);
    let t = STUDENT_T_95
        .get(values.len() - 1)
        .copied()
        .unwrap_or(NORMAL_95);
    Estimate {
        mean,
        half_width: t * variance.sqrt() / n.sqrt(),
    }
}
