use dartsim::topology::SwitchoverDistribution;
use rayon::prelude::*;
use serde::Deserialize;

use crate::network::{Network, Variability};
use crate::schedulers::{Action, AgeGrid, Cells, MdpPolicy, MAX_CLASSES};
use crate::simulation::Protocol;
use crate::statistics::{evaluate, Summary};

const SWEEPS_PER_CHECK: usize = 200;
const PARALLEL_CHUNK: usize = 4096;
const TIE: f64 = 1e-12;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MdpOptions {
    pub cells_per_deadline: f64,
    pub max_step: f64,
    pub max_service_probability: f64,
    pub age_span: f64,
    pub tolerance: f64,
    pub max_sweeps: usize,
    pub max_rounds: usize,
    pub min_improvement: f64,
}

impl Default for MdpOptions {
    fn default() -> Self {
        Self {
            cells_per_deadline: 120.0,
            max_step: 1.0,
            max_service_probability: 0.5,
            age_span: 2.5,
            tolerance: 2e-3,
            max_sweeps: 200_000,
            max_rounds: 14,
            min_improvement: 0.005,
        }
    }
}

pub struct Round {
    pub deadline: f64,
    pub sweeps: usize,
    pub converged: bool,
    pub policy: MdpPolicy,
    pub summary: Summary,
}

pub struct MdpSearch<'a> {
    network: &'a Network,
    options: &'a MdpOptions,
    protocol: &'a Protocol,
    model: Model,
    values: Values,
    rounds: usize,
    next_deadline: Option<f64>,
}

impl<'a> MdpSearch<'a> {
    pub fn new(
        network: &'a Network,
        options: &'a MdpOptions,
        protocol: &'a Protocol,
        initial_deadline: f64,
    ) -> Result<Self, String> {
        let model = Model::new(network, options, initial_deadline)?;
        let values = model.zero_values();
        Ok(Self {
            network,
            options,
            protocol,
            model,
            values,
            rounds: 0,
            next_deadline: Some(initial_deadline),
        })
    }
}

impl Iterator for MdpSearch<'_> {
    type Item = Round;

    fn next(&mut self) -> Option<Round> {
        let deadline = self.next_deadline?;
        self.model.set_deadline(&self.network.weights, deadline);
        let (sweeps, converged) = self.model.iterate(&mut self.values, self.options);
        let policy = self.model.policy(self.network, &self.values);
        let summary = evaluate(
            self.network,
            "mdp",
            &|| Box::new(policy.clone()),
            self.protocol,
        );
        self.rounds += 1;
        let p99 = summary.p99.mean;
        let continues = p99 < deadline * (1.0 - self.options.min_improvement)
            && self.rounds < self.options.max_rounds;
        self.next_deadline = continues.then_some(p99);
        Some(Round {
            deadline,
            sweeps,
            converged,
            policy,
            summary,
        })
    }
}

struct Model {
    grid: AgeGrid,
    no_arrival: Vec<f64>,
    service_completion: Vec<f64>,
    late_jobs_per_step: Vec<f64>,
    first_late_cell: Vec<usize>,
    one_step: Period,
    edges: Vec<Edge>,
}

struct Edge {
    from: usize,
    to: usize,
    time: ReconfigurationTime,
}

enum ReconfigurationTime {
    Fixed(Period),
    Exponential { completion: f64 },
}

struct Period {
    steps: usize,
    oldest_job: Vec<Vec<f64>>,
}

struct Values {
    deciding: Vec<Vec<f64>>,
    serving: Vec<Vec<f64>>,
    reconfiguring: Vec<Vec<f64>>,
}

impl Period {
    fn new(steps: usize, no_arrival: &[f64]) -> Self {
        let distribution = |stay_empty: f64| {
            let arrival_at_cell =
                |cell: usize| stay_empty.powi((steps - cell) as i32) * (1.0 - stay_empty);
            std::iter::once(stay_empty.powi(steps as i32))
                .chain((1..=steps).map(arrival_at_cell))
                .collect()
        };
        Self {
            steps,
            oldest_job: no_arrival.iter().map(|&p| distribution(p)).collect(),
        }
    }
}

