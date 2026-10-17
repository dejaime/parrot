//! `sqrt` and `ln` that return the same bits on every platform.
//!
//! IEEE 754 requires `sqrt` to be correctly rounded, so every hardware unit
//! agrees: [`sqrt`] uses `std` or a `core::arch` intrinsic where available and
//! a correctly rounded integer fallback elsewhere. No platform `ln` makes such
//! a promise, so [`ln`] is always computed here from `+ - * /`.

use core::f64::consts::{LN_2, SQRT_2};

const MANTISSA_MASK: u64 = 0x000F_FFFF_FFFF_FFFF;
const EXPONENT_ONE: u64 = 1023 << 52;

/// Correctly rounded square root of an `f64`.
#[inline]
pub(crate) fn sqrt(x: f64) -> f64 {
    sqrt_impl(x)
}

/// Correctly rounded square root of an `f32`; the double rounding through `f64`
/// is harmless because 53 >= 2·24 + 2.
#[inline]
pub(crate) fn sqrt_f32(x: f32) -> f32 {
    sqrt(x as f64) as f32
}

#[cfg(feature = "std")]
#[inline]
fn sqrt_impl(x: f64) -> f64 {
    x.sqrt()
}

#[cfg(all(
    not(feature = "std"),
    any(
        target_arch = "x86_64",
        all(target_arch = "x86", target_feature = "sse2")
    )
))]
#[inline]
fn sqrt_impl(x: f64) -> f64 {
    #[cfg(target_arch = "x86")]
    use core::arch::x86::{__m128d, _mm_cvtsd_f64, _mm_set_sd, _mm_sqrt_sd};
    #[cfg(target_arch = "x86_64")]
    use core::arch::x86_64::{__m128d, _mm_cvtsd_f64, _mm_set_sd, _mm_sqrt_sd};
    // SAFETY: SSE2 is guaranteed by the cfg. The `unsafe` is for toolchains
    // where these intrinsics are still `unsafe fn`.
    #[allow(unused_unsafe)]
    unsafe {
        let v: __m128d = _mm_set_sd(x);
        _mm_cvtsd_f64(_mm_sqrt_sd(v, v))
    }
}

#[cfg(all(not(feature = "std"), target_arch = "aarch64"))]
#[inline]
fn sqrt_impl(x: f64) -> f64 {
    use core::arch::aarch64::{vdup_n_f64, vget_lane_f64, vsqrt_f64};
    // SAFETY: NEON is baseline on AArch64.
    #[allow(unused_unsafe)]
    unsafe {
        vget_lane_f64::<0>(vsqrt_f64(vdup_n_f64(x)))
    }
}

#[cfg(all(
    not(feature = "std"),
    target_arch = "wasm32",
    target_feature = "simd128"
))]
#[inline]
fn sqrt_impl(x: f64) -> f64 {
    use core::arch::wasm32::{f64x2_extract_lane, f64x2_splat, f64x2_sqrt};
    f64x2_extract_lane::<0>(f64x2_sqrt(f64x2_splat(x)))
}

#[cfg(not(any(
    feature = "std",
    target_arch = "x86_64",
    all(target_arch = "x86", target_feature = "sse2"),
    target_arch = "aarch64",
    all(target_arch = "wasm32", target_feature = "simd128")
)))]
#[inline]
fn sqrt_impl(x: f64) -> f64 {
    sqrt_soft(x)
}

