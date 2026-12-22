use std::f64::consts::PI;

use crate::duration::normal_cdf;
use crate::network::Network;

use super::Tour;

const SIMPSON_INTERVALS: usize = 48;

pub fn forecast_percentile(network: &Network, tour: &Tour, risk: f64) -> f64 {
    let load = network.total_load();
    let mean_length = tour.mean_length(network);
    let work_variance: f64 = network
        .arrival_rates
        .iter()
        .zip(&network.service_rates)
        .map(|(arrival, service)| arrival * 2.0 / (service * service))
        .sum();
    let length_variance = (tour.time_variance + work_variance * mean_length) / (1.0 - load * load);
    let forecast = Forecast {
        network,
        risk,
        mean_length,
        length_deviation: length_variance.sqrt(),
        length_deviation_at_mean_work: (tour.time_variance / (1.0 - load * load)).sqrt(),
    };
    let mut weights = network.weights.clone();
    weights.sort_by(|a, b| b.total_cmp(a));
    weights.dedup();
    weights
        .into_iter()
        .map(|weight| forecast.for_weights_from(weight))
        .fold(0.0, f64::max)
}

struct Forecast<'a> {
    network: &'a Network,
    risk: f64,
    mean_length: f64,
    length_deviation: f64,
    length_deviation_at_mean_work: f64,
}

impl Forecast<'_> {
    fn for_weights_from(&self, weight: f64) -> f64 {
        let network = self.network;
        let (classes, lighter): (Vec<usize>, Vec<usize>) =
            (0..network.size).partition(|&i| network.weights[i] >= weight);
        let wait = Wait::new(network, &classes, &lighter);
        let sojourn_time = if lighter.is_empty() {
            self.time_until_next_visit() + (1.0 / self.risk).ln() / wait.decay
        } else {
            quantile_of_tail(
                |time| self.sojourn_tail(&classes, &wait, time),
                self.risk,
                self.mean_length,
            )
        };
        let time_per_weighted_time: f64 = classes
            .iter()
            .map(|&i| {
                network.arrival_rates[i]
                    / (network.service_rates[i] - wait.decay)
                    / network.weights[i]
            })
            .sum();
        sojourn_time / time_per_weighted_time
    }

    fn time_until_next_visit(&self) -> f64 {
        let (mean, deviation) = (self.mean_length, self.length_deviation_at_mean_work);
        if deviation <= 1e-12 * mean {
            return (1.0 - self.risk) * mean;
        }
        let excess = self.risk * mean / deviation;
        let expected_excess = |z: f64| normal_density(z) - z * (1.0 - normal_cdf(z));
        let z = bisect(-excess - 1.0, 10.0, 80, |z| expected_excess(z) > excess);
        (mean + z * deviation).max(0.0)
    }

    fn sojourn_tail(&self, classes: &[usize], wait: &Wait, time: f64) -> f64 {
        let arrival_rates = &self.network.arrival_rates;
        let total: f64 = classes.iter().map(|&i| arrival_rates[i]).sum();
        classes
            .iter()
            .map(|&i| {
                let away = 1.0 - self.network.loads[i];
                let absence = Absence {
                    mean: away * self.mean_length,
                    deviation: away * self.length_deviation,
                };
                let arrived_during_absence = absence.rest_and_wait_tail(wait, time);
                let arrived_during_visit = wait.tail(time);
                arrival_rates[i] / total
                    * (away * arrived_during_absence + (1.0 - away) * arrived_during_visit)
            })
            .sum()
    }
}

struct Wait {
    decay: f64,
    lighter_services: Vec<(f64, f64)>,
}

impl Wait {
    fn new(network: &Network, classes: &[usize], lighter: &[usize]) -> Self {
        let (arrival_rates, service_rates) = (&network.arrival_rates, &network.service_rates);
        let slowest = classes
            .iter()
            .map(|&i| service_rates[i])
            .fold(f64::INFINITY, f64::min);
        let decay = bisect(0.0, slowest, 60, |decay| {
            let growth = classes
                .iter()
                .map(|&i| arrival_rates[i] / (service_rates[i] - decay));
            growth.sum::<f64>() < 1.0
        });
        Self {
            decay,
            lighter_services: lighter
                .iter()
                .map(|&i| (network.loads[i], service_rates[i]))
                .collect(),
        }
    }

    fn tail(&self, time: f64) -> f64 {
        if time <= 0.0 {
            return 1.0;
        }
        let decay = self.decay;
        let exponential = (-decay * time).exp();
        let lighter_load: f64 = self.lighter_services.iter().map(|service| service.0).sum();
        let mut tail = (1.0 - lighter_load) * exponential;
        for &(load, rate) in &self.lighter_services {
            let after_service = if (decay - rate).abs() < 1e-9 * decay {
                (1.0 + decay * time) * exponential
            } else {
                (decay * (-rate * time).exp() - rate * exponential) / (decay - rate)
            };
            tail += load * after_service;
        }
        tail
    }
}

struct Absence {
    mean: f64,
    deviation: f64,
}

impl Absence {
    fn tail(&self, time: f64) -> f64 {
        1.0 - normal_cdf((time - self.mean) / self.deviation)
    }

    fn rest_tail(&self, time: f64) -> f64 {
        let z = (time - self.mean) / self.deviation;
        let expected_excess =
            self.deviation * normal_density(z) + (self.mean - time) * (1.0 - normal_cdf(z));
        expected_excess / self.mean
    }

    fn rest_and_wait_tail(&self, wait: &Wait, time: f64) -> f64 {
        let limit = time.min(self.mean + 8.0 * self.deviation);
        if limit <= 0.0 {
            return self.rest_tail(time);
        }
        let width = limit / SIMPSON_INTERVALS as f64;
        let integral: f64 = (0..=SIMPSON_INTERVALS)
            .map(|k| {
                let rest = k as f64 * width;
                let factor = match k {
                    0 | SIMPSON_INTERVALS => 1.0,
                    _ if k % 2 == 1 => 4.0,
                    _ => 2.0,
                };
                factor * self.tail(rest) / self.mean * wait.tail(time - rest)
            })
            .sum();
        self.rest_tail(time) + integral * width / 3.0
    }
}

fn normal_density(z: f64) -> f64 {
    (-0.5 * z * z).exp() / (2.0 * PI).sqrt()
}

fn quantile_of_tail(tail: impl Fn(f64) -> f64, level: f64, start: f64) -> f64 {
    let mut high = start;
    while tail(high) > level {
        high *= 2.0;
    }
    bisect(0.0, high, 50, |time| tail(time) > level)
}

fn bisect(mut low: f64, mut high: f64, steps: usize, is_below: impl Fn(f64) -> bool) -> f64 {
    for _ in 0..steps {
        let middle = 0.5 * (low + high);
        if is_below(middle) {
            low = middle;
        } else {
            high = middle;
        }
    }
    0.5 * (low + high)
}

#[cfg(test)]
mod tests {
    use super::forecast_percentile;
    use crate::network::Network;
    use crate::schedulers::Tour;

    #[test]
    fn adds_the_time_until_the_next_visit_and_the_wait() {
        let scenario = "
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
        let network = Network::parse("two_configurations", scenario).unwrap();
        let forecast = forecast_percentile(&network, &Tour::cheapest(&network), 0.01);
        assert!((forecast - (0.99 * 4.0 + 100f64.ln()) / 0.2).abs() < 1e-9);
    }
}