impl Values {
    fn arrays(&self) -> impl Iterator<Item = &Vec<f64>> {
        self.deciding
            .iter()
            .chain(&self.serving)
            .chain(&self.reconfiguring)
    }

    fn arrays_mut(&mut self) -> impl Iterator<Item = &mut Vec<f64>> {
        self.deciding
            .iter_mut()
            .chain(&mut self.serving)
            .chain(&mut self.reconfiguring)
    }

    fn subtract(&mut self, reference: f64) {
        for array in self.arrays_mut() {
            array.par_iter_mut().for_each(|value| *value -= reference);
        }
    }

    fn range_of_changes(&self, next: &Self) -> (f64, f64) {
        let wider = |a: (f64, f64), b: (f64, f64)| (a.0.min(b.0), a.1.max(b.1));
        let nothing = (f64::INFINITY, f64::NEG_INFINITY);
        self.arrays()
            .zip(next.arrays())
            .map(|(old, new)| {
                old.par_chunks(PARALLEL_CHUNK)
                    .zip(new.par_chunks(PARALLEL_CHUNK))
                    .map(|(old, new)| {
                        old.iter()
                            .zip(new)
                            .map(|(old, new)| (new - old, new - old))
                            .fold(nothing, wider)
                    })
                    .reduce(|| nothing, wider)
            })
            .fold(nothing, wider)
    }
}

impl Model {
    fn new(network: &Network, options: &MdpOptions, reference: f64) -> Result<Self, String> {
        if network.size > MAX_CLASSES {
            return Err(format!(
                "the MDP needs at most {MAX_CLASSES} configurations"
            ));
        }
        if network.variability != Variability::default() {
            return Err("the MDP needs exponential interarrival and service times".into());
        }
        let fastest_service = network.service_rates.iter().copied().fold(0.0, f64::max);
        let step = (reference / options.cells_per_deadline)
            .min(options.max_step)
            .min(options.max_service_probability / fastest_service);
        let no_arrival: Vec<f64> = network
            .arrival_rates
            .iter()
            .map(|rate| (-rate * step).exp())
            .collect();

        let mut edges = Vec::new();
        let mut longest = 0;
        for from in 0..network.size {
            for to in (0..network.size).filter(|&to| network.has_edge(from, to)) {
                let mean = network.mean_times[from][to];
                let time = match network.topology.edge_distribution(from, to) {
                    SwitchoverDistribution::Deterministic => {
                        let steps = ((mean / step).round() as usize).max(1);
                        longest = longest.max(steps);
                        ReconfigurationTime::Fixed(Period::new(steps, &no_arrival))
                    }
                    SwitchoverDistribution::Exponential => ReconfigurationTime::Exponential {
                        completion: (step / mean).min(1.0),
                    },
                    _ => {
                        return Err(
                            "the MDP needs fixed or exponential reconfiguration times".into()
                        )
                    }
                };
                edges.push(Edge { from, to, time });
            }
        }
        let cells =
            |weight: &f64| (options.age_span * reference / (weight * step)).ceil() as usize + 2;
        let sizes = network
            .weights
            .iter()
            .map(|weight| cells(weight).max(longest + 3))
            .collect();
        Ok(Self {
            grid: AgeGrid::new(step, sizes),
            service_completion: network
                .service_rates
                .iter()
                .map(|rate| (rate * step).min(1.0))
                .collect(),
            late_jobs_per_step: network
                .arrival_rates
                .iter()
                .map(|rate| rate * step)
                .collect(),
            first_late_cell: vec![usize::MAX; network.size],
            one_step: Period::new(1, &no_arrival),
            no_arrival,
            edges,
        })
    }

    fn set_deadline(&mut self, weights: &[f64], deadline: f64) {
        let first_late_cell =
            |weight: &f64| (deadline / (weight * self.grid.step) + 0.5).floor() as usize + 1;
        self.first_late_cell = weights.iter().map(first_late_cell).collect();
    }

