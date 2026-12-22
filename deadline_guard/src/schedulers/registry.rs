use crate::network::Network;

use super::{DartsimScheduler, Guard, GuardOptions, OldestFirst, RoundTrip, Scheduler};

pub fn build(network: &Network, name: &str) -> Result<Box<dyn Scheduler>, String> {
    Ok(match name {
        "dart" => Box::new(DartsimScheduler::dart(network)),
        "dvo" => Box::new(DartsimScheduler::dvo(network)),
        "tian" => Box::new(DartsimScheduler::tian(network)?),
        "tian_transit" => Box::new(DartsimScheduler::tian_with_transit(network)?),
        "round_trip" => Box::new(RoundTrip::new(network)),
        "oldest_first" => Box::new(OldestFirst::new(network)),
        _ => {
            let (guard, wrapped) = name
                .split_once(':')
                .ok_or_else(|| format!("unknown scheduler {name:?}"))?;
            Box::new(Guard::new(
                network,
                build(network, wrapped)?,
                guard_options(guard)?,
            ))
        }
    })
}

fn guard_options(text: &str) -> Result<GuardOptions, String> {
    let mut parts = text.split('+');
    if parts.next() != Some("guard") {
        return Err(format!("unknown scheduler {text:?}"));
    }
    let mut options = GuardOptions::default();
    for part in parts {
        match part.split_once('=').unwrap_or((part, "")) {
            ("risk", value) => options.risk = number(part, value, 0.5)?,
            ("deadline", value) => {
                options.fixed_deadline = Some(number(part, value, f64::INFINITY)?)
            }
            ("without_idle_position", "") => options.idle_position = false,
            ("scheduler_may_leave", "") => options.scheduler_may_leave = true,
            ("t1_passes_late_jobs", "") => options.t1_passes_late_jobs = true,
            ("without_t2", "") => options.t2 = false,
            ("without_t3", "") => options.t3 = false,
            ("local_condition", "") => options.local_condition = true,
            ("margin", "") => options.margin = true,
            ("without_further_late_jobs", "") => options.further_late_jobs = false,
            _ => return Err(format!("unknown guard option {part:?}")),
        }
    }
    Ok(options)
}

fn number(option: &str, value: &str, limit: f64) -> Result<f64, String> {
    match value.parse::<f64>() {
        Ok(number) if number > 0.0 && number < limit => Ok(number),
        _ => Err(format!("invalid guard option {option:?}")),
    }
}
