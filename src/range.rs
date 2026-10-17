//! Bounded draws: [`RandomRange`] and [`SampleRange`].

use crate::Parrot;
use core::ops::{Range, RangeInclusive};

/// A trait for types that can be generated within a range.
pub trait RandomRange: Sized {
    /// Generates a random value in the range [`min`, `max`).
    fn generate_range(rng: &mut Parrot, min: Self, max: Self) -> Self;

    /// Generates a random value in the range [`min`, `max`].
    fn generate_range_inclusive(rng: &mut Parrot, min: Self, max: Self) -> Self;
}

/// A range expression that [`Parrot::gen_in_range`] can sample from.
///
/// Implemented for `Range<T>` (`a..b`) and `RangeInclusive<T>` (`a..=b`).
pub trait SampleRange<T> {
    /// Draws one value from the range.
    fn sample(self, rng: &mut Parrot) -> T;
}

impl<T: RandomRange> SampleRange<T> for Range<T> {
    #[inline]
    fn sample(self, rng: &mut Parrot) -> T {
        T::generate_range(rng, self.start, self.end)
    }
}

impl<T: RandomRange> SampleRange<T> for RangeInclusive<T> {
    #[inline]
    fn sample(self, rng: &mut Parrot) -> T {
        let (min, max) = self.into_inner();
        T::generate_range_inclusive(rng, min, max)
    }
}

// Each integer type draws through a fixed sampler width, so `usize` ranges give
// the same values on 32- and 64-bit targets.
macro_rules! impl_random_range_int {
    ($($t:ty: $wide:ty => $below:ident),* $(,)?) => {$(
        impl RandomRange for $t {
            #[inline]
            fn generate_range(rng: &mut Parrot, min: $t, max: $t) -> $t {
                assert!(min < max, "Parrot::gen_range: min must be < max");
                let span = (max as $wide).wrapping_sub(min as $wide);
                min.wrapping_add(rng.$below(span) as $t)
            }

            #[inline]
            fn generate_range_inclusive(rng: &mut Parrot, min: $t, max: $t) -> $t {
                assert!(min <= max, "Parrot::gen_range_inclusive: min must be <= max");
                let span = (max as $wide).wrapping_sub(min as $wide);
                // Overflow means the full sampler width: a raw draw.
                match span.checked_add(1) {
                    Some(count) => min.wrapping_add(rng.$below(count) as $t),
                    None => rng.next_u64() as $t,
                }
            }
        }
    )*};
}

impl_random_range_int! {
    u8: u32 => below_u32,
    i8: u32 => below_u32,
    u16: u32 => below_u32,
    i16: u32 => below_u32,
    u32: u32 => below_u32,
    i32: u32 => below_u32,
    u64: u64 => below_u64,
    i64: u64 => below_u64,
    usize: u64 => below_u64,
    isize: u64 => below_u64,
}

// Rounding can land `min + (max - min) * u` on `max`; the half-open sampler steps back.
macro_rules! impl_random_range_float {
    ($($t:ty => $next:ident),* $(,)?) => {$(
        impl RandomRange for $t {
            #[inline]
            fn generate_range(rng: &mut Parrot, min: $t, max: $t) -> $t {
                assert!(min <= max, "Parrot::gen_range: min must be <= max (and not NaN)");
                let value = min + (max - min) * rng.$next();
                if value < max {
                    value
                } else if min == max {
                    min
                } else {
                    max.next_down()
                }
            }

            #[inline]
            fn generate_range_inclusive(rng: &mut Parrot, min: $t, max: $t) -> $t {
                assert!(min <= max, "Parrot::gen_range_inclusive: min must be <= max (and not NaN)");
                min + (max - min) * rng.$next()
            }
        }
    )*};
}

impl_random_range_float! {
    f64 => next_f64,
    f32 => next_f32,
}

impl Parrot {
    /// Generates a random value in `[min, max)`, for every primitive integer
    /// type and `f32`/`f64`. Floats never return `max`; `min == max` returns `min`.
    ///
    /// # Panics
    ///
    /// Panics if `min >= max` for integers, or `min > max` (or `NaN`) for floats.
    #[inline]
    pub fn gen_range<T: RandomRange>(&mut self, min: T, max: T) -> T {
        T::generate_range(self, min, max)
    }

    /// Generates a random value in `[min, max]`; the way to draw a type's full span.
    ///
    /// # Panics
    ///
    /// Panics if `min > max`, or if either float bound is `NaN`.
    #[inline]
    pub fn gen_range_inclusive<T: RandomRange>(&mut self, min: T, max: T) -> T {
        T::generate_range_inclusive(self, min, max)
    }

    /// [`Parrot::gen_range`] / [`Parrot::gen_range_inclusive`] with `a..b` / `a..=b` syntax.
    #[inline]
    pub fn gen_in_range<T, R: SampleRange<T>>(&mut self, range: R) -> T {
        range.sample(self)
    }
}
