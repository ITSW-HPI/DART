#[derive(Debug, Clone, Copy)]
pub struct Deadline {
    value: f64,
    risk: f64,
    jobs: u64,
    estimated: bool,
}

impl Deadline {
    pub fn fixed(value: f64) -> Self {
        Self {
            value,
            risk: 0.0,
            jobs: 0,
            estimated: false,
        }
    }

    pub fn estimated(initial: f64, risk: f64) -> Self {
        Self {
            value: initial,
            risk,
            jobs: 0,
            estimated: true,
        }
    }

    pub fn value(&self) -> f64 {
        self.value
    }

    pub fn update(&mut self, weighted_sojourn_time: f64) {
        if !self.estimated {
            return;
        }
        let step = 1.0 / ((1.0 / self.risk).ln() * (1.0 + self.risk * self.jobs as f64));
        let late = weighted_sojourn_time > self.value;
        let change = if late {
            step
        } else {
            -step * self.risk / (1.0 - self.risk)
        };
        self.value *= change.exp();
        self.jobs += 1;
    }
}

#[cfg(test)]
mod tests {
    use rand::{Rng, SeedableRng};
    use rand_xoshiro::Xoshiro256PlusPlus;

    use super::Deadline;

    #[test]
    fn estimate_approaches_the_percentile() {
        let mut rng = Xoshiro256PlusPlus::seed_from_u64(5);
        let mut deadline = Deadline::estimated(1.0, 0.01);
        for _ in 0..2_000_000 {
            deadline.update(-(1.0 - rng.gen::<f64>()).ln());
        }
        assert!(
            (deadline.value() / 100f64.ln() - 1.0).abs() < 0.02,
            "{}",
            deadline.value()
        );
    }

    #[test]
    fn fixed_deadline_stays() {
        let mut deadline = Deadline::fixed(3.0);
        deadline.update(10.0);
        assert_eq!(deadline.value(), 3.0);
    }
}
