//! The [`Parrot`] generator: seeding, raw draws, state and sub-streams.

use crate::hash::fnv1a_64;

// Kept at the 0.10 path.
pub use crate::range::{RandomRange, SampleRange};

const GOLDEN_GAMMA: u64 = 0x9E37_79B9_7F4A_7C15;

/// The SplitMix64 finaliser: a bijective 64-bit mixer.
#[inline(always)]
pub(crate) fn mix64(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[inline(always)]
fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(GOLDEN_GAMMA);
    mix64(*state)
}

#[inline]
fn hash_parts(seed: u64, parts: impl Iterator<Item = u64>) -> u64 {
    let mut h = mix64(seed.wrapping_add(GOLDEN_GAMMA));
    for part in parts {
        h = mix64((h ^ part).wrapping_add(GOLDEN_GAMMA));
    }
    h
}

// xoroshiro128** jump polynomials: 2^64 and 2^96 steps.
const JUMP: [u64; 2] = [0xdf90_0294_d8f5_54a5, 0x1708_65df_4b32_01fc];
const LONG_JUMP: [u64; 2] = [0xd2a9_8b26_625e_ee7b, 0xdddf_9b10_90aa_7ac1];

/// A strictly deterministic xoroshiro128** generator: 16 bytes of state, the
/// same sequence on every architecture, `no_std`.
///
/// `Clone` but not `Copy`: an implicit copy would silently fork the stream.
/// Use [`Parrot::fork`] for an independent child.
///
/// # Example
///
/// ```
/// use parrot::Parrot;
///
/// let mut rng = Parrot::new(12345);
/// let val = rng.gen_range(0, 100);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde-support",
    derive(serde::Serialize, serde::Deserialize),
    serde(try_from = "ParrotState")
)]
#[cfg_attr(feature = "bevy-support", derive(bevy::prelude::Resource))]
pub struct Parrot {
    state: [u64; 2],
}

// Deserialization proxy so the all-zero state can be rejected.
#[cfg(feature = "serde-support")]
#[derive(serde::Deserialize)]
struct ParrotState {
    state: [u64; 2],
}

#[cfg(feature = "serde-support")]
impl core::convert::TryFrom<ParrotState> for Parrot {
    type Error = &'static str;

    fn try_from(proxy: ParrotState) -> Result<Self, Self::Error> {
        Parrot::from_state(proxy.state)
            .ok_or("Parrot: invalid all-zero state; the generator would only ever emit 0")
    }
}

/// A type alias for [`Parrot`].
pub type ParrotRng = Parrot;

impl Parrot {
    /// Creates a generator from a `u64` seed.
    ///
    /// The state is expanded with SplitMix64; every seed, including `0`, is valid.
    pub fn new(seed: u64) -> Self {
        let mut sm = seed;
        let s0 = splitmix64(&mut sm);
        let s1 = splitmix64(&mut sm);
        Parrot { state: [s0, s1] }
    }

    /// Creates a generator from a string seed (FNV-1a hashed).
    pub fn new_from_str(seed_str: &str) -> Self {
        let seed_u64 = fnv1a_64(seed_str.as_bytes());
        Self::new(seed_u64)
    }

    /// Creates a generator from several parts, such as a world seed and a chunk
    /// coordinate.
    ///
    /// Order and length both matter, and `new_from_parts(&[s])` is not `new(s)`.
    ///
    /// # Example
    ///
    /// ```
    /// use parrot::Parrot;
    ///
    /// let world_seed = 1234;
    /// let (chunk_x, chunk_y) = (17u64, 3u64);
    /// let mut chunk_rng = Parrot::new_from_parts(&[world_seed, chunk_x, chunk_y]);
    /// ```
    pub fn new_from_parts(parts: &[u64]) -> Self {
        Self::new(hash_parts(0, parts.iter().copied()))
    }

    /// Stateless, well-mixed hash of a seed and integer coordinates, for
    /// "random value at tile `(x, y)`" lookups that must not depend on visit order.
    pub fn hash_at(seed: u64, coords: &[i64]) -> u64 {
        hash_parts(seed, coords.iter().map(|&c| c as u64))
    }

