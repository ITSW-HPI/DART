use std::collections::VecDeque;

use rand::{Rng, SeedableRng};
use rand_xoshiro::Xoshiro256PlusPlus;
use serde::Deserialize;

use crate::network::Network;
use crate::schedulers::{Decision, Scheduler, State};

const ARRIVALS: u64 = 1;
const SERVICES: u64 = 2;
const RECONFIGURATIONS: u64 = 3;
const MAX_DECISIONS_WITHOUT_PROGRESS: u32 = 100_000;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Protocol {
    pub horizon: f64,
    pub warmup: f64,
    pub replications: usize,
    pub seed: u64,
}

impl Default for Protocol {
    fn default() -> Self {
        Self {
            horizon: 1_000_000.0,
            warmup: 30_000.0,
            replications: 16,
            seed: 2027,
        }
    }
}

impl Protocol {
    fn observed(&self, start: f64, end: f64) -> f64 {
        (end.min(self.horizon) - start.max(self.warmup)).max(0.0)
    }

    pub fn observation_time(&self) -> f64 {
        self.horizon - self.warmup
    }
}

pub struct Replication {
    pub weighted_sojourn_times: Vec<f32>,
    pub serving: f64,
    pub reconfiguring: f64,
    pub idle: f64,
    pub jobs_left: usize,
}

struct Job {
    arrival: f64,
    work: f64,
}

pub fn replicate(
    network: &Network,
    scheduler: &mut dyn Scheduler,
    protocol: &Protocol,
    seed: u64,
) -> Replication {
    let n = network.size;
    let variability = network.variability;
    let mut arrival_streams: Vec<_> = (0..n).map(|i| stream(seed, ARRIVALS, i)).collect();
    let mut service_streams: Vec<_> = (0..n).map(|i| stream(seed, SERVICES, i)).collect();
    let mut reconfiguration_stream = stream(seed, RECONFIGURATIONS, 0);
    let mut interarrival_time = |i: usize| {
        unit_mean(&mut arrival_streams[i], variability.interarrival_cv) / network.arrival_rates[i]
    };

    let mut next_arrivals: Vec<f64> = (0..n).map(&mut interarrival_time).collect();
    let mut queues: Vec<VecDeque<Job>> = (0..n).map(|_| VecDeque::new()).collect();
    let mut queue_lengths = vec![0; n];
    let mut ages = vec![0.0; n];

    let mut time = 0.0;
    let mut configuration = 0;
    let mut target = Some(configuration);
    let mut just_reconfigured = false;
    let mut without_progress = 0;
    let mut result = Replication {
        weighted_sojourn_times: Vec::new(),
        serving: 0.0,
        reconfiguring: 0.0,
        idle: 0.0,
        jobs_left: 0,
    };

    loop {
        for i in 0..n {
            while next_arrivals[i] <= time {
                let work = unit_mean(&mut service_streams[i], variability.service_cv);
                queues[i].push_back(Job {
                    arrival: next_arrivals[i],
                    work,
                });
                next_arrivals[i] += interarrival_time(i);
            }
        }
        if time >= protocol.horizon {
            break;
        }
        for i in 0..n {
            queue_lengths[i] = queues[i].len();
            ages[i] = queues[i]
                .front()
                .map_or(0.0, |job| (time - job.arrival).max(0.0));
        }
        let state = State {
            configuration,
            queue_lengths: &queue_lengths,
            ages: &ages,
            target,
            just_reconfigured,
        };
        let next_arrival = next_arrivals.iter().copied().fold(f64::INFINITY, f64::min);
        let start = time;
        let decision = scheduler.decide(&state);
        match decision {
            Decision::Serve => {
                let job = queues[configuration]
                    .pop_front()
                    .expect("a job waits at the current configuration");
                time += job.work / network.service_rates[configuration];
                let weighted_sojourn_time = network.weights[configuration] * (time - job.arrival);
                scheduler.job_completed(weighted_sojourn_time);
                if time >= protocol.warmup && time <= protocol.horizon {
                    result
                        .weighted_sojourn_times
                        .push(weighted_sojourn_time as f32);
                }
                result.serving += protocol.observed(start, time);
            }
            Decision::Reconfigure {
                to,
                target: new_target,
            } => {
                while configuration != to {
                    let hop = network.next_hop(configuration, to);
                    time += network.topology.sample_time(
                        configuration,
                        hop,
                        &mut reconfiguration_stream,
                    );
                    configuration = hop;
                }
                result.reconfiguring += protocol.observed(start, time);
                target = new_target;
            }
            Decision::Wait(duration) => {
                time = (time + duration).min(next_arrival);
                result.idle += protocol.observed(start, time);
            }
            Decision::Idle => {
                time = next_arrival;
                result.idle += protocol.observed(start, time);
            }
        }
        just_reconfigured = matches!(decision, Decision::Reconfigure { .. });
        without_progress = if time == start {
            without_progress + 1
        } else {
            0
        };
        assert!(
            without_progress < MAX_DECISIONS_WITHOUT_PROGRESS,
            "the scheduler makes no progress at time {time}"
        );
    }
    result.jobs_left = queues.iter().map(VecDeque::len).sum();
    result
}

pub fn replication_seed(seed: u64, replication: usize) -> u64 {
    seed.wrapping_add(replication as u64)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

fn stream(seed: u64, purpose: u64, index: usize) -> Xoshiro256PlusPlus {
    let mut z = seed
        ^ purpose.wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (index as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    Xoshiro256PlusPlus::seed_from_u64(z ^ (z >> 31))
}

fn unit_exponential<R: Rng>(rng: &mut R) -> f64 {
    -(1.0 - rng.gen::<f64>()).ln()
}

fn unit_mean<R: Rng>(rng: &mut R, cv: f64) -> f64 {
    if cv == 1.0 {
        return unit_exponential(rng);
    }
    if cv == 0.0 {
        return 1.0;
    }
    let squared_cv = cv * cv;
    let p = 0.5 * (1.0 + ((squared_cv - 1.0) / (squared_cv + 1.0)).sqrt());
    if rng.gen::<f64>() < p {
        unit_exponential(rng) / (2.0 * p)
    } else {
        unit_exponential(rng) / (2.0 * (1.0 - p))
    }
}

#[cfg(test)]
mod tests {
    use super::{stream, unit_mean};

    #[test]
    fn draws_have_unit_mean_and_the_requested_cv() {
        for cv in [0.0f64, 1.0, 2.0, 4.0] {
            let mut rng = stream(7, 1, 0);
            let n = 2_000_000;
            let draws: Vec<f64> = (0..n).map(|_| unit_mean(&mut rng, cv)).collect();
            let mean = draws.iter().sum::<f64>() / n as f64;
            let variance = draws.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n as f64;
            assert!((mean - 1.0).abs() < 0.01, "cv {cv}: mean {mean}");
            assert!(
                (variance.sqrt() - cv).abs() < 0.03 * cv.max(1.0),
                "cv {cv}: {}",
                variance.sqrt()
            );
        }
    }
}
