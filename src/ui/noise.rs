//! Smooth 3D value noise, for planet surfaces, clouds and nebulae. Sampling
//! a sphere's surface in 3D avoids seams at the poles and the date line.

fn hash(x: i32, y: i32, z: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343)
        ^ (y as u32).wrapping_mul(0xd816_3841)
        ^ (z as u32).wrapping_mul(0xcb1a_b31f)
        ^ seed.wrapping_mul(0x9e37_79b9);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0x00ff_ffff) as f32 / 0x00ff_ffff as f32
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// Value noise in `0..1`.
pub fn noise(p: [f32; 3], seed: u32) -> f32 {
    let base = p.map(|v| v.floor());
    let [ix, iy, iz] = base.map(|v| v as i32);
    let [fx, fy, fz] = [p[0] - base[0], p[1] - base[1], p[2] - base[2]].map(smooth);
    let c = |dx: i32, dy: i32, dz: i32| hash(ix + dx, iy + dy, iz + dz, seed);
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let x00 = lerp(c(0, 0, 0), c(1, 0, 0), fx);
    let x10 = lerp(c(0, 1, 0), c(1, 1, 0), fx);
    let x01 = lerp(c(0, 0, 1), c(1, 0, 1), fx);
    let x11 = lerp(c(0, 1, 1), c(1, 1, 1), fx);
    lerp(lerp(x00, x10, fy), lerp(x01, x11, fy), fz)
}

/// A few octaves of noise stacked: more detail, still in `0..1`.
pub fn fbm(p: [f32; 3], octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut amplitude, mut total, mut scale) = (0.0, 1.0, 0.0, 1.0);
    for octave in 0..octaves {
        sum += noise(p.map(|v| v * scale), seed.wrapping_add(octave)) * amplitude;
        total += amplitude;
        amplitude *= 0.5;
        scale *= 2.0;
    }
    sum / total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_is_smooth_and_in_range() {
        let mut previous = noise([0.0, 0.3, 0.7], 1);
        for i in 1..400 {
            let x = i as f32 * 0.01;
            let value = noise([x, 0.3, 0.7], 1);
            assert!((0.0..=1.0).contains(&value));
            assert!((value - previous).abs() < 0.08, "no jumps");
            previous = value;
        }
        let f = fbm([1.3, 2.1, 0.4], 4, 7);
        assert!((0.0..=1.0).contains(&f));
        assert_ne!(noise([0.5, 0.5, 0.5], 1), noise([0.5, 0.5, 0.5], 2));
    }
}
