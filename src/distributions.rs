//! Gaussian samples, unit vectors and points in a disc or ball, using only
//! IEEE-exact arithmetic plus the crate's portable `sqrt` and `ln`.

use crate::Parrot;
use crate::math::{ln, sqrt, sqrt_f32};

impl Parrot {
    /// Draws from the standard normal distribution (mean 0, standard deviation 1).
    ///
    /// Marsaglia's polar method: about 2.5 [`Parrot::next_u64`] calls per value.
    pub fn next_gaussian(&mut self) -> f64 {
        loop {
            let u = 2.0 * self.next_f64() - 1.0;
            let v = 2.0 * self.next_f64() - 1.0;
            let s = u * u + v * v;
            if s > 0.0 && s < 1.0 {
                let factor = sqrt(-2.0 * ln(s) / s);
                return u * factor;
            }
        }
    }

    /// Draws from a normal distribution with the given mean and standard deviation.
    #[inline]
    pub fn gen_normal(&mut self, mean: f64, std_dev: f64) -> f64 {
        mean + std_dev * self.next_gaussian()
    }

    /// A uniformly random point inside the unit circle, as `[x, y]`.
    pub fn gen_in_unit_circle(&mut self) -> [f32; 2] {
        loop {
            let x = 2.0 * self.next_f32() - 1.0;
            let y = 2.0 * self.next_f32() - 1.0;
            if x * x + y * y <= 1.0 {
                return [x, y];
            }
        }
    }

    /// A uniformly random point inside the unit sphere, as `[x, y, z]`.
    pub fn gen_in_unit_sphere(&mut self) -> [f32; 3] {
        loop {
            let x = 2.0 * self.next_f32() - 1.0;
            let y = 2.0 * self.next_f32() - 1.0;
            let z = 2.0 * self.next_f32() - 1.0;
            if x * x + y * y + z * z <= 1.0 {
                return [x, y, z];
            }
        }
    }

    /// A uniformly random direction in 2D, as a unit-length `[x, y]`.
    pub fn gen_unit_vec2(&mut self) -> [f32; 2] {
        loop {
            let x = 2.0 * self.next_f32() - 1.0;
            let y = 2.0 * self.next_f32() - 1.0;
            let s = x * x + y * y;
            if s > 0.0 && s <= 1.0 {
                let len = sqrt_f32(s);
                return [x / len, y / len];
            }
        }
    }

    /// A uniformly random direction in 3D, as a unit-length `[x, y, z]`.
    pub fn gen_unit_vec3(&mut self) -> [f32; 3] {
        loop {
            let x = 2.0 * self.next_f32() - 1.0;
            let y = 2.0 * self.next_f32() - 1.0;
            let z = 2.0 * self.next_f32() - 1.0;
            let s = x * x + y * y + z * z;
            if s > 0.0 && s <= 1.0 {
                let len = sqrt_f32(s);
                return [x / len, y / len, z / len];
            }
        }
    }

    /// A uniformly random rotation, as a unit quaternion `[x, y, z, w]`.
    pub fn gen_unit_quat(&mut self) -> [f32; 4] {
        loop {
            let x = 2.0 * self.next_f32() - 1.0;
            let y = 2.0 * self.next_f32() - 1.0;
            let z = 2.0 * self.next_f32() - 1.0;
            let w = 2.0 * self.next_f32() - 1.0;
            let s = x * x + y * y + z * z + w * w;
            if s > 0.0 && s <= 1.0 {
                let len = sqrt_f32(s);
                return [x / len, y / len, z / len, w / len];
            }
        }
    }
}
