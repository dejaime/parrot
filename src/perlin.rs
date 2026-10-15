use crate::Parrot;
use crate::hash::fnv1a_64;
use core::f64::consts::FRAC_1_SQRT_2;

/// A deterministic Perlin noise generator.
///
/// This generator produces continuous, gradient-based noise (a.k.a. "smooth" noise).
/// The output is deterministic, meaning it will always produce the same noise for a given seed.
/// The noise values are in the range `[-1.0, 1.0]`.
///
/// The implementation is based on the "Improved Perlin Noise" paper by Ken Perlin.
/// It is stateless, immutable, and thread-safe.
///
/// # Example
///
/// ```
/// use parrot::perlin::Perlin;
///
/// // Create a new Perlin noise generator with a seed
/// let perlin = Perlin::new(42);
///
/// // Generate a 2D noise value
/// let value = perlin.noise2d(0.5, 0.2);
///
/// println!("Noise value: {}", value);
/// ```
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde-support", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde-support", serde(from = "PerlinSeed"))] // Use a specific proxy
#[cfg_attr(feature = "bevy-support", derive(bevy::prelude::Resource))]
pub struct Perlin {
    // 512 is too big for implicit copy.
    // 512 bytes is small enough for stack/embedded usage.
    // This table replaces the on-the-fly RNG calls during generation.
    perm: [u8; 512],
    seed: u64,
}

impl Perlin {
    /// Creates a new Perlin noise generator from a 64-bit seed.
    ///
    /// # Example
    ///
    /// ```
    /// use parrot::perlin::Perlin;
    ///
    /// let perlin = Perlin::new(123);
    /// ```
    pub fn new(seed: u64) -> Self {
        let mut rng = Parrot::new(seed);

        // 1. Initialize identity permutation 0..255
        let mut p = [0u8; 256];
        for (i, x) in p.iter_mut().enumerate() {
            *x = i as u8;
        }

        // 2. Shuffle using your RepeatableRand (Fisher-Yates shuffle)
        // This ensures the terrain "shape" is determined by the seed.
        for i in (1..256).rev() {
            // rng.gen_range is inclusive on min, exclusive on max
            // We cast to usize for array indexing.
            let r = rng.gen_range(0, (i + 1) as u64) as usize;
            p.swap(i, r);
        }

        // 3. Duplicate the array to avoid buffer overflow logic during lookup
        let mut perm = [0u8; 512];

        perm[0..256].copy_from_slice(&p);
        perm[256..512].copy_from_slice(&p);

        Perlin { perm, seed }
    }

