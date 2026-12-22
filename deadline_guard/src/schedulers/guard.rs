use crate::duration::{normal_quantile, Duration};
use crate::network::Network;

use super::forecast::forecast_percentile;
use super::{Deadline, Decision, Scheduler, State, Tour};

#[derive(Debug, Clone, Copy)]
pub struct GuardOptions {
    pub risk: f64,
    pub fixed_deadline: Option<f64>,
    pub idle_position: bool,
    pub scheduler_may_leave: bool,
    pub t1_passes_late_jobs: bool,
    pub t2: bool,
    pub t3: bool,
    pub local_condition: bool,
    pub margin: bool,
    pub further_late_jobs: bool,
}

impl Default for GuardOptions {
    fn default() -> Self {
        Self {
            risk: 0.01,
            fixed_deadline: None,
            idle_position: true,
            scheduler_may_leave: false,
            t1_passes_late_jobs: false,
            t2: true,
            t3: true,
            local_condition: false,
            margin: false,
            further_late_jobs: true,
        }
    }
}

pub struct Guard {
    network: Network,
    scheduler: Box<dyn Scheduler>,
    options: GuardOptions,
    deadline: Deadline,
    normal_quantile: f64,
    late_job_rates: Vec<f64>,
    mean_visits: Vec<f64>,
    visit_variances: Vec<f64>,
    mean_absences: Vec<f64>,
    tour_variance: f64,
    distance_to_arrivals: Vec<f64>,
    idle_position: usize,
}

struct Candidate {
    configuration: usize,
    reconfiguration: f64,
    visit: f64,
    catch_up: f64,
    late: bool,
}

impl Guard {
    pub fn new(network: &Network, scheduler: Box<dyn Scheduler>, options: GuardOptions) -> Self {
        let n = network.size;
        let tour = Tour::cheapest(network);
        let tour_length = tour.mean_length(network);
        let deadline = match options.fixed_deadline {
            Some(value) => Deadline::fixed(value),
            None => Deadline::estimated(
                forecast_percentile(network, &tour, options.risk),
                options.risk,
            ),
        };
        let absent = |i: usize| 1.0 - network.loads[i];
        let distance_to_arrivals: Vec<f64> = (0..n)
            .map(|from| {
                (0..n)
                    .map(|to| network.arrival_rates[to] * network.distance(from, to))
                    .sum()
            })
            .collect();
        let closer = |best: usize, i: usize| {
            if distance_to_arrivals[i] < distance_to_arrivals[best] - 1e-12 {
                i
            } else {
                best
            }
        };
        Self {
            idle_position: (1..n).fold(0, closer),
            scheduler,
            options,
            deadline,
            normal_quantile: normal_quantile(1.0 - options.risk),
            late_job_rates: (0..n)
                .map(|i| network.arrival_rates[i] / absent(i))
                .collect(),
            mean_visits: network
                .loads
                .iter()
                .map(|load| load * tour_length)
                .collect(),
            visit_variances: (0..n)
                .map(|i| {
                    2.0 * network.loads[i] * (1.0 / network.service_rates[i]) * tour_length
                        / absent(i).powi(2)
                })
                .collect(),
            mean_absences: (0..n).map(|i| absent(i) * tour_length).collect(),
            tour_variance: tour.time_variance,
            distance_to_arrivals,
            network: network.clone(),
        }
    }

    fn deadline_of(&self, class: usize) -> f64 {
        self.deadline.value() / self.network.weights[class]
    }

    fn time_left(&self, state: &State<'_>, class: usize) -> f64 {
        self.deadline_of(class) - state.ages[class]
    }

    fn service(&self, class: usize) -> Duration {
        Duration::exponential(self.network.service_rates[class])
    }

    fn late_if_leaving(&self, state: &State<'_>, j: usize) -> f64 {
        let i = state.configuration;
        let completion = self.service(j).then(self.network.path_durations[i][j]);
        completion.probability_above(self.time_left(state, j))
    }

    fn late_if_staying(&self, state: &State<'_>, j: usize) -> f64 {
        let i = state.configuration;
        let completion = self
            .service(j)
            .then(self.service(i))
            .then(self.network.path_durations[i][j]);
        completion.probability_above(self.time_left(state, j))
    }