    fn zero_values(&self) -> Values {
        let zeros = || vec![0.0; self.grid.points()];
        let reconfiguring = |edge: &Edge| match edge.time {
            ReconfigurationTime::Fixed(_) => Vec::new(),
            ReconfigurationTime::Exponential { .. } => zeros(),
        };
        Values {
            deciding: (0..self.grid.classes()).map(|_| zeros()).collect(),
            serving: (0..self.grid.classes()).map(|_| zeros()).collect(),
            reconfiguring: self.edges.iter().map(reconfiguring).collect(),
        }
    }

    fn iterate(&self, values: &mut Values, options: &MdpOptions) -> (usize, bool) {
        let (mut next, mut scratch) = (self.zero_values(), vec![0.0; self.grid.points()]);
        let (mut sweeps, mut converged) = (0, false);
        while sweeps < options.max_sweeps && !converged {
            self.sweep(values, &mut next, &mut scratch);
            sweeps += 1;
            if sweeps % SWEEPS_PER_CHECK == 0 {
                let (smallest, largest) = values.range_of_changes(&next);
                converged =
                    largest - smallest <= options.tolerance * (0.5 * (smallest + largest)).abs();
                next.subtract(next.deciding[0][0]);
            }
            std::mem::swap(values, &mut next);
        }
        (sweeps, converged)
    }

    fn policy(&self, network: &Network, values: &Values) -> MdpPolicy {
        let mut next = self.zero_values();
        self.sweep(values, &mut next, &mut vec![0.0; self.grid.points()]);
        let actions = (0..self.grid.classes()).flat_map(|configuration| {
            let mut actions = vec![Action::Wait; self.grid.points()];
            self.fill(&mut actions, |index, cells| {
                self.decide(configuration, index, cells, values, &next).1
            });
            actions
        });
        MdpPolicy::new(network, self.grid.clone(), actions.collect())
    }

    fn sweep(&self, current: &Values, next: &mut Values, after_departure: &mut [f64]) {
        for (class, serving) in next.serving.iter_mut().enumerate() {
            self.after_departure(class, &current.deciding[class], after_departure);
            let after_departure = &*after_departure;
            let completion = self.service_completion[class];
            self.fill(serving, |index, cells| {
                if cells[class] == 0 {
                    return f64::INFINITY;
                }
                let later = self.advance(index, cells, 1);
                let own_step = if cells[class] < self.grid.last_cell(class) {
                    self.grid.strides[class]
                } else {
                    0
                };
                let completed = 0.5
                    * (self.expected(after_departure, cells, later - own_step, &self.one_step)
                        + self.expected(after_departure, cells, later, &self.one_step));
                self.new_late_jobs(cells, 1)
                    + completion * completed
                    + (1.0 - completion)
                        * self.expected(&current.serving[class], cells, later, &self.one_step)
            });
        }
        for ((edge, old), new) in self
            .edges
            .iter()
            .zip(&current.reconfiguring)
            .zip(&mut next.reconfiguring)
        {
            let ReconfigurationTime::Exponential { completion } = edge.time else {
                continue;
            };
            self.fill(new, |index, cells| {
                let later = self.advance(index, cells, 1);
                self.new_late_jobs(cells, 1)
                    + completion
                        * self.expected(&current.deciding[edge.to], cells, later, &self.one_step)
                    + (1.0 - completion) * self.expected(old, cells, later, &self.one_step)
            });
        }
        let mut deciding = std::mem::take(&mut next.deciding);
        for (configuration, values) in deciding.iter_mut().enumerate() {
            self.fill(values, |index, cells| {
                self.decide(configuration, index, cells, current, next).0
            });
        }
        next.deciding = deciding;
    }

