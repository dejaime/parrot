//! The [`Perlin`] noise generator.

use crate::Parrot;
use crate::hash::fnv1a_64;
use core::f64::consts::SQRT_2;

/// A deterministic Perlin ("improved noise") generator; immutable and
/// thread-safe, with every output in `[-1.0, 1.0]`.
///
/// # Example
///
/// ```
/// use parrot::perlin::Perlin;
///
/// let perlin = Perlin::new(42);
/// let value = perlin.noise2d(0.5, 0.2);
/// ```
#[derive(Clone)]
#[cfg_attr(feature = "serde-support", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde-support", serde(from = "PerlinSeed"))]
#[cfg_attr(feature = "bevy-support", derive(bevy::prelude::Resource))]
pub struct Perlin {
    // The 256-entry permutation, doubled so corner lookups never wrap.
    perm: [u8; 512],
    seed: u64,
}

// The table is a pure function of the seed, so the seed alone decides equality.
impl PartialEq for Perlin {
    fn eq(&self, other: &Self) -> bool {
        self.seed == other.seed
    }
}

impl Eq for Perlin {}

impl core::fmt::Debug for Perlin {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Perlin").field("seed", &self.seed).finish()
    }
}

impl Perlin {
    /// Creates a generator from a 64-bit seed.
    pub fn new(seed: u64) -> Self {
        let mut rng = Parrot::new(seed);

        let mut p = [0u8; 256];
        for (i, x) in p.iter_mut().enumerate() {
            *x = i as u8;
        }
        rng.shuffle(&mut p);

        let mut perm = [0u8; 512];
        perm[0..256].copy_from_slice(&p);
        perm[256..512].copy_from_slice(&p);

        Perlin { perm, seed }
    }

    /// Creates a generator from a string seed (FNV-1a hashed).
    pub fn new_from_str(seed: &str) -> Self {
        let hash = fnv1a_64(seed.as_bytes());
        Self::new(hash)
    }

    /// Alias of [`Perlin::new_from_str`], kept for 0.10 code.
    #[deprecated(since = "0.11.0", note = "renamed to `new_from_str` to match `Parrot`")]
    pub fn new_from_string(seed: &str) -> Self {
        Self::new_from_str(seed)
    }

    /// Returns the seed this generator was built from.
    #[inline]
    pub fn seed(&self) -> u64 {
        self.seed
    }

    #[inline(always)]
    fn fade(t: f64) -> f64 {
        t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
    }

    #[inline(always)]
    fn lerp(t: f64, a: f64, b: f64) -> f64 {
        a + t * (b - a)
    }

    // Eight gradients at 45°, scaled by sqrt(2) so the field peaks at exactly 1.0.
    const GRAD2: [[f64; 2]; 8] = [
        [SQRT_2, 0.0],
        [-SQRT_2, 0.0],
        [0.0, SQRT_2],
        [0.0, -SQRT_2],
        [1.0, 1.0],
        [-1.0, 1.0],
        [1.0, -1.0],
        [-1.0, -1.0],
    ];

    // 1 / 1.0363538, the peak of the 3D field with Perlin's 12 edge gradients.
    const NORM_3D: f64 = 0.964_921_414_852_142_3;

    #[inline(always)]
    fn grad1(hash: u8, x: f64) -> f64 {
        if hash & 1 == 0 { x } else { -x }
    }

    #[inline(always)]
    fn grad(hash: u8, x: f64, y: f64) -> f64 {
        let g = Self::GRAD2[(hash & 7) as usize];
        g[0] * x + g[1] * y
    }

    #[inline(always)]
    fn grad3(hash: u8, x: f64, y: f64, z: f64) -> f64 {
        // Perlin's 12 cube-edge gradients.
        let h = hash & 15;
        let u = if h < 8 { x } else { y };
        let v = if h < 4 {
            y
        } else if h == 12 || h == 14 {
            x
        } else {
            z
        };
        (if h & 1 == 0 { u } else { -u }) + (if h & 2 == 0 { v } else { -v })
    }

    // `f64::floor` is std-only.
    #[inline(always)]
    fn floor(x: f64) -> f64 {
        // Already integral past 2^52, and beyond `as i64`'s exact range.
        const INTEGRAL_ABOVE: f64 = 4_503_599_627_370_496.0; // 2^52
        if !(x > -INTEGRAL_ABOVE && x < INTEGRAL_ABOVE) {
            return x;
        }

        let i = x as i64;
        if x < 0.0 && x != i as f64 {
            (i - 1) as f64
        } else {
            i as f64
        }
    }

    // Lattice cell and fractional offset; non-finite inputs collapse to the origin.
    #[inline(always)]
    fn split(v: f64) -> (i64, f64) {
        if !v.is_finite() {
            return (0, 0.0);
        }
        let floor = Self::floor(v);
        (floor as i64, v - floor)
    }

