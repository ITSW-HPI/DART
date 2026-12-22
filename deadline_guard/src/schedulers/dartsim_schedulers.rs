use dartsim::policy::{
    dart, tian, Action, DartRouter, DecisionContext, DvoRouter, Router, SystemView,
};

use crate::network::Network;

use super::{Decision, FastTian, Scheduler, State};

pub const TIAN_LOOKAHEAD: usize = 4;

pub struct DartsimScheduler {
    router: Box<dyn Router>,
}

impl DartsimScheduler {
    pub fn dart(network: &Network) -> Self {
        Self {
            router: Box::new(DartRouter::new(
                system_view(network),
                dart::DEFAULT_ALPHA,
                dart::DEFAULT_BETA,
            )),
        }
    }

    pub fn dvo(network: &Network) -> Self {
        Self {
            router: Box::new(DvoRouter::new(system_view(network))),
        }
    }

    pub fn tian(network: &Network) -> Result<Self, String> {
        Ok(Self {
            router: Box::new(FastTian::new(system_view(network), TIAN_LOOKAHEAD, None)?),
        })
    }

    pub fn tian_with_transit(network: &Network) -> Result<Self, String> {
        let router = FastTian::new(
            system_view(network),
            TIAN_LOOKAHEAD,
            Some(tian::DEFAULT_ETA),
        )?;
        Ok(Self {
            router: Box::new(router),
        })
    }
}

impl Scheduler for DartsimScheduler {
    fn decide(&self, state: &State<'_>) -> Decision {
        let context = DecisionContext {
            locked_target: state.target,
            ages: Some(state.ages),
            server_just_arrived: state.just_reconfigured,
        };
        match self
            .router
            .decide(state.configuration, state.queue_lengths, context)
        {
            Action::Serve => Decision::Serve,
            Action::MoveTo {
                target: to, lock, ..
            } => Decision::Reconfigure { to, target: lock },
            Action::Idle => Decision::Idle,
        }
    }
}

fn system_view(network: &Network) -> SystemView {
    SystemView::new(
        network.weights.clone(),
        network.service_rates.clone(),
        network.arrival_rates.clone(),
        network.paths.clone(),
        network.topology.clone(),
    )
}
