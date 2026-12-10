//! Small animation helpers: springs, smoothing and randomness.

/// A damped spring that chases a target value.
///
/// Slightly under-damped springs give MIMO a little overshoot when it changes
/// expression, which reads as "alive" rather than mechanical.
#[derive(Clone, Copy, Debug, Default)]
pub struct Spring {
    pub value: f32,
    pub target: f32,
    velocity: f32,
}

impl Spring {
    pub const fn new(value: f32) -> Self {
        Self {
            value,
            target: value,
            velocity: 0.0,
        }
    }

    /// Advances the spring by `dt` seconds. `stiffness` sets the speed and
    /// `damping` the overshoot (`2·√stiffness` is critical damping).
    pub fn update(&mut self, dt: f32, stiffness: f32, damping: f32) {
        // Small fixed substeps keep the integration stable when frames stall.
        let steps = (dt / 0.005).ceil().max(1.0) as u32;
        let h = dt / steps as f32;
        for _ in 0..steps {
            let accel = stiffness * (self.target - self.value) - damping * self.velocity;
            self.velocity += accel * h;
            self.value += self.velocity * h;
        }
    }

    /// Adds an instant push, for squashes and wobbles.
    pub fn kick(&mut self, velocity: f32) {
        self.velocity += velocity;
    }
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Frame-rate independent exponential approach towards `target`.
pub fn approach(current: f32, target: f32, rate: f32, dt: f32) -> f32 {
    lerp(current, target, 1.0 - (-rate * dt).exp())
}

/// Uniform random value in `[min, max)`.
pub fn random(min: f32, max: f32) -> f32 {
    min + fastrand::f32() * (max - min)
}

/// `true` with probability `p`.
pub fn chance(p: f32) -> bool {
    fastrand::f32() < p
}

/// Random sign, `-1.0` or `1.0`.
pub fn sign() -> f32 {
    if fastrand::bool() { 1.0 } else { -1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_settles_on_target() {
        let mut spring = Spring::new(0.0);
        spring.target = 1.0;
        for _ in 0..200 {
            spring.update(1.0 / 30.0, 180.0, 14.0);
        }
        assert!((spring.value - 1.0).abs() < 1e-3);
    }

    #[test]
    fn spring_survives_a_long_frame() {
        let mut spring = Spring::new(0.0);
        spring.target = 1.0;
        spring.update(0.5, 520.0, 38.0);
        assert!(spring.value.is_finite());
        assert!((spring.value - 1.0).abs() < 0.5);
    }

    #[test]
    fn approach_moves_towards_target_without_overshoot() {
        let v = approach(0.0, 10.0, 5.0, 0.1);
        assert!(v > 0.0 && v < 10.0);
    }
}