    fn candidate(&self, state: &State<'_>, j: usize) -> Candidate {
        let reconfiguration = self.network.distance(state.configuration, j);
        let service = self.service(j).mean;
        let lateness = (state.ages[j] + reconfiguration + service - self.deadline_of(j)).max(0.0);
        let catch_up = lateness * self.network.loads[j] / (1.0 - self.network.loads[j]);
        Candidate {
            configuration: j,
            reconfiguration,
            visit: service + self.mean_visits[j] + catch_up,
            catch_up,
            late: lateness > 0.0,
        }
    }

    fn completion_estimate(&self, i: usize, candidate: &Candidate) -> f64 {
        let j = candidate.configuration;
        let last_stages = self
            .service(i)
            .then(self.service(j))
            .then(self.network.path_durations[j][i]);
        let direct_route = candidate.reconfiguration
            + candidate.visit
            + last_stages.quantile(self.normal_quantile);
        let full_route = self.mean_absences[i] + candidate.catch_up + self.service(i).mean;
        direct_route.max(full_route)
    }

    fn late_after_absence(&self, state: &State<'_>, candidate: &Candidate) -> f64 {
        let (i, j) = (state.configuration, candidate.configuration);
        let paths = &self.network.path_durations;
        let (service_i, service_j) = (self.service(i), self.service(j));
        let direct_route = Duration::random(
            candidate.reconfiguration
                + candidate.visit
                + service_j.mean
                + self.network.distance(j, i)
                + service_i.mean,
            self.visit_variances[j]
                + paths[i][j].variance
                + paths[j][i].variance
                + service_j.variance
                + service_i.variance,
        );
        let full_route_mean = self.mean_absences[i] + candidate.catch_up + service_i.mean;
        let completion = if full_route_mean > direct_route.mean {
            let visits: f64 = (0..self.network.size)
                .filter(|&k| k != i)
                .map(|k| self.visit_variances[k])
                .sum();
            Duration::random(
                full_route_mean,
                visits + self.tour_variance + service_i.variance,
            )
        } else {
            direct_route
        };
        completion.probability_above(self.time_left(state, i))
    }

    fn passes_tests(&self, state: &State<'_>, candidate: &Candidate) -> bool {
        let (i, j) = (state.configuration, candidate.configuration);
        let late_leaving = if self.options.t1_passes_late_jobs {
            0.0
        } else {
            self.late_if_leaving(state, j)
        };
        if self.late_if_staying(state, j) - late_leaving < self.options.risk {
            return false;
        }

        let further_late_jobs = self.late_job_rates[j] / self.network.service_rates[i];
        let lateness = state.ages[i] + self.service(i).mean - self.deadline_of(i);
        if lateness > 0.0 {
            let direct_route =
                candidate.reconfiguration + candidate.visit + self.network.distance(j, i);
            let absence = direct_route.max(self.mean_absences[i] + candidate.catch_up);
            return absence < lateness * further_late_jobs;
        }
        if further_late_jobs >= 1.0 {
            return true;
        }

        let t2 = state.ages[i] + self.completion_estimate(i, candidate) <= self.deadline_of(i);
        let t3 = || self.late_after_absence(state, candidate) < further_late_jobs;
        (t2 || !self.options.t2) && (!self.options.t3 || t3())
    }

    fn most_urgent_candidate(
        &self,
        state: &State<'_>,
        candidates: impl Iterator<Item = Candidate>,
    ) -> Option<usize> {
        candidates
            .filter(|candidate| self.passes_tests(state, candidate))
            .map(|candidate| {
                let j = candidate.configuration;
                let time_left_on_arrival = self.time_left(state, j) - candidate.reconfiguration;
                ((candidate.late, time_left_on_arrival), j)
            })
            .min_by(|a, b| a.0.partial_cmp(&b.0).expect("finite times"))
            .map(|(_, j)| j)
    }