    /// Creates a new Perlin noise generator from a string seed.
    ///
    /// The string is hashed using a `FNV-1a` hasher to produce a 64-bit seed.
    /// This is useful for "named" seeds, like in Minecraft.
    ///
    /// # Example
    ///
    /// ```
    /// use parrot::perlin::Perlin;
    ///
    /// let perlin = Perlin::new_from_string("hello world");
    /// ```
    pub fn new_from_string(seed: &str) -> Self {
        let hash = fnv1a_64(seed.as_bytes());
        Self::new(hash)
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

    // The eight 2D gradients, as unit vectors at 45-degree increments.
    const GRAD2: [[f64; 2]; 8] = [
        [1.0, 0.0],
        [-1.0, 0.0],
        [0.0, 1.0],
        [0.0, -1.0],
        [FRAC_1_SQRT_2, FRAC_1_SQRT_2],
        [-FRAC_1_SQRT_2, FRAC_1_SQRT_2],
        [FRAC_1_SQRT_2, -FRAC_1_SQRT_2],
        [-FRAC_1_SQRT_2, -FRAC_1_SQRT_2],
    ];

    // Unit gradients bound the 2D field to `sqrt(2)/2`; scale back to [-1, 1].
    const NORM_2D: f64 = core::f64::consts::SQRT_2;

    #[inline(always)]
    fn grad(hash: u8, x: f64, y: f64) -> f64 {
        let g = Self::GRAD2[(hash & 7) as usize];
        g[0] * x + g[1] * y
    }

    #[inline(always)]
    fn grad3(hash: u8, x: f64, y: f64, z: f64) -> f64 {
        // Ken Perlin's improved-noise gradient: the 16 hash values select one of
        // the 12 midpoints of a cube's edges, which are more evenly spread than
        // random gradients and so leave no directional bias in the field.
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

    // Portable `f64::floor`, which is std-only.
    #[inline(always)]
    fn floor(x: f64) -> f64 {
        // Already integral past 2^52, and returning early keeps `x as i64` out
        // of its saturating range.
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

    // Splits a coordinate into lattice cell and fractional offset. Non-finite
    // inputs collapse to the origin rather than propagating `NaN` through lerps.
    #[inline(always)]
    fn split(v: f64) -> (i64, f64) {
        if !v.is_finite() {
            return (0, 0.0);
        }
        let floor = Self::floor(v);
        (floor as i64, v - floor)
    }

    // Note: &self is now immutable. This is thread-safe and much faster to use.
    /// Generates a 2D Perlin noise value for the given coordinates.
    ///
    /// The input coordinates can be any `f64` values. The noise function
    /// will wrap around integer boundaries, so the pattern repeats indefinitely.
    ///
    /// The output value is always in the range `[-1.0, 1.0]`.
    ///
    /// # Example
    ///
    /// ```
    /// use parrot::perlin::Perlin;
    ///
    /// let perlin = Perlin::new(42);
    /// let value = perlin.noise2d(10.5, -3.2);
    /// ```
    pub fn noise2d(&self, x: f64, y: f64) -> f64 {
        let (x_cell, x_frac) = Self::split(x);
        let (y_cell, y_frac) = Self::split(y);

        // Reduce to the 256-entry period. `rem_euclid` rather than a cast and
        // mask, because float-to-int casts saturate in Rust.
        let x_int = x_cell.rem_euclid(256) as usize;
        let y_int = y_cell.rem_euclid(256) as usize;

        let u = Self::fade(x_frac);
        let v = Self::fade(y_frac);

        // HASH LOOKUP:
        // We retrieve the corner gradients from our pre-shuffled table.
        // This guarantees coordinate (10,10) always has the same gradient.
        let p = &self.perm;

        // Note: The logic here relies on p being size 512, so adding (y_int + 1) never overflows.
        let aa = p[p[x_int] as usize + y_int];
        let ab = p[p[x_int] as usize + y_int + 1];
        let ba = p[p[x_int + 1] as usize + y_int];
        let bb = p[p[x_int + 1] as usize + y_int + 1];

        // Interpolate between the 4 corners
        Self::NORM_2D
            * Self::lerp(
                v,
                Self::lerp(
                    u,
                    Self::grad(aa, x_frac, y_frac),
                    Self::grad(ba, x_frac - 1.0, y_frac),
                ),
                Self::lerp(
                    u,
                    Self::grad(ab, x_frac, y_frac - 1.0),
                    Self::grad(bb, x_frac - 1.0, y_frac - 1.0),
                ),
            )
    }

    /// Generates a 2D Perlin noise value that seamlessly wraps (tiles) at the given periods.
    ///
    /// `wrap_x` and `wrap_y` must be > 0. The noise function will wrap around integer
    /// boundaries at the specified periods, creating a seamless repeating pattern.
    ///
    /// **Note:** Because the internal permutation table is 256 elements long, the wrap
    /// periods must be `<= 256`.
    ///
    /// The output value is always in the range `[-1.0, 1.0]`.
    ///
    /// # Example
    ///
    /// ```
    /// use parrot::perlin::Perlin;
    ///
    /// let perlin = Perlin::new(42);
    /// let value = perlin.noise2d_wrapped(10.5, -3.2, 10, 10);
    /// ```
    pub fn noise2d_wrapped(&self, x: f64, y: f64, wrap_x: i32, wrap_y: i32) -> f64 {
        assert!(
            wrap_x > 0 && wrap_x <= 256,
            "wrap_x must be in the range 1..=256"
        );
        assert!(
            wrap_y > 0 && wrap_y <= 256,
            "wrap_y must be in the range 1..=256"
        );

        let (x_cell, x_frac) = Self::split(x);
        let (y_cell, y_frac) = Self::split(y);

        // The `+ 1` is taken in i64 and before wrapping, so it cannot overflow.
        let wrap_x = wrap_x as i64;
        let wrap_y = wrap_y as i64;

        let x0 = x_cell.rem_euclid(wrap_x) as usize;
        let x1 = x_cell.wrapping_add(1).rem_euclid(wrap_x) as usize;
        let y0 = y_cell.rem_euclid(wrap_y) as usize;
        let y1 = y_cell.wrapping_add(1).rem_euclid(wrap_y) as usize;

        let u = Self::fade(x_frac);
        let v = Self::fade(y_frac);

        let p = &self.perm;

        let aa = p[p[x0] as usize + y0];
        let ab = p[p[x0] as usize + y1];
        let ba = p[p[x1] as usize + y0];
        let bb = p[p[x1] as usize + y1];

        Self::NORM_2D
            * Self::lerp(
                v,
                Self::lerp(
                    u,
                    Self::grad(aa, x_frac, y_frac),
                    Self::grad(ba, x_frac - 1.0, y_frac),
                ),
                Self::lerp(
                    u,
                    Self::grad(ab, x_frac, y_frac - 1.0),
                    Self::grad(bb, x_frac - 1.0, y_frac - 1.0),
                ),
            )
    }

    /// Generates a 3D Perlin noise value for the given coordinates.
    ///
    /// The input coordinates can be any `f64` values. The noise function
    /// will wrap around integer boundaries, so the pattern repeats indefinitely.
    ///
    /// The output value is always in the range `[-1.0, 1.0]`, and is exactly
    /// `0.0` at every integer lattice point.
    ///
    /// # When you want this instead of [`Perlin::noise2d`]
    ///
    /// Sampling a surface that is not a plane. The usual case is a sphere: a 2D
    /// field sampled over a longitude/latitude parameterisation is stretched at
    /// the equator, pinched at the poles, and has a seam down one meridian.
    /// Sampling a 3D field at a point *on* the sphere has none of those,
    /// because there is no parameterisation left to distort.
    ///
    /// # Example
    ///
    /// ```
    /// use parrot::perlin::Perlin;
    ///
    /// let perlin = Perlin::new(42);
    /// let value = perlin.noise3d(10.5, -3.2, 0.7);
    /// ```
    pub fn noise3d(&self, x: f64, y: f64, z: f64) -> f64 {
        let (x_cell, x_frac) = Self::split(x);
        let (y_cell, y_frac) = Self::split(y);
        let (z_cell, z_frac) = Self::split(z);

        // Reduce to the 256-entry period; see `noise2d`.
        let x_int = x_cell.rem_euclid(256) as usize;
        let y_int = y_cell.rem_euclid(256) as usize;
        let z_int = z_cell.rem_euclid(256) as usize;

        let u = Self::fade(x_frac);
        let v = Self::fade(y_frac);
        let w = Self::fade(z_frac);

        let p = &self.perm;

        // HASH LOOKUP for the 8 corners of the containing cube.
        // Every index below stays under 512: each table value is at most 255
        // and each addend is at most 255, which is exactly why `perm` is the
        // doubled 512-entry table rather than a 256-entry one.
        let a = p[x_int] as usize + y_int;
        let aa = p[a] as usize + z_int;
        let ab = p[a + 1] as usize + z_int;
        let b = p[x_int + 1] as usize + y_int;
        let ba = p[b] as usize + z_int;
        let bb = p[b + 1] as usize + z_int;

        // Interpolate between the 8 corners: 4 along x, then 2 along y, then z.
        Self::lerp(
            w,
            Self::lerp(
                v,
                Self::lerp(
                    u,
                    Self::grad3(p[aa], x_frac, y_frac, z_frac),
                    Self::grad3(p[ba], x_frac - 1.0, y_frac, z_frac),
                ),
                Self::lerp(
                    u,
                    Self::grad3(p[ab], x_frac, y_frac - 1.0, z_frac),
                    Self::grad3(p[bb], x_frac - 1.0, y_frac - 1.0, z_frac),
                ),
            ),
            Self::lerp(
                v,
                Self::lerp(
                    u,
                    Self::grad3(p[aa + 1], x_frac, y_frac, z_frac - 1.0),
                    Self::grad3(p[ba + 1], x_frac - 1.0, y_frac, z_frac - 1.0),
                ),
                Self::lerp(
                    u,
                    Self::grad3(p[ab + 1], x_frac, y_frac - 1.0, z_frac - 1.0),
                    Self::grad3(p[bb + 1], x_frac - 1.0, y_frac - 1.0, z_frac - 1.0),
                ),
            ),
        )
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

// Proxy used for serialization. We don't need to serialize the entire
//	512 state, only the seed.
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
        // We construct the proxy wrapper cheaply (it's just a u64)
        // and serialize that. No cloning of the 512-byte 'perm' array!
        PerlinSeed(self.seed).serialize(serializer)
    }
}
