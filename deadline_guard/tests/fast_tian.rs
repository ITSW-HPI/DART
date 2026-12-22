use dartsim::dist::all_pairs_shortest_paths;
use dartsim::policy::{tian, DecisionContext, Router, SystemView, TianRouter};
use dartsim::topology::{SwitchoverDistribution, Topology};
use deadline_guard::schedulers::{FastTian, TIAN_LOOKAHEAD};
use rand::{Rng, SeedableRng};
use rand_xoshiro::Xoshiro256PlusPlus;
use rayon::prelude::*;

const SYSTEMS: usize = 1_000;
const STATES_PER_SYSTEM: usize = 60;

fn random_system(rng: &mut Xoshiro256PlusPlus, n: usize) -> SystemView {
    let integers = rng.gen_bool(0.5);
    let value = |rng: &mut Xoshiro256PlusPlus, low: f64, high: f64| {
        let value: f64 = rng.gen_range(low..high);
        if integers {
            value.ceil()
        } else {
            value
        }
    };
    let equal_weights = rng.gen_bool(0.5);
    let weights = (0..n)
        .map(|_| {
            if equal_weights {
                1.0
            } else {
                value(rng, 0.2, 8.0)
            }
        })
        .collect();
    let service_rates: Vec<f64> = (0..n)
        .map(|_| {
            if rng.gen_bool(0.5) {
                1.0
            } else {
                value(rng, 0.5, 3.0)
            }
        })
        .collect();
    let load: f64 = rng.gen_range(0.2..0.97);
    let shares: Vec<f64> = (0..n).map(|_| rng.gen_range(0.1..1.0)).collect();
    let total: f64 = shares.iter().sum();
    let arrival_rates = (0..n)
        .map(|i| load * shares[i] / total * service_rates[i])
        .collect();

    let density = rng.gen_range(0.0..1.0);
    let mut time = |i: usize, j: usize| {
        if i == j {
            0.0
        } else if j == (i + 1) % n || rng.gen_bool(density) {
            value(rng, 0.1, 12.0)
        } else {
            -1.0
        }
    };
    let times: Vec<Vec<f64>> = (0..n)
        .map(|i| (0..n).map(|j| time(i, j)).collect())
        .collect();
    let topology = Topology::from_matrix_with(&times, SwitchoverDistribution::Deterministic);
    let paths = all_pairs_shortest_paths(&topology);
    SystemView::new(weights, service_rates, arrival_rates, paths, topology)
}

fn copy(system: &SystemView) -> SystemView {
    SystemView::new(
        system.weights.clone(),
        system.service_rates.clone(),
        system.arrival_rates.clone(),
        system.paths.clone(),
        system.topology.clone(),
    )
}

fn published(system: &SystemView) -> TianRouter {
    TianRouter::new(
        copy(system),
        TIAN_LOOKAHEAD,
        tian::DEFAULT_EPSILON,
        tian::DEFAULT_MAX_SEQUENCES,
    )
}

fn fast(system: &SystemView, transit_reluctance: Option<f64>) -> FastTian {
    FastTian::new(copy(system), TIAN_LOOKAHEAD, transit_reluctance).unwrap()
}

#[test]
fn takes_the_decisions_of_the_published_router() {
    (0..SYSTEMS).into_par_iter().for_each(|number| {
        let mut rng = Xoshiro256PlusPlus::seed_from_u64(number as u64);
        let n = 2 + number % 9;
        let system = random_system(&mut rng, n);
        let pairs = [
            (published(&system), fast(&system, None)),
            (
                published(&system).with_transit_service(tian::DEFAULT_ETA),
                fast(&system, Some(tian::DEFAULT_ETA)),
            ),
        ];
        for _ in 0..STATES_PER_SYSTEM {
            let longest_queue = [2, 6, 40][rng.gen_range(0..3)];
            let empty = rng.gen_range(0.0..0.9);
            let queue_lengths: Vec<usize> = (0..n)
                .map(|_| {
                    if rng.gen_bool(empty) {
                        0
                    } else {
                        rng.gen_range(0..=longest_queue)
                    }
                })
                .collect();
            let current = rng.gen_range(0..n);
            let locked_target = rng.gen_bool(0.5).then(|| rng.gen_range(0..n));
            let context = DecisionContext {
                locked_target,
                ages: None,
                server_just_arrived: false,
            };
            for (published, fast) in &pairs {
                assert_eq!(
                    published.decide(current, &queue_lengths, context),
                    fast.decide(current, &queue_lengths, context),
                    "system {number} at configuration {current} with queues {queue_lengths:?}"
                );
            }
        }
    });
}