    fn saved_late_jobs(&self, state: &State<'_>, candidate: &Candidate) -> f64 {
        let (i, j) = (state.configuration, candidate.configuration);
        let late_leaving = self.late_if_leaving(state, j);
        let further_late_jobs = if self.options.further_late_jobs {
            late_leaving * self.late_job_rates[j] / self.network.service_rates[i]
        } else {
            0.0
        };
        let saved = (self.late_if_staying(state, j) - late_leaving) + further_late_jobs;
        let late_if_served_now = self.service(i).probability_above(self.time_left(state, i));
        let added = (self.late_after_absence(state, candidate) - late_if_served_now).max(0.0);
        saved - added
    }

    fn best_local_candidate(
        &self,
        state: &State<'_>,
        candidates: impl Iterator<Item = Candidate>,
    ) -> Option<usize> {
        let margin = if self.options.margin {
            self.options.risk
        } else {
            0.0
        };
        candidates
            .map(|candidate| {
                (
                    candidate.configuration,
                    self.saved_late_jobs(state, &candidate),
                )
            })
            .filter(|&(_, saved)| saved > margin)
            .reduce(|best, next| if next.1 > best.1 { next } else { best })
            .map(|best| best.0)
    }

    fn new_target(&self, state: &State<'_>) -> Option<usize> {
        let candidates = (0..self.network.size)
            .filter(|&j| j != state.configuration && state.queue_lengths[j] > 0)
            .map(|j| self.candidate(state, j));
        if self.options.local_condition {
            self.best_local_candidate(state, candidates)
        } else {
            self.most_urgent_candidate(state, candidates)
        }
    }

    fn move_when_idle(&self, state: &State<'_>) -> Decision {
        let i = state.configuration;
        let gain = self.distance_to_arrivals[i] - self.distance_to_arrivals[self.idle_position];
        if self.options.idle_position && gain > 1e-9 {
            Decision::towards(&self.network, i, self.idle_position)
        } else {
            self.scheduler.decide(state)
        }
    }
}

impl Scheduler for Guard {
    fn decide(&self, state: &State<'_>) -> Decision {
        if state.is_empty() {
            return self.move_when_idle(state);
        }
        if !state.jobs_wait_here() {
            return self.scheduler.decide(state);
        }
        if state.at_target() && state.just_reconfigured {
            return Decision::Serve;
        }
        match self.new_target(state) {
            Some(target) => Decision::towards(&self.network, state.configuration, target),
            None if state.at_target() && !self.options.scheduler_may_leave => Decision::Serve,
            None => self.scheduler.decide(state),
        }
    }

    fn job_completed(&mut self, weighted_sojourn_time: f64) {
        self.scheduler.job_completed(weighted_sojourn_time);
        self.deadline.update(weighted_sojourn_time);
    }
}

#[cfg(test)]
mod tests {
    use super::{Guard, GuardOptions};
    use crate::network::Network;
    use crate::schedulers::{Decision, RoundTrip, Scheduler, State};

    const TWO_CONFIGURATIONS: &str = "
        [system]
        n_queues = 2
        [arrivals]
        rates = [0.4, 0.4]
        [service]
        rates = [1.0, 1.0]
        [priorities]
        weights = [1.0, 1.0]
        [topology]
        switchover_times = [[0.0, 2.0], [2.0, 0.0]]
    ";

    fn leaves(ages: [f64; 2]) -> bool {
        let network = Network::parse("two_configurations", TWO_CONFIGURATIONS).unwrap();
        let options = GuardOptions {
            fixed_deadline: Some(40.0),
            ..GuardOptions::default()
        };
        let guard = Guard::new(&network, Box::new(RoundTrip::new(&network)), options);
        let state = State {
            configuration: 0,
            queue_lengths: &[1, 1],
            ages: &ages,
            target: Some(0),
            just_reconfigured: false,
        };
        match guard.decide(&state) {
            Decision::Serve => false,
            Decision::Reconfigure {
                to: 1,
                target: Some(1),
            } => true,
            decision => panic!("unexpected {decision:?}"),
        }
    }

    #[test]
    fn leaves_only_if_the_other_job_benefits_and_the_own_job_can_wait() {
        assert!(!leaves([5.0, 20.0]));
        assert!(leaves([5.0, 34.0]));
        assert!(!leaves([30.0, 34.0]));
        assert!(!leaves([5.0, 60.0]));
    }
}