    /// Rebuilds a generator from a state captured with [`Parrot::state`].
    ///
    /// Returns `None` for `[0, 0]`, the one invalid xoroshiro state.
    pub fn from_state(state: [u64; 2]) -> Option<Self> {
        if state == [0, 0] {
            return None;
        }
        Some(Parrot { state })
    }

    /// The raw state; [`Parrot::from_state`] resumes the sequence from it.
    #[inline]
    pub fn state(&self) -> [u64; 2] {
        self.state
    }

    /// The state as 16 little-endian bytes, for storage without `serde`.
    pub fn to_le_bytes(&self) -> [u8; 16] {
        let mut bytes = [0u8; 16];
        bytes[..8].copy_from_slice(&self.state[0].to_le_bytes());
        bytes[8..].copy_from_slice(&self.state[1].to_le_bytes());
        bytes
    }

    /// Rebuilds a generator from [`Parrot::to_le_bytes`]. `None` for the all-zero state.
    pub fn from_le_bytes(bytes: [u8; 16]) -> Option<Self> {
        let s0 = u64::from_le_bytes(bytes[..8].try_into().unwrap());
        let s1 = u64::from_le_bytes(bytes[8..].try_into().unwrap());
        Self::from_state([s0, s1])
    }

    /// Generates a random `u64`. Every other draw is derived from this.
    #[inline(always)]
    pub fn next_u64(&mut self) -> u64 {
        let state0 = self.state[0];
        let mut state1 = self.state[1];

        let result = state0.wrapping_mul(5).rotate_left(7).wrapping_mul(9);

        state1 ^= state0;
        self.state[0] = state0.rotate_left(24) ^ state1 ^ (state1 << 16);
        self.state[1] = state1.rotate_left(37);

        result
    }

    /// Uniform in `[0, range)` by Lemire's nearly-divisionless method.
    #[inline]
    pub(crate) fn below_u64(&mut self, range: u64) -> u64 {
        debug_assert!(range > 0, "range must be non-zero");
        let mut m = self.next_u64() as u128 * range as u128;
        let mut low = m as u64;
        if low < range {
            let threshold = range.wrapping_neg() % range; // 2^64 % range
            while low < threshold {
                m = self.next_u64() as u128 * range as u128;
                low = m as u64;
            }
        }
        (m >> 64) as u64
    }

    /// Uniform in `[0, range)` from a 32-bit draw.
    #[inline]
    pub(crate) fn below_u32(&mut self, range: u32) -> u32 {
        debug_assert!(range > 0, "range must be non-zero");
        let mut m = self.next_u32() as u64 * range as u64;
        let mut low = m as u32;
        if low < range {
            let threshold = range.wrapping_neg() % range; // 2^32 % range
            while low < threshold {
                m = self.next_u32() as u64 * range as u64;
                low = m as u32;
            }
        }
        (m >> 32) as u32
    }

    /// Generates a random `u32`.
    #[inline]
    pub fn next_u32(&mut self) -> u32 {
        self.next_u64() as u32
    }

    /// Generates a random `u16`.
    #[inline]
    pub fn next_u16(&mut self) -> u16 {
        self.next_u64() as u16
    }

    /// Generates a random `u8`.
    #[inline]
    pub fn next_u8(&mut self) -> u8 {
        self.next_u64() as u8
    }

    /// Generates a random `i64`.
    #[inline]
    pub fn next_i64(&mut self) -> i64 {
        self.next_u64() as i64
    }

    /// Generates a random `i32`.
    #[inline]
    pub fn next_i32(&mut self) -> i32 {
        self.next_u64() as i32
    }

    /// Generates a random `i16`.
    #[inline]
    pub fn next_i16(&mut self) -> i16 {
        self.next_u64() as i16
    }

    /// Generates a random `i8`.
    #[inline]
    pub fn next_i8(&mut self) -> i8 {
        self.next_u64() as i8
    }

    /// Generates a fair coin flip.
    #[inline]
    pub fn next_bool(&mut self) -> bool {
        (self.next_u64() >> 63) != 0
    }

