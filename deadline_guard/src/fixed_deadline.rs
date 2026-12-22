use crate::network::Network;
use crate::simulation::Protocol;
use crate::statistics::{simulate, Summary};

const START: f64 = 1.5;
const FACTOR: f64 = 0.94;
const MAX_STEPS: usize = 30;
const STOP_ABOVE_BEST: f64 = 1.15;
const SEED_OFFSET: u64 = 7919;

pub fn best_fixed_deadline(
    network: &Network,
    wrapped: &str,
    protocol: &Protocol,
) -> Result<Summary, String> {
    let guard = |deadline: f64| format!("guard+deadline={deadline}:{wrapped}");
    let p99 = |deadline: f64| -> Result<f64, String> {
        let summary = simulate(network, &guard(deadline), protocol)?;
        Ok(if summary.stable {
            summary.p99.mean
        } else {
            f64::INFINITY
        })
    };
    let best = |tried: &[(f64, f64)]| {
        *tried
            .iter()
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .expect("at least one try")
    };

    let mut tried = Vec::new();
    let mut deadline = START * simulate(network, wrapped, protocol)?.p99.mean;
    for _ in 0..MAX_STEPS {
        let value = p99(deadline)?;
        tried.push((deadline, value));
        if value > STOP_ABOVE_BEST * best(&tried).1 {
            break;
        }
        deadline *= FACTOR;
    }
    let (coarse, _) = best(&tried);
    for deadline in [coarse / FACTOR.sqrt(), coarse * FACTOR.sqrt()] {
        tried.push((deadline, p99(deadline)?));
    }

    let (deadline, _) = best(&tried);
    let fresh = Protocol {
        seed: protocol.seed + SEED_OFFSET,
        ..*protocol
    };
    Ok(Summary {
        deadline: Some(deadline),
        ..simulate(network, &guard(deadline), &fresh)?
    })
}
