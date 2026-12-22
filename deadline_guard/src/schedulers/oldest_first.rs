use crate::network::Network;

use super::{Decision, Scheduler, State};

pub struct OldestFirst {
    network: Network,
}

impl OldestFirst {
    pub fn new(network: &Network) -> Self {
        Self {
            network: network.clone(),
        }
    }
}

impl Scheduler for OldestFirst {
    fn decide(&self, state: &State<'_>) -> Decision {
        match state.class_with_largest_weighted_age(&self.network.weights) {
            None => Decision::Idle,
            Some(class) if class == state.configuration => Decision::Serve,
            Some(class) => Decision::towards(&self.network, state.configuration, class),
        }
    }
}
