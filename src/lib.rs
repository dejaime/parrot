#![cfg_attr(not(feature = "std"), no_std)]
#![warn(missing_docs)]

//! # Parrot RNG 🦜
//!
//! **Parrot** (`parrot-rng`) is a lightweight, strictly deterministic procedural
//! generation library: a seed produces the same values on x86, ARM and WASM,
//! for every draw in the crate (floats, Gaussians and unit vectors included,
//! since nothing goes through the platform `libm`). `no_std` compatible.
//!
//! * **Seeding:** integers, strings, and [`Parrot::new_from_parts`] for
//!   per-chunk or per-entity streams; [`Parrot::fork`] and [`Parrot::jump`].
//! * **Draws:** ranges, booleans, Gaussians, unit vectors and quaternions.
//! * **Slices:** [`Parrot::shuffle`], [`Parrot::choose`], [`Parrot::choose_weighted`].
//! * **Perlin noise:** 1D/2D/3D, tiling, and octave (fBm) helpers.
//!
//! ```rust
//! use parrot::prelude::*;
//!
//! let mut rng = Parrot::new_from_str("hello world");
//! let x = rng.gen_range(0, 100);
//! let roll = rng.gen_in_range(1..=20);
//! let item = rng.choose(&["sword", "shield", "potion"]).unwrap();
//!
//! let noise = Perlin::new(123);
//! let height = noise.noise2d_octaves(0.5, 0.2, 4, 2.0, 0.5);
//! ```

pub mod distributions;
pub mod hash;
pub(crate) mod math;
pub mod parrot;
pub mod perlin;
pub mod prelude;
pub mod range;
pub mod sequence;

#[cfg(feature = "bevy-support")]
pub mod bevy_ext;

pub use parrot::Parrot;
pub use parrot::ParrotRng;
pub use perlin::Perlin;
pub use range::{RandomRange, SampleRange};
pub use sequence::Weight;

#[cfg(feature = "bevy-support")]
pub use bevy_ext::ParrotBevyExt;
