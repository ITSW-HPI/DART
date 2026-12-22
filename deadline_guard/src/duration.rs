#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Duration {
    pub fixed: f64,
    pub mean: f64,
    pub variance: f64,
}

impl Duration {
    pub fn constant(value: f64) -> Self {
        Self {
            fixed: value,
            mean: 0.0,
            variance: 0.0,
        }
    }

    pub fn random(mean: f64, variance: f64) -> Self {
        Self {
            fixed: 0.0,
            mean,
            variance,
        }
    }

    pub fn exponential(rate: f64) -> Self {
        let mean = 1.0 / rate;
        Self::random(mean, mean * mean)
    }

    pub fn then(self, next: Self) -> Self {
        Self {
            fixed: self.fixed + next.fixed,
            mean: self.mean + next.mean,
            variance: self.variance + next.variance,
        }
    }

    pub fn probability_above(&self, time: f64) -> f64 {
        let random_part = time - self.fixed;
        if random_part <= 0.0 {
            return 1.0;
        }
        let c = self.cube_root_variance();
        1.0 - normal_cdf(((random_part / self.mean).cbrt() - (1.0 - c)) / c.sqrt())
    }

    pub fn quantile(&self, normal_quantile: f64) -> f64 {
        let c = self.cube_root_variance();
        self.fixed + self.mean * (1.0 - c + normal_quantile * c.sqrt()).powi(3)
    }

    fn cube_root_variance(&self) -> f64 {
        (self.variance / (9.0 * self.mean * self.mean)).max(1e-12)
    }
}

pub fn normal_cdf(x: f64) -> f64 {
    let t = 1.0 / (1.0 + 0.3275911 * x.abs() / std::f64::consts::SQRT_2);
    let series = t
        * (0.254829592
            + t * (-0.284496736 + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429))));
    let error_function = 1.0 - series * (-x * x / 2.0).exp();
    if x >= 0.0 {
        0.5 * (1.0 + error_function)
    } else {
        0.5 * (1.0 - error_function)
    }
}

pub fn normal_quantile(p: f64) -> f64 {
    const A: [f64; 6] = [
        -3.969683028665376e+01,
        2.209460984245205e+02,
        -2.759285104469687e+02,
        1.38357751867269e+02,
        -3.066479806614716e+01,
        2.506628277459239e+00,
    ];
    const B: [f64; 5] = [
        -5.447609879822406e+01,
        1.615858368580409e+02,
        -1.556989798598866e+02,
        6.680131188771972e+01,
        -1.328068155288572e+01,
    ];
    const C: [f64; 6] = [
        -7.784894002430293e-03,
        -3.223964580411365e-01,
        -2.400758277161838e+00,
        -2.549732539343734e+00,
        4.374664141464968e+00,
        2.938163982698783e+00,
    ];
    const D: [f64; 4] = [
        7.784695709041462e-03,
        3.224671290700398e-01,
        2.445134137142996e+00,
        3.754408661907416e+00,
    ];
    let tail = |q: f64| {
        (((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5])
            / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.0)
    };
    let edge = 0.02425;
    if p < edge {
        tail((-2.0 * p.ln()).sqrt())
    } else if p <= 1.0 - edge {
        let q = p - 0.5;
        let r = q * q;
        (((((A[0] * r + A[1]) * r + A[2]) * r + A[3]) * r + A[4]) * r + A[5]) * q
            / (((((B[0] * r + B[1]) * r + B[2]) * r + B[3]) * r + B[4]) * r + 1.0)
    } else {
        -tail((-2.0 * (1.0 - p).ln()).sqrt())
    }
}

#[cfg(test)]
mod tests {
    use super::{normal_cdf, normal_quantile, Duration};

    #[test]
    fn normal_distribution() {
        assert!((normal_cdf(0.0) - 0.5).abs() < 1e-7);
        assert!((normal_cdf(2.326348) - 0.99).abs() < 1e-6);
        assert!((normal_cdf(-1.0) - 0.158655).abs() < 1e-6);
        assert!((normal_quantile(0.99) - 2.326348).abs() < 1e-5);
        assert!((normal_quantile(0.001) + 3.090232).abs() < 1e-5);
        assert!(normal_quantile(0.5).abs() < 1e-9);
    }

    #[test]
    fn two_exponential_stages_after_a_constant() {
        let duration = Duration::exponential(1.0)
            .then(Duration::exponential(1.0))
            .then(Duration::constant(2.0));
        for t in [1.0f64, 3.0, 5.0, 6.64, 9.0] {
            let exact = (1.0 + t) * (-t).exp();
            assert!((duration.probability_above(2.0 + t) - exact).abs() < 0.012);
        }
        assert_eq!(duration.probability_above(1.5), 1.0);
        assert!((duration.quantile(normal_quantile(0.99)) - 8.638).abs() < 0.05);
    }
}
