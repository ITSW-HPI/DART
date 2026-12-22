use std::sync::Arc;

use crate::network::Network;

use super::{Decision, Scheduler, State};

pub const MAX_CLASSES: usize = 3;

pub type Cells = [usize; MAX_CLASSES];

#[derive(Debug, Clone)]
pub struct AgeGrid {
    pub step: f64,
    pub sizes: Vec<usize>,
    pub strides: Vec<usize>,
}

impl AgeGrid {
    pub fn new(step: f64, sizes: Vec<usize>) -> Self {
        let mut strides = vec![1; sizes.len()];
        for class in 1..sizes.len() {
            strides[class] = strides[class - 1] * sizes[class - 1];
        }
        Self {
            step,
            sizes,
            strides,
        }
    }

    pub fn classes(&self) -> usize {
        self.sizes.len()
    }

    pub fn points(&self) -> usize {
        self.sizes.iter().product()
    }

    pub fn index(&self, cells: &[usize]) -> usize {
        cells
            .iter()
            .zip(&self.strides)
            .map(|(cell, stride)| cell * stride)
            .sum()
    }

    pub fn cells(&self, index: usize) -> Cells {
        let mut cells = [0; MAX_CLASSES];
        let mut rest = index;
        for (cell, size) in cells.iter_mut().zip(&self.sizes) {
            *cell = rest % size;
            rest /= size;
        }
        cells
    }

    pub fn last_cell(&self, class: usize) -> usize {
        self.sizes[class] - 1
    }

    pub fn cell(&self, class: usize, jobs: usize, age: f64) -> usize {
        if jobs == 0 {
            0
        } else {
            ((age / self.step) as usize + 1).min(self.last_cell(class))
        }
    }

    pub fn age(&self, cell: usize) -> f64 {
        (cell as f64 - 0.5) * self.step
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    Wait,
    Serve,
    Reconfigure(u8),
}

#[derive(Clone)]
pub struct MdpPolicy {
    pub grid: AgeGrid,
    actions: Arc<Vec<Action>>,
    network: Network,
}

impl MdpPolicy {
    pub fn new(network: &Network, grid: AgeGrid, actions: Vec<Action>) -> Self {
        assert_eq!(actions.len(), network.size * grid.points());
        Self {
            grid,
            actions: Arc::new(actions),
            network: network.clone(),
        }
    }

    pub fn action(&self, configuration: usize, cells: &[usize]) -> Action {
        self.actions[configuration * self.grid.points() + self.grid.index(cells)]
    }

    fn beyond_grid(&self, state: &State<'_>) -> Decision {
        if state.jobs_wait_here() {
            return Decision::Serve;
        }
        match state.class_with_largest_weighted_age(&self.network.weights) {
            None => Decision::Idle,
            Some(class) => Decision::Reconfigure {
                to: self.network.next_hop(state.configuration, class),
                target: None,
            },
        }
    }
}

impl Scheduler for MdpPolicy {
    fn decide(&self, state: &State<'_>) -> Decision {
        let classes = 0..self.grid.classes();
        let mut cells: Cells = [0; MAX_CLASSES];
        for class in classes.clone() {
            cells[class] = self
                .grid
                .cell(class, state.queue_lengths[class], state.ages[class]);
        }
        if classes
            .clone()
            .any(|class| cells[class] == self.grid.last_cell(class))
        {
            return self.beyond_grid(state);
        }
        match self.action(state.configuration, &cells) {
            Action::Wait if state.is_empty() => Decision::Idle,
            Action::Serve if state.jobs_wait_here() => Decision::Serve,
            Action::Reconfigure(to) => Decision::Reconfigure {
                to: to as usize,
                target: None,
            },
            _ => Decision::Wait(self.grid.step),
        }
    }
}
