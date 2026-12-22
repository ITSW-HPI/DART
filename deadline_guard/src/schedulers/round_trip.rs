use crate::network::Network;

use super::{Decision, Scheduler, State, Tour};

pub struct RoundTrip {
    network: Network,
    order: Vec<usize>,
    positions: Vec<usize>,
}

impl RoundTrip {
    pub fn new(network: &Network) -> Self {
        let order = Tour::cheapest(network).order;
        let mut positions = vec![0; network.size];
        for (position, &configuration) in order.iter().enumerate() {
            positions[configuration] = position;
        }
        Self {
            network: network.clone(),
            order,
            positions,
        }
    }
}

impl Scheduler for RoundTrip {
    fn decide(&self, state: &State<'_>) -> Decision {
        let here = state.configuration;
        if let Some(target) = state.target.filter(|&target| target != here) {
            return Decision::towards(&self.network, here, target);
        }
        if state.jobs_wait_here() {
            return Decision::Serve;
        }
        let n = self.order.len();
        (1..n)
            .map(|step| self.order[(self.positions[here] + step) % n])
            .find(|&next| state.queue_lengths[next] > 0)
            .map_or(Decision::Idle, |next| {
                Decision::towards(&self.network, here, next)
            })
    }
}