    // A cell and its successor, each reduced to `[0, period)` with `period` in `1..=256`.
    #[inline(always)]
    fn cells(cell: i64, period: u16) -> (usize, usize) {
        let period = period as i64;
        if period & (period - 1) == 0 {
            // Power of two: a mask is `rem_euclid` without the division.
            let mask = period - 1;
            (
                (cell & mask) as usize,
                (cell.wrapping_add(1) & mask) as usize,
            )
        } else {
            (
                cell.rem_euclid(period) as usize,
                cell.wrapping_add(1).rem_euclid(period) as usize,
            )
        }
    }

    #[inline(always)]
    fn check_period(period: u16, name: &str) {
        assert!(
            period > 0 && period <= 256,
            "Perlin: {name} must be in the range 1..=256"
        );
    }

    // Cell indices are below 256 and table values at most 255, so every `p[a + b]`
    // stays inside the doubled table.
    #[inline(always)]
    fn sample2d(&self, x0: usize, x1: usize, y0: usize, y1: usize, xf: f64, yf: f64) -> f64 {
        let p = &self.perm;
        let aa = p[p[x0] as usize + y0];
        let ab = p[p[x0] as usize + y1];
        let ba = p[p[x1] as usize + y0];
        let bb = p[p[x1] as usize + y1];

        let u = Self::fade(xf);
        let v = Self::fade(yf);

        Self::lerp(
            v,
            Self::lerp(u, Self::grad(aa, xf, yf), Self::grad(ba, xf - 1.0, yf)),
            Self::lerp(
                u,
                Self::grad(ab, xf, yf - 1.0),
                Self::grad(bb, xf - 1.0, yf - 1.0),
            ),
        )
        .clamp(-1.0, 1.0)
    }

    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    fn sample3d(
        &self,
        x0: usize,
        x1: usize,
        y0: usize,
        y1: usize,
        z0: usize,
        z1: usize,
        xf: f64,
        yf: f64,
        zf: f64,
    ) -> f64 {
        let p = &self.perm;
        let a = p[x0] as usize;
        let b = p[x1] as usize;
        let aa = p[a + y0] as usize;
        let ab = p[a + y1] as usize;
        let ba = p[b + y0] as usize;
        let bb = p[b + y1] as usize;

        let u = Self::fade(xf);
        let v = Self::fade(yf);
        let w = Self::fade(zf);

        let value = Self::lerp(
            w,
            Self::lerp(
                v,
                Self::lerp(
                    u,
                    Self::grad3(p[aa + z0], xf, yf, zf),
                    Self::grad3(p[ba + z0], xf - 1.0, yf, zf),
                ),
                Self::lerp(
                    u,
                    Self::grad3(p[ab + z0], xf, yf - 1.0, zf),
                    Self::grad3(p[bb + z0], xf - 1.0, yf - 1.0, zf),
                ),
            ),
            Self::lerp(
                v,
                Self::lerp(
                    u,
                    Self::grad3(p[aa + z1], xf, yf, zf - 1.0),
                    Self::grad3(p[ba + z1], xf - 1.0, yf, zf - 1.0),
                ),
                Self::lerp(
                    u,
                    Self::grad3(p[ab + z1], xf, yf - 1.0, zf - 1.0),
                    Self::grad3(p[bb + z1], xf - 1.0, yf - 1.0, zf - 1.0),
                ),
            ),
        );
        (value * Self::NORM_3D).clamp(-1.0, 1.0)
    }

    /// 1D noise at `x`: in `[-1.0, 1.0]`, `0.0` at integers, period 256.
    #[inline]
    pub fn noise1d(&self, x: f64) -> f64 {
        let (x_cell, xf) = Self::split(x);
        let (x0, x1) = Self::cells(x_cell, 256);
        let p = &self.perm;

        // Gradients are ±1, so the field peaks at 0.5.
        let value = Self::lerp(
            Self::fade(xf),
            Self::grad1(p[x0], xf),
            Self::grad1(p[x1], xf - 1.0),
        );
        (2.0 * value).clamp(-1.0, 1.0)
    }

    /// 2D noise at `(x, y)`: in `[-1.0, 1.0]`, `0.0` at lattice points, period
    /// 256 per axis. Non-finite inputs are treated as `0.0`.
    #[inline]
    pub fn noise2d(&self, x: f64, y: f64) -> f64 {
        self.noise2d_wrapped(x, y, 256, 256)
    }