/// Correctly rounded square root in integer arithmetic: a 56-bit integer root
/// of the scaled significand, rounded to 53 bits with the remainder as sticky.
#[cfg_attr(
    any(
        feature = "std",
        target_arch = "x86_64",
        all(target_arch = "x86", target_feature = "sse2"),
        target_arch = "aarch64",
        all(target_arch = "wasm32", target_feature = "simd128")
    ),
    allow(dead_code)
)]
pub(crate) fn sqrt_soft(x: f64) -> f64 {
    if x.is_nan() || x < 0.0 {
        return f64::NAN;
    }
    if x == 0.0 || x == f64::INFINITY {
        return x;
    }

    let bits = x.to_bits();
    let mut exponent = ((bits >> 52) & 0x7FF) as i32;
    let mut man = bits & MANTISSA_MASK;
    if exponent == 0 {
        // Subnormal: normalise.
        let shift = man.leading_zeros() - 11;
        man <<= shift;
        exponent = 1 - shift as i32;
    } else {
        man |= 1 << 52;
    }

    // x = man * 2^e; make e even.
    let mut e = exponent - 1075;
    if e & 1 != 0 {
        man <<= 1;
        e -= 1;
    }

    // man in [2^52, 2^54), so the root of `man << 58` has 56 bits: 3 spare.
    let n = (man as u128) << 58;
    let s = isqrt(n, man);
    let exact = s * s == n;

    let mut r = s >> 3;
    let low = s & 7;
    // Round to nearest, ties to even.
    if low > 4 || (low == 4 && (!exact || r & 1 == 1)) {
        r += 1;
    }

    let mut result_exp = e / 2 - 29 + 3;
    if r == 1 << 53 {
        r >>= 1;
        result_exp += 1;
    }
    // The root of a finite positive double is always normal.
    let biased = (result_exp + 1075) as u64;
    f64::from_bits((biased << 52) | (r as u64 & MANTISSA_MASK))
}

/// Floor of the square root of `n = man << 58`: a float estimate polished by
/// integer Newton steps from above.
fn isqrt(n: u128, man: u64) -> u128 {
    let estimate = newton_sqrt(man as f64) * (1u64 << 29) as f64;
    // Start above the root so Newton descends monotonically.
    let mut x = estimate as u128 + 64;
    loop {
        let y = (x + n / x) >> 1;
        if y >= x {
            return x;
        }
        x = y;
    }
}

/// Square root to within a few ulps, only used to seed [`isqrt`].
fn newton_sqrt(x: f64) -> f64 {
    // 1/sqrt(x) bit hack, then four Newton steps (error 4% -> 2e-20).
    let mut y = f64::from_bits(0x5FE6_EB50_C7B5_37A9 - (x.to_bits() >> 1));
    for _ in 0..4 {
        y *= 1.5 - 0.5 * x * y * y;
    }
    let s = x * y;
    0.5 * (s + x / s)
}

