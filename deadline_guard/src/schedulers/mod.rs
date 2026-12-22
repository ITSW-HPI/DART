mod dartsim_schedulers;
mod deadline;
mod fast_tian;
mod forecast;
mod guard;
mod mdp_policy;
mod oldest_first;
mod registry;
mod round_trip;
mod tour;

pub use dartsim_schedulers::{DartsimScheduler, TIAN_LOOKAHEAD};
pub use deadline::Deadline;
pub use fast_tian::FastTian;
pub use guard::{Guard, GuardOptions};
pub use mdp_policy::{Action, AgeGrid, Cells, MdpPolicy, MAX_CLASSES};
pub use oldest_first::OldestFirst;
pub use registry::build;
pub use round_trip::RoundTrip;
pub use tour::Tour;

use crate::network::Network;

pub struct State<'a> {
    pub configuration: usize,
    pub queue_lengths: &'a [usize],
    pub ages: &'a [f64],
    pub target: Option<usize>,
    pub just_reconfigured: bool,
}

impl State<'_> {
    pub fn jobs_wait_here(&self) -> bool {
        self.queue_lengths[self.configuration] > 0
    }

    pub fn is_empty(&self) -> bool {
        self.queue_lengths.iter().all(|&jobs| jobs == 0)
    }

    pub fn at_target(&self) -> bool {
        self.target
            .map_or(true, |target| target == self.configuration)
    }

    pub fn class_with_largest_weighted_age(&self, weights: &[f64]) -> Option<usize> {
        (0..weights.len())
            .filter(|&class| self.queue_lengths[class] > 0)
            .map(|class| (class, weights[class] * self.ages[class]))
            .reduce(|best, next| if next.1 > best.1 { next } else { best })
            .map(|(class, _)| class)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Decision {
    Serve,
    Reconfigure { to: usize, target: Option<usize> },
    Wait(f64),
    Idle,
}

impl Decision {
    pub fn towards(network: &Network, from: usize, target: usize) -> Self {
        Self::Reconfigure {
            to: network.next_hop(from, target),
            target: Some(target),
        }
    }
}

pub trait Scheduler: Send {
    fn decide(&self, state: &State<'_>) -> Decision;

    fn job_completed(&mut self, _weighted_sojourn_time: f64) {}
}