    /// Generates a random `f64` in `[0.0, 1.0)` with 53 bits of resolution.
    #[inline]
    pub fn next_f64(&mut self) -> f64 {
        let random_value = self.next_u64();
        (random_value >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Generates a random `f32` in `[0.0, 1.0)` with 24 bits of resolution.
    #[inline]
    pub fn next_f32(&mut self) -> f32 {
        let random_value = self.next_u64();
        (random_value >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Returns `true` with the given probability.
    ///
    /// # Panics
    ///
    /// Panics if `probability` is `NaN` or outside `[0.0, 1.0]`.
    pub fn gen_bool(&mut self, probability: f64) -> bool {
        assert!(
            (0.0..=1.0).contains(&probability),
            "Parrot::gen_bool: probability must be a number in [0.0, 1.0]"
        );
        self.next_f64() < probability
    }

    /// Returns `true` with probability exactly `numerator / denominator`.
    ///
    /// # Panics
    ///
    /// Panics if `denominator` is `0` or `numerator > denominator`.
    pub fn gen_ratio(&mut self, numerator: u32, denominator: u32) -> bool {
        assert!(
            denominator > 0 && numerator <= denominator,
            "Parrot::gen_ratio: need 0 < denominator and numerator <= denominator"
        );
        self.below_u32(denominator) < numerator
    }

    /// Fills `dst` with the little-endian bytes of successive [`Parrot::next_u64`]s.
    pub fn fill_bytes(&mut self, dst: &mut [u8]) {
        let mut chunks = dst.chunks_exact_mut(8);
        for chunk in &mut chunks {
            chunk.copy_from_slice(&self.next_u64().to_le_bytes());
        }
        let rem = chunks.into_remainder();
        if !rem.is_empty() {
            let bytes = self.next_u64().to_le_bytes();
            rem.copy_from_slice(&bytes[..rem.len()]);
        }
    }

    /// Fills `dst` with random `u64`s, one [`Parrot::next_u64`] each.
    pub fn fill_u64(&mut self, dst: &mut [u64]) {
        for word in dst {
            *word = self.next_u64();
        }
    }

    /// Creates an independent child generator seeded from this one's next output.
    ///
    /// # Example
    ///
    /// ```
    /// use parrot::Parrot;
    ///
    /// let mut world = Parrot::new(1);
    /// let mut weather = world.fork();
    /// let mut loot = world.fork();
    /// assert_ne!(weather.next_u64(), loot.next_u64());
    /// ```
    pub fn fork(&mut self) -> Self {
        Self::new(self.next_u64())
    }

    /// Advances the generator by 2^64 steps.
    ///
    /// Repeated on clones of one generator, this yields non-overlapping
    /// sub-sequences of 2^64 values each for parallel workers.
    pub fn jump(&mut self) {
        self.apply_jump(&JUMP);
    }

    /// Advances the generator by 2^96 steps, for a second level of [`Parrot::jump`].
    pub fn long_jump(&mut self) {
        self.apply_jump(&LONG_JUMP);
    }

    fn apply_jump(&mut self, polynomial: &[u64; 2]) {
        let (mut s0, mut s1) = (0u64, 0u64);
        for &word in polynomial {
            for bit in 0..64 {
                if word & (1u64 << bit) != 0 {
                    s0 ^= self.state[0];
                    s1 ^= self.state[1];
                }
                self.next_u64();
            }
        }
        self.state = [s0, s1];
    }
}

#[cfg(feature = "rand-support")]
use rand_core::{Infallible, SeedableRng, TryRng};

#[cfg(feature = "rand-support")]
impl TryRng for Parrot {
    type Error = Infallible;

    fn try_next_u32(&mut self) -> Result<u32, Self::Error> {
        Ok(Parrot::next_u32(self))
    }

    fn try_next_u64(&mut self) -> Result<u64, Self::Error> {
        Ok(Parrot::next_u64(self))
    }

    fn try_fill_bytes(&mut self, dst: &mut [u8]) -> Result<(), Self::Error> {
        Parrot::fill_bytes(self, dst);
        Ok(())
    }
}

#[cfg(feature = "rand-support")]
impl SeedableRng for Parrot {
    type Seed = [u8; 16];

    fn from_seed(seed: Self::Seed) -> Self {
        Parrot::from_le_bytes(seed).unwrap_or_else(|| Parrot::new(0))
    }

    fn seed_from_u64(state: u64) -> Self {
        Self::new(state)
    }
}
