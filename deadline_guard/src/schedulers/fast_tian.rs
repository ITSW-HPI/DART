use std::sync::Mutex;

use dartsim::policy::{tian, Action, DecisionContext, Router, SystemView};

const TOLERANCE: f64 = 1e-10;
const MAX_LOOKAHEAD: usize = 4;
const MAX_CONFIGURATIONS: usize = 20;
const CACHE_BITS: u32 = 17;
const EMPTY_SLOT: u64 = u64::MAX;

type Best = Option<(f64, usize)>;

pub struct FastTian {
    system: SystemView,
    lookahead: usize,
    epsilon: f64,
    load: f64,
    transit_reluctance: Option<f64>,
    rates: Rates,
    cache: Mutex<Vec<(u64, Best)>>,
}

enum Rates {
    UpTo4(RateTable<4>),
    UpTo8(RateTable<8>),
    UpTo12(RateTable<12>),
    UpTo20(RateTable<20>),
}

struct RateTable<const W: usize> {
    arrival: [f64; W],
    spare: [f64; W],
    reward: [f64; W],
    distance: Vec<[f64; W]>,
}

impl<const W: usize> RateTable<W> {
    fn new(system: &SystemView) -> Self {
        let row = |value: &dyn Fn(usize) -> f64| {
            std::array::from_fn(|j| if j < system.n { value(j) } else { f64::NAN })
        };
        Self {
            arrival: row(&|j| system.arrival_rates[j]),
            spare: row(&|j| {
                let spare = system.service_rates[j] - system.arrival_rates[j];
                if spare > 0.0 {
                    spare
                } else {
                    f64::NAN
                }
            }),
            reward: row(&|j| system.weights[j] * system.service_rates[j]),
            distance: (0..system.n)
                .map(|i| row(&|j| system.paths.dist[i][j]))
                .collect(),
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Totals {
    time: f64,
    reward: f64,
    service: f64,
}

struct Search<'a, const W: usize> {
    tian: &'a FastTian,
    rates: &'a RateTable<W>,
    current: usize,
    jobs: [f64; W],
    available: [f64; W],
    path: [usize; MAX_LOOKAHEAD],
    serving: bool,
    stay_rate: f64,
    best: Best,
    best_when_empty: Best,
}

impl FastTian {
    pub fn new(
        system: SystemView,
        lookahead: usize,
        transit_reluctance: Option<f64>,
    ) -> Result<Self, String> {
        let n = system.n;
        let (mut sequences, mut of_length) = (0, 1);
        for stop in 0..lookahead.min(n) {
            of_length *= if stop == 0 { n - 1 } else { n - stop };
            sequences += of_length;
        }
        if lookahead > MAX_LOOKAHEAD
            || n > MAX_CONFIGURATIONS
            || sequences >= tian::DEFAULT_MAX_SEQUENCES
        {
            return Err(format!(
                "no support for {n} configurations with a lookahead of {lookahead}"
            ));
        }
        let rates = match n {
            0..=4 => Rates::UpTo4(RateTable::new(&system)),
            5..=8 => Rates::UpTo8(RateTable::new(&system)),
            9..=12 => Rates::UpTo12(RateTable::new(&system)),
            _ => Rates::UpTo20(RateTable::new(&system)),
        };
        let load = (0..n)
            .map(|i| system.arrival_rates[i] / system.service_rates[i])
            .sum();
        let cache = Mutex::new(vec![(EMPTY_SLOT, None); 1 << CACHE_BITS]);
        Ok(Self {
            lookahead,
            epsilon: tian::DEFAULT_EPSILON,
            load,
            transit_reluctance,
            rates,
            cache,
            system,
        })
    }

    fn best_target(&self, current: usize, queue_lengths: &[usize]) -> Best {
        let search = || match &self.rates {
            Rates::UpTo4(rates) => self.search(rates, current, queue_lengths),
            Rates::UpTo8(rates) => self.search(rates, current, queue_lengths),
            Rates::UpTo12(rates) => self.search(rates, current, queue_lengths),
            Rates::UpTo20(rates) => self.search(rates, current, queue_lengths),
        };
        let Some(key) = cache_key(current, queue_lengths) else {
            return search();
        };
        let slot = (key.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> (64 - CACHE_BITS)) as usize;
        let mut cache = self.cache.lock().unwrap();
        if cache[slot].0 != key {
            cache[slot] = (key, search());
        }
        cache[slot].1
    }

    fn search<const W: usize>(
        &self,
        rates: &RateTable<W>,
        current: usize,
        queue_lengths: &[usize],
    ) -> Best {
        let system = &self.system;
        let mut available = [f64::NAN; W];
        available[..system.n].fill(0.0);
        available[current] = f64::NAN;
        let serving = queue_lengths[current] > 0;
        let mut search = Search {
            tian: self,
            rates,
            current,
            jobs: std::array::from_fn(|j| {
                if j < system.n {
                    queue_lengths[j] as f64
                } else {
                    f64::NAN
                }
            }),
            available,
            path: [0; MAX_LOOKAHEAD],
            serving,
            stay_rate: system.weights[current] * system.service_rates[current] * (1.0 - self.load),
            best: None,
            best_when_empty: None,
        };
        search.extend(0, current, false, Totals::default());
        if serving {
            search.best
        } else {
            search.best_when_empty.or(search.best)
        }
    }

    fn busy_rate(&self, totals: Totals) -> f64 {
        if totals.service <= 0.0 {
            f64::INFINITY
        } else {
            (totals.reward / totals.service) * self.load
        }
    }
}

impl<const W: usize> Search<'_, W> {
    fn extend(&mut self, depth: usize, previous: usize, visits_current: bool, so_far: Totals) {
        let rates = self.rates;
        let distance = &rates.distance[previous];
        let mut service = [0.0f64; W];
        let mut time = [0.0f64; W];
        let mut reward = [0.0f64; W];
        let mut index = [0.0f64; W];
        for j in 0..W {
            service[j] =
                (self.jobs[j] + rates.arrival[j] * (so_far.time + distance[j])) / rates.spare[j];
            time[j] = so_far.time + (distance[j] + service[j]);
            reward[j] = so_far.reward + rates.reward[j] * service[j];
            index[j] = reward[j] / time[j] + self.available[j];
        }
        let last = depth + 1 == self.tian.lookahead;
        let threshold = self.threshold();
        if last {
            let mut improves = false;
            for value in &index {
                improves |= *value > threshold;
            }
            if !improves {
                return;
            }
        }
        for j in 0..self.tian.system.n {
            let improves = index[j] > threshold;
            if self.available[j].is_nan() || !service[j].is_finite() || last && !improves {
                continue;
            }
            let totals = Totals {
                time: time[j],
                reward: reward[j],
                service: so_far.service + service[j],
            };
            let visits_current = visits_current || j == self.current;
            if self.serving && !self.worth_leaving(j, visits_current, totals) {
                continue;
            }
            self.path[depth] = j;
            self.score(depth + 1, totals);
            if last {
                continue;
            }
            self.available[j] = f64::NAN;
            if depth == 0 {
                self.available[self.current] = 0.0;
            }
            self.extend(depth + 1, j, visits_current, totals);
            if depth == 0 {
                self.available[self.current] = f64::NAN;
            }
            self.available[j] = 0.0;
        }
    }

    fn threshold(&self) -> f64 {
        let index = |best: Best| best.map_or(f64::NEG_INFINITY, |(index, _)| index);
        if self.serving {
            index(self.best)
        } else {
            index(self.best).min(index(self.best_when_empty))
        }
    }

    fn worth_leaving(&self, last: usize, visits_current: bool, totals: Totals) -> bool {
        let way_back = self.rates.distance[last][self.current];
        let rate_with_return = if way_back.is_finite() {
            reward_rate(totals.reward, totals.time + way_back)
        } else {
            f64::NEG_INFINITY
        };
        let required = if visits_current {
            0.0
        } else if totals.service <= 0.0 {
            f64::INFINITY
        } else {
            (totals.reward / totals.service) * self.tian.load + self.stay_rate
        };
        rate_with_return + TOLERANCE >= required
    }

    fn score(&mut self, length: usize, totals: Totals) {
        let index = reward_rate(totals.reward, totals.time);
        let improves = is_better(index, self.best);
        let improves_when_empty = !self.serving && is_better(index, self.best_when_empty);
        if !(improves || improves_when_empty) || !index.is_finite() {
            return;
        }
        let epsilon = self.tian.epsilon;
        let delayed = self.totals(length, self.current, epsilon);
        if reward_rate(delayed.reward, epsilon + delayed.time) > index + TOLERANCE {
            return;
        }
        if improves {
            self.best = Some((index, self.path[0]));
        }
        if improves_when_empty && index + TOLERANCE >= self.tian.busy_rate(totals) {
            if length > 1 {
                let from_first = self.totals(length, self.path[0], 0.0);
                let rate = reward_rate(from_first.reward, from_first.time);
                if rate + TOLERANCE < self.tian.busy_rate(from_first) {
                    return;
                }
            }
            self.best_when_empty = Some((index, self.path[0]));
        }
    }

    fn totals(&self, length: usize, start: usize, delay: f64) -> Totals {
        let mut totals = Totals::default();
        let mut previous = start;
        for &j in &self.path[..length] {
            let distance = self.rates.distance[previous][j];
            let arrivals = self.rates.arrival[j] * (delay + totals.time + distance);
            let service = (self.jobs[j] + arrivals) / self.rates.spare[j];
            totals = Totals {
                time: totals.time + (distance + service),
                reward: totals.reward + self.rates.reward[j] * service,
                service: totals.service + service,
            };
            previous = j;
        }
        totals
    }
}

impl Router for FastTian {
    fn decide(
        &self,
        current: usize,
        queue_lengths: &[usize],
        context: DecisionContext<'_>,
    ) -> Action {
        let jobs_wait = queue_lengths[current] > 0;
        if self.transit_reluctance.is_some() && jobs_wait && context.locked_target == Some(current)
        {
            return Action::Serve;
        }
        let stay = if jobs_wait {
            Action::Serve
        } else {
            Action::Idle
        };
        let Some((index, target)) = self.best_target(current, queue_lengths) else {
            return stay;
        };
        let system = &self.system;
        if let (Some(reluctance), Some(locked)) = (self.transit_reluctance, context.locked_target) {
            let backlog = system.weights[current]
                * queue_lengths[current] as f64
                * system.service_rates[current];
            if locked != current && jobs_wait && backlog >= reluctance * index {
                return Action::Serve;
            }
        }
        let Some(next) = system.paths.next_hop[current][target] else {
            return stay;
        };
        let lock = Some(if self.transit_reluctance.is_some() {
            target
        } else {
            next
        });
        Action::MoveTo {
            target: next,
            duration: system.topology.time(current, next),
            lock,
        }
    }
}

fn is_better(index: f64, best: Best) -> bool {
    best.map_or(true, |(best, _)| index > best)
}

fn reward_rate(reward: f64, time: f64) -> f64 {
    if time <= 0.0 {
        f64::NEG_INFINITY
    } else {
        reward / time
    }
}

fn cache_key(current: usize, queue_lengths: &[usize]) -> Option<u64> {
    if queue_lengths.len() > 10 || queue_lengths.iter().any(|&jobs| jobs > 63) {
        return None;
    }
    Some(
        queue_lengths
            .iter()
            .fold(current as u64, |key, &jobs| key << 6 | jobs as u64),
    )
}