    /// 2D noise that tiles seamlessly with the given integer periods.
    ///
    /// # Panics
    ///
    /// Panics if either period is outside `1..=256`.
    #[inline]
    pub fn noise2d_wrapped(&self, x: f64, y: f64, wrap_x: u16, wrap_y: u16) -> f64 {
        Self::check_period(wrap_x, "wrap_x");
        Self::check_period(wrap_y, "wrap_y");

        let (x_cell, xf) = Self::split(x);
        let (y_cell, yf) = Self::split(y);
        let (x0, x1) = Self::cells(x_cell, wrap_x);
        let (y0, y1) = Self::cells(y_cell, wrap_y);

        self.sample2d(x0, x1, y0, y1, xf, yf)
    }

    /// 3D noise at `(x, y, z)`: in `[-1.0, 1.0]`, `0.0` at lattice points,
    /// period 256 per axis. Sample it on a sphere's surface for seamless planets.
    #[inline]
    pub fn noise3d(&self, x: f64, y: f64, z: f64) -> f64 {
        self.noise3d_wrapped(x, y, z, 256, 256, 256)
    }

    /// 3D noise that tiles seamlessly with the given integer periods.
    ///
    /// # Panics
    ///
    /// Panics if any period is outside `1..=256`.
    #[inline]
    pub fn noise3d_wrapped(
        &self,
        x: f64,
        y: f64,
        z: f64,
        wrap_x: u16,
        wrap_y: u16,
        wrap_z: u16,
    ) -> f64 {
        Self::check_period(wrap_x, "wrap_x");
        Self::check_period(wrap_y, "wrap_y");
        Self::check_period(wrap_z, "wrap_z");

        let (x_cell, xf) = Self::split(x);
        let (y_cell, yf) = Self::split(y);
        let (z_cell, zf) = Self::split(z);
        let (x0, x1) = Self::cells(x_cell, wrap_x);
        let (y0, y1) = Self::cells(y_cell, wrap_y);
        let (z0, z1) = Self::cells(z_cell, wrap_z);

        self.sample3d(x0, x1, y0, y1, z0, z1, xf, yf, zf)
    }

    /// Sums `octaves` layers of 2D noise (fBm), each with frequency scaled by
    /// `lacunarity` (typically `2.0`) and amplitude by `persistence` (typically
    /// `0.5`), normalised to `[-1.0, 1.0]`.
    ///
    /// # Panics
    ///
    /// Panics if `octaves` is `0`.
    pub fn noise2d_octaves(
        &self,
        x: f64,
        y: f64,
        octaves: u32,
        lacunarity: f64,
        persistence: f64,
    ) -> f64 {
        assert!(octaves > 0, "Perlin: octaves must be at least 1");
        let mut total = 0.0;
        let mut amplitude = 1.0;
        let mut frequency = 1.0;
        let mut max_amplitude = 0.0;
        for _ in 0..octaves {
            total += self.noise2d(x * frequency, y * frequency) * amplitude;
            max_amplitude += amplitude;
            amplitude *= persistence;
            frequency *= lacunarity;
        }
        (total / max_amplitude).clamp(-1.0, 1.0)
    }

    /// 3D counterpart of [`Perlin::noise2d_octaves`].
    ///
    /// # Panics
    ///
    /// Panics if `octaves` is `0`.
    pub fn noise3d_octaves(
        &self,
        x: f64,
        y: f64,
        z: f64,
        octaves: u32,
        lacunarity: f64,
        persistence: f64,
    ) -> f64 {
        assert!(octaves > 0, "Perlin: octaves must be at least 1");
        let mut total = 0.0;
        let mut amplitude = 1.0;
        let mut frequency = 1.0;
        let mut max_amplitude = 0.0;
        for _ in 0..octaves {
            total += self.noise3d(x * frequency, y * frequency, z * frequency) * amplitude;
            max_amplitude += amplitude;
            amplitude *= persistence;
            frequency *= lacunarity;
        }
        (total / max_amplitude).clamp(-1.0, 1.0)
    }
}

impl From<u64> for Perlin {
    fn from(seed: u64) -> Self {
        Self::new(seed)
    }
}

impl From<Perlin> for u64 {
    fn from(perlin: Perlin) -> Self {
        perlin.seed
    }
}

impl From<&Perlin> for u64 {
    fn from(perlin: &Perlin) -> Self {
        perlin.seed
    }
}

// Serde proxy: only the seed is stored, as a bare number in JSON.
#[cfg(feature = "serde-support")]
#[derive(serde::Serialize, serde::Deserialize)]
struct PerlinSeed(u64);

#[cfg(feature = "serde-support")]
impl From<PerlinSeed> for Perlin {
    fn from(s: PerlinSeed) -> Self {
        Perlin::new(s.0)
    }
}

#[cfg(feature = "serde-support")]
impl serde::Serialize for Perlin {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        PerlinSeed(self.seed).serialize(serializer)
    }
}
