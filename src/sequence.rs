//! Slice operations: shuffling and choosing.

use crate::Parrot;

mod sealed {
    pub trait Sealed {}
}

/// A weight type accepted by [`Parrot::choose_weighted`].
///
/// Implemented for `u32`, `u64`, `usize`, `f32` and `f64`. Integer weights are
/// exact; float weights must be finite and non-negative.
pub trait Weight: Copy + PartialOrd + sealed::Sealed {
    #[doc(hidden)]
    const ZERO: Self;

    #[doc(hidden)]
    fn accumulate(total: Self, weight: Self) -> Option<Self>;

    #[doc(hidden)]
    fn draw(rng: &mut Parrot, total: Self) -> Self;

    #[doc(hidden)]
    fn sub(self, other: Self) -> Self;
}

macro_rules! impl_weight_int {
    ($($t:ty => $draw:expr),* $(,)?) => {$(
        impl sealed::Sealed for $t {}
        impl Weight for $t {
            const ZERO: Self = 0;
            #[inline]
            fn accumulate(total: Self, weight: Self) -> Option<Self> {
                total.checked_add(weight)
            }
            #[inline]
            fn draw(rng: &mut Parrot, total: Self) -> Self {
                $draw(rng, total)
            }
            #[inline]
            fn sub(self, other: Self) -> Self {
                self - other
            }
        }
    )*};
}

impl_weight_int! {
    u32 => |rng: &mut Parrot, total: u32| rng.below_u32(total),
    u64 => |rng: &mut Parrot, total: u64| rng.below_u64(total),
    usize => |rng: &mut Parrot, total: usize| rng.below_u64(total as u64) as usize,
}

macro_rules! impl_weight_float {
    ($($t:ty => $next:ident),* $(,)?) => {$(
        impl sealed::Sealed for $t {}
        impl Weight for $t {
            const ZERO: Self = 0.0;
            #[inline]
            fn accumulate(total: Self, weight: Self) -> Option<Self> {
                // `>= 0.0` also rejects NaN.
                if weight.is_finite() && weight >= 0.0 {
                    Some(total + weight)
                } else {
                    None
                }
            }
            #[inline]
            fn draw(rng: &mut Parrot, total: Self) -> Self {
                rng.$next() * total
            }
            #[inline]
            fn sub(self, other: Self) -> Self {
                self - other
            }
        }
    )*};
}

impl_weight_float! {
    f32 => next_f32,
    f64 => next_f64,
}

impl Parrot {
    /// Shuffles a slice in place (Fisher–Yates), one draw per element after the first.
    pub fn shuffle<T>(&mut self, slice: &mut [T]) {
        for i in (1..slice.len()).rev() {
            let j = self.below_u64(i as u64 + 1) as usize;
            slice.swap(i, j);
        }
    }

    /// Moves `amount` uniformly chosen elements, in random order, to the front
    /// and returns `(chosen, rest)`. Costs `amount` draws, not a full shuffle.
    pub fn partial_shuffle<'a, T>(
        &mut self,
        slice: &'a mut [T],
        amount: usize,
    ) -> (&'a mut [T], &'a mut [T]) {
        let len = slice.len();
        let amount = amount.min(len);
        // The last position has one candidate and needs no draw.
        for i in 0..amount.min(len.saturating_sub(1)) {
            let j = i + self.below_u64((len - i) as u64) as usize;
            slice.swap(i, j);
        }
        slice.split_at_mut(amount)
    }

    /// Picks one element uniformly at random; `None` (and no draw) for an empty slice.
    pub fn choose<'a, T>(&mut self, slice: &'a [T]) -> Option<&'a T> {
        if slice.is_empty() {
            return None;
        }
        let i = self.below_u64(slice.len() as u64) as usize;
        Some(&slice[i])
    }

    /// Mutable [`Parrot::choose`].
    pub fn choose_mut<'a, T>(&mut self, slice: &'a mut [T]) -> Option<&'a mut T> {
        if slice.is_empty() {
            return None;
        }
        let i = self.below_u64(slice.len() as u64) as usize;
        Some(&mut slice[i])
    }

    /// Picks one element with probability proportional to its weight.
    ///
    /// `weight` is called twice per element. Zero-weight elements are never
    /// chosen; `None` if the slice is empty or every weight is zero.
    ///
    /// # Panics
    ///
    /// Panics if an integer total overflows, or a float weight is negative, `NaN`
    /// or infinite.
    ///
    /// # Example
    ///
    /// ```
    /// use parrot::Parrot;
    ///
    /// struct Drop { name: &'static str, weight: u32 }
    /// let table = [
    ///     Drop { name: "gold", weight: 70 },
    ///     Drop { name: "potion", weight: 25 },
    ///     Drop { name: "sword", weight: 5 },
    /// ];
    ///
    /// let mut rng = Parrot::new(42);
    /// let drop = rng.choose_weighted(&table, |d| d.weight).unwrap();
    /// ```
    pub fn choose_weighted<'a, T, W, F>(&mut self, slice: &'a [T], weight: F) -> Option<&'a T>
    where
        W: Weight,
        F: Fn(&T) -> W,
    {
        let mut total = W::ZERO;
        for item in slice {
            total = W::accumulate(total, weight(item)).expect(
                "Parrot::choose_weighted: weights must be finite, non-negative and not overflow",
            );
        }
        if total <= W::ZERO {
            return None;
        }

        let mut remaining = W::draw(self, total);
        let mut last_positive = None;
        for item in slice {
            let w = weight(item);
            if w > W::ZERO {
                if remaining < w {
                    return Some(item);
                }
                remaining = remaining.sub(w);
                last_positive = Some(item);
            }
        }
        last_positive
    }
}
