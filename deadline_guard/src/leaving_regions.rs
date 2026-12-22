use std::fmt::Write as _;

use crate::mdp::Round;
use crate::network::Network;
use crate::schedulers::{build, Decision, Scheduler, State};

const POINTS_PER_AGE_AXIS: usize = 120;

pub fn leaving_regions(
    network: &Network,
    best: &Round,
    configuration: usize,
) -> Result<String, String> {
    if network.size != 2 || !(1..=2).contains(&configuration) {
        return Err(format!(
            "no leaving regions for configuration {configuration} of {}",
            network.name
        ));
    }
    let (current, other) = (configuration - 1, 2 - configuration);
    let guard = build(
        network,
        &format!("guard+deadline={}:round_trip", best.deadline),
    )?;
    let grid = &best.policy.grid;
    let ages = |class: usize| {
        let spacing = (grid.sizes[class] / POINTS_PER_AGE_AXIS).max(1);
        (1..grid.sizes[class])
            .step_by(spacing)
            .map(|cell| grid.age(cell))
    };
    let normalized = |class: usize, age: f64| network.weights[class] * age / best.deadline;
    let leaves = |decision| u8::from(matches!(decision, Decision::Reconfigure { .. }));

    let mut rows = String::from("current,other,mdp,guard\n");
    for current_age in ages(current) {
        for other_age in ages(other) {
            let mut ages = [other_age; 2];
            ages[current] = current_age;
            let state = State {
                configuration: current,
                queue_lengths: &[1, 1],
                ages: &ages,
                target: None,
                just_reconfigured: false,
            };
            let _ = writeln!(
                rows,
                "{:.6},{:.6},{},{}",
                normalized(current, current_age),
                normalized(other, other_age),
                leaves(best.policy.decide(&state)),
                leaves(guard.decide(&state))
            );
        }
    }
    Ok(rows)
}
