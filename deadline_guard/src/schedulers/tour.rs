use crate::network::Network;

#[derive(Debug, Clone)]
pub struct Tour {
    pub order: Vec<usize>,
    pub mean_time: f64,
    pub time_variance: f64,
}

impl Tour {
    pub fn cheapest(network: &Network) -> Self {
        let order = cheapest_order(network);
        let legs = || (0..order.len()).map(|k| (order[k], order[(k + 1) % order.len()]));
        let mean_time = legs().map(|(from, to)| network.distance(from, to)).sum();
        let time_variance = legs()
            .map(|(from, to)| network.path_durations[from][to].variance)
            .sum();
        Self {
            order,
            mean_time,
            time_variance,
        }
    }

    pub fn mean_length(&self, network: &Network) -> f64 {
        self.mean_time / (1.0 - network.total_load())
    }
}

fn cheapest_order(network: &Network) -> Vec<usize> {
    let all: Vec<usize> = (0..network.size).collect();
    if network.size <= 2 {
        return all;
    }
    let mut best = (f64::INFINITY, all.clone());
    let mut rest = all[1..].to_vec();
    for_each_permutation(&mut rest, 0, &mut |rest| {
        let mut length = network.distance(0, rest[0]);
        for pair in rest.windows(2) {
            length += network.distance(pair[0], pair[1]);
        }
        length += network.distance(rest[rest.len() - 1], 0);
        if length < best.0 - 1e-12 {
            best = (
                length,
                std::iter::once(0).chain(rest.iter().copied()).collect(),
            );
        }
    });
    best.1
}

fn for_each_permutation(items: &mut [usize], fixed: usize, visit: &mut dyn FnMut(&[usize])) {
    if fixed == items.len() {
        visit(items);
        return;
    }
    for i in fixed..items.len() {
        items.swap(fixed, i);
        for_each_permutation(items, fixed + 1, visit);
        items.swap(fixed, i);
    }
}

#[cfg(test)]
mod tests {
    use super::Tour;
    use crate::network::Network;

    #[test]
    fn crosses_a_line_twice() {
        let line = "
            [system]
            n_queues = 3
            [arrivals]
            rates = [0.3, 0.2, 0.15]
            [service]
            rates = [1.0, 1.0, 1.0]
            [priorities]
            weights = [1.0, 1.0, 1.0]
            [topology]
            switchover_times = [[0.0, 5.0, -1.0], [5.0, 0.0, 5.0], [-1.0, 5.0, 0.0]]
        ";
        let network = Network::parse("line", line).unwrap();
        let tour = Tour::cheapest(&network);
        assert_eq!((tour.mean_time, tour.time_variance), (20.0, 0.0));
        assert!((tour.mean_length(&network) - 20.0 / 0.35).abs() < 1e-9);
    }
}