/// Natural logarithm of a positive, finite `f64`, to a few ulps: `x = m * 2^e`
/// with `m` in `[sqrt(1/2), sqrt(2))`, then `ln(m) = 2 atanh((m - 1) / (m + 1))`.
pub(crate) fn ln(x: f64) -> f64 {
    debug_assert!(x > 0.0 && x.is_finite(), "ln domain is (0, inf)");

    let mut x = x;
    let mut exponent: i64 = 0;
    if x < f64::MIN_POSITIVE {
        // Subnormal: scale into the normal range.
        x *= (1u64 << 54) as f64;
        exponent -= 54;
    }

    let bits = x.to_bits();
    exponent += ((bits >> 52) & 0x7FF) as i64 - 1023;
    let mut m = f64::from_bits((bits & MANTISSA_MASK) | EXPONENT_ONE);
    if m > SQRT_2 {
        m *= 0.5;
        exponent += 1;
    }

    let s = (m - 1.0) / (m + 1.0);
    let s2 = s * s;
    // Horner form of 1 + s²/3 + s⁴/5 + ... + s²⁰/21.
    let series = 1.0
        + s2 * (1.0 / 3.0
            + s2 * (1.0 / 5.0
                + s2 * (1.0 / 7.0
                    + s2 * (1.0 / 9.0
                        + s2 * (1.0 / 11.0
                            + s2 * (1.0 / 13.0
                                + s2 * (1.0 / 15.0
                                    + s2 * (1.0 / 17.0
                                        + s2 * (1.0 / 19.0 + s2 * (1.0 / 21.0))))))))));

    exponent as f64 * LN_2 + 2.0 * s * series
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use crate::Parrot;

    fn ulps_apart(a: f64, b: f64) -> u64 {
        (a.to_bits() as i64 - b.to_bits() as i64).unsigned_abs()
    }

    fn sqrt_inputs() -> impl Iterator<Item = f64> {
        let mut rng = Parrot::new(0xC0FFEE);
        let random = (0..2_000_000).map(move |_| f64::from_bits(rng.next_u64() >> 1));
        let squares = (1..200_000u64).map(|i| (i * i) as f64);
        let near_squares = (1..200_000u64).flat_map(|i| {
            let s = (i * i) as f64;
            [s.next_down(), s.next_up(), s * 0.25, s * 4.0]
        });
        let powers = (-1074..=1023).map(|e| 2f64.powi(e));
        let subnormals = (1..100_000u64).map(|i| f64::from_bits(i * 7919));
        let extremes = [f64::MAX, f64::MIN_POSITIVE, 5e-324, 1.0, 2.0, 0.5, 3.0];
        random
            .chain(squares)
            .chain(near_squares)
            .chain(powers)
            .chain(subnormals)
            .chain(extremes)
            .filter(|x| x.is_finite() && *x >= 0.0)
    }

    #[test]
    fn sqrt_soft_is_bit_identical_to_hardware() {
        for x in sqrt_inputs() {
            let (ours, theirs) = (sqrt_soft(x), x.sqrt());
            assert_eq!(
                ours.to_bits(),
                theirs.to_bits(),
                "sqrt_soft({x:e}) = {ours:e}, hardware {theirs:e}"
            );
        }
    }

    #[test]
    fn sqrt_dispatch_is_bit_identical_to_hardware() {
        for x in sqrt_inputs() {
            assert_eq!(sqrt(x).to_bits(), x.sqrt().to_bits(), "sqrt({x:e})");
        }
    }

    #[test]
    fn sqrt_f32_is_bit_identical_to_hardware() {
        for i in 0..4_000_000u32 {
            let x = f32::from_bits(i.wrapping_mul(2_654_435_761) >> 1);
            if !x.is_finite() {
                continue;
            }
            assert_eq!(sqrt_f32(x).to_bits(), x.sqrt().to_bits(), "sqrt_f32({x:e})");
        }
        for x in [0.0f32, 1.0, 2.0, f32::MAX, f32::MIN_POSITIVE, 1e-45] {
            assert_eq!(sqrt_f32(x).to_bits(), x.sqrt().to_bits());
        }
    }

    #[test]
    fn sqrt_special_values() {
        for f in [sqrt, sqrt_soft] {
            assert_eq!(f(0.0).to_bits(), 0.0f64.to_bits());
            assert_eq!(f(-0.0).to_bits(), (-0.0f64).to_bits());
            assert_eq!(f(f64::INFINITY), f64::INFINITY);
            assert!(f(-1.0).is_nan());
            assert!(f(f64::NEG_INFINITY).is_nan());
            assert!(f(f64::NAN).is_nan());
        }
    }

    #[test]
    fn ln_matches_std_within_a_few_ulps() {
        for i in 1..200_000u64 {
            for x in [
                i as f64 * 1e-3,
                i as f64 * 1e-320,
                i as f64 * 1e100,
                1.0 / i as f64,
                1.0 + i as f64 * 1e-9,
            ] {
                let (ours, theirs) = (ln(x), x.ln());
                let ok = ulps_apart(ours, theirs) <= 4 || (ours - theirs).abs() < 4e-16;
                assert!(ok, "ln({x}) = {ours} vs std {theirs}");
            }
        }
    }

    #[test]
    fn ln_special_values() {
        assert_eq!(ln(1.0), 0.0);
        assert!(ulps_apart(ln(2.0), LN_2) <= 1);
        assert!(ulps_apart(ln(f64::MAX), f64::MAX.ln()) <= 4);
        assert!(ulps_apart(ln(f64::MIN_POSITIVE), f64::MIN_POSITIVE.ln()) <= 4);
        assert!(ulps_apart(ln(5e-324), 5e-324f64.ln()) <= 4);
    }
}