    fn decide(
        &self,
        configuration: usize,
        index: usize,
        cells: &Cells,
        current: &Values,
        next: &Values,
    ) -> (f64, Action) {
        let mut best = (next.serving[configuration][index], Action::Serve);
        for (edge, reconfiguring) in self.edges.iter().zip(&next.reconfiguring) {
            if edge.from != configuration {
                continue;
            }
            let value = match &edge.time {
                ReconfigurationTime::Exponential { .. } => reconfiguring[index],
                ReconfigurationTime::Fixed(period) => {
                    let later = self.advance(index, cells, period.steps);
                    let total = self.new_late_jobs(cells, period.steps)
                        + self.expected(&current.deciding[edge.to], cells, later, period);
                    let share = 1.0 / period.steps as f64;
                    total / period.steps as f64
                        + (1.0 - share) * current.deciding[configuration][index]
                }
            };
            if value < best.0 - TIE {
                best = (value, Action::Reconfigure(edge.to as u8));
            }
        }
        let later = self.advance(index, cells, 1);
        let wait = self.new_late_jobs(cells, 1)
            + self.expected(
                &current.deciding[configuration],
                cells,
                later,
                &self.one_step,
            );
        if wait < best.0 - TIE {
            best = (wait, Action::Wait);
        }
        best
    }

    fn fill<T: Send>(&self, array: &mut [T], value: impl Fn(usize, &Cells) -> T + Sync) {
        let row = self.grid.sizes[0];
        array
            .par_chunks_mut(row)
            .enumerate()
            .for_each(|(number, entries)| {
                let first = number * row;
                let mut cells = self.grid.cells(first);
                for (cell, entry) in entries.iter_mut().enumerate() {
                    cells[0] = cell;
                    *entry = value(first + cell, &cells);
                }
            });
    }

    fn new_late_jobs(&self, cells: &Cells, steps: usize) -> f64 {
        let classes = cells
            .iter()
            .zip(&self.first_late_cell)
            .zip(&self.late_jobs_per_step);
        let mut jobs = 0.0;
        for ((&cell, &late), &rate) in classes {
            if cell >= late {
                jobs += rate * steps as f64;
            } else if cell > 0 && cell + steps >= late {
                jobs += 1.0 + rate * (cell + steps - late) as f64;
            }
        }
        jobs
    }

    fn advance(&self, index: usize, cells: &Cells, steps: usize) -> usize {
        let classes = cells.iter().zip(&self.grid.sizes).zip(&self.grid.strides);
        let mut later = index;
        for ((&cell, &size), &stride) in classes {
            if cell > 0 {
                later += steps.min(size - 1 - cell) * stride;
            }
        }
        later
    }

    fn expected(&self, values: &[f64], cells: &Cells, index: usize, period: &Period) -> f64 {
        self.expected_from(0, values, cells, index, period)
    }

    fn expected_from(
        &self,
        first: usize,
        values: &[f64],
        cells: &Cells,
        index: usize,
        period: &Period,
    ) -> f64 {
        let Some(class) = (first..self.grid.classes()).find(|&class| cells[class] == 0) else {
            return values[index];
        };
        let (last_cell, stride) = (self.grid.last_cell(class), self.grid.strides[class]);
        period.oldest_job[class]
            .iter()
            .enumerate()
            .map(|(cell, probability)| {
                let index = index + cell.min(last_cell) * stride;
                probability * self.expected_from(class + 1, values, cells, index, period)
            })
            .sum()
    }

    fn after_departure(&self, class: usize, values: &[f64], after: &mut [f64]) {
        let (stride, size, no_arrival) = (
            self.grid.strides[class],
            self.grid.sizes[class],
            self.no_arrival[class],
        );
        let block = stride * size;
        let blocks = after.par_chunks_mut(block).zip(values.par_chunks(block));
        blocks.for_each(|(after, values)| {
            after[..stride].copy_from_slice(&values[..stride]);
            for cell in 1..size {
                let (younger, rest) = after.split_at_mut(cell * stride);
                let younger = &younger[(cell - 1) * stride..];
                let values = &values[cell * stride..(cell + 1) * stride];
                let mix = |(after, (value, younger)): (&mut f64, (&f64, &f64))| {
                    *after = (1.0 - no_arrival) * value + no_arrival * younger;
                };
                if stride < PARALLEL_CHUNK {
                    let pairs = values.iter().zip(younger);
                    rest.iter_mut().zip(pairs).for_each(mix);
                } else {
                    let pairs = values.par_iter().zip(younger);
                    rest.par_iter_mut()
                        .with_min_len(PARALLEL_CHUNK)
                        .zip(pairs)
                        .for_each(mix);
                }
            }
        });
    }
}
