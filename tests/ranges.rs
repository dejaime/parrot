//! Bounded draws: integer/float ranges, inclusive ranges, range syntax, ratios.

use parrot::Parrot;

#[test]
fn test_usize_and_isize_ranges() {
    let mut rng = Parrot::new(1);
    let items = [10, 20, 30, 40];
    for _ in 0..1000 {
        let i = rng.gen_range(0, items.len());
        assert!(i < items.len());
        let j: isize = rng.gen_range(-3, 3);
        assert!((-3..3).contains(&j));
    }
}

#[test]
fn test_usize_draws_through_the_u64_path() {
    // A `usize` range must give the same values as the same `u64` range, so
    // 32- and 64-bit builds agree.
    let mut a = Parrot::new(77);
    let mut b = Parrot::new(77);
    for _ in 0..1000 {
        assert_eq!(a.gen_range(3usize, 1000) as u64, b.gen_range(3u64, 1000));
    }
    let mut a = Parrot::new(78);
    let mut b = Parrot::new(78);
    for _ in 0..1000 {
        assert_eq!(a.gen_range(-50isize, 50) as i64, b.gen_range(-50i64, 50));
    }
}

#[test]
fn test_inclusive_ranges_reach_both_ends() {
    let mut rng = Parrot::new(2);
    let mut seen_min = false;
    let mut seen_max = false;
    for _ in 0..10_000 {
        let v = rng.gen_range_inclusive(1u8, 6);
        assert!((1..=6).contains(&v));
        seen_min |= v == 1;
        seen_max |= v == 6;
    }
    assert!(seen_min && seen_max);

    // min == max is a single-value range, not a panic.
    assert_eq!(rng.gen_range_inclusive(9i32, 9), 9);
}

#[test]
fn test_inclusive_full_span_is_a_raw_draw() {
    // `0..=u64::MAX` cannot be expressed exclusively; it must be the raw stream.
    let mut a = Parrot::new(3);
    let mut b = Parrot::new(3);
    for _ in 0..100 {
        assert_eq!(a.gen_range_inclusive(0u64, u64::MAX), b.next_u64());
    }
    let mut a = Parrot::new(4);
    let mut b = Parrot::new(4);
    for _ in 0..100 {
        assert_eq!(a.gen_range_inclusive(i64::MIN, i64::MAX), b.next_i64());
        assert_eq!(a.gen_range_inclusive(0u32, u32::MAX), b.next_u32());
        assert_eq!(a.gen_range_inclusive(i32::MIN, i32::MAX), b.next_i32());
    }
    // Narrow types are never the full sampler width, so they go through the
    // bounded path; just check the bounds hold.
    let mut rng = Parrot::new(5);
    for _ in 0..1000 {
        let _: u8 = rng.gen_range_inclusive(0, u8::MAX);
        let v: i8 = rng.gen_range_inclusive(i8::MIN, i8::MAX);
        let _ = v;
        let _: u16 = rng.gen_range_inclusive(0, u16::MAX);
    }
}

#[test]
fn test_inclusive_is_unbiased_at_the_top() {
    // 0..=2 has three outcomes; a naive `% 3` of a 32-bit draw would be biased.
    let mut rng = Parrot::new(6);
    let mut counts = [0u32; 3];
    for _ in 0..30_000 {
        counts[rng.gen_range_inclusive(0usize, 2)] += 1;
    }
    for c in counts {
        assert!((c as i64 - 10_000).abs() < 400, "counts {counts:?}");
    }
}

#[test]
fn test_gen_in_range_accepts_both_syntaxes() {
    let mut a = Parrot::new(8);
    let mut b = Parrot::new(8);
    for _ in 0..100 {
        assert_eq!(a.gen_in_range(10..20), b.gen_range(10, 20));
        assert_eq!(a.gen_in_range(1..=6), b.gen_range_inclusive(1, 6));
        assert_eq!(a.gen_in_range(0.0..1.0), b.gen_range(0.0, 1.0));
    }
}

#[test]
fn test_float_range_never_returns_max() {
    let mut rng = Parrot::new(3);
    // Ranges a handful of ulps wide, where `min + (max - min) * u` rounds onto max.
    let (min, max) = (1.0e8f32, 1.0e8f32 + 8.0);
    for _ in 0..50_000 {
        let v = rng.gen_range(min, max);
        assert!(v >= min && v < max, "f32 {v} escaped [{min}, {max})");
    }
    let (min, max) = (1.0e16f64, 1.0e16f64 + 2.0);
    for _ in 0..50_000 {
        let v = rng.gen_range(min, max);
        assert!(v >= min && v < max, "f64 {v} escaped [{min}, {max})");
    }
}

#[test]
fn test_float_range_allows_equal_bounds() {
    let mut rng = Parrot::new(3);
    assert_eq!(rng.gen_range(0.25f32, 0.25), 0.25);
    assert_eq!(rng.gen_range(-7.5f64, -7.5), -7.5);
}

#[test]
#[should_panic(expected = "min must be <= max")]
fn test_float_range_rejects_nan() {
    Parrot::new(1).gen_range(f64::NAN, 1.0);
}

#[test]
#[should_panic(expected = "min must be < max")]
fn test_int_range_rejects_empty() {
    Parrot::new(1).gen_range(5, 5);
}

#[test]
fn test_next_f32_uses_24_bits() {
    let mut rng = Parrot::new(9);
    let mut odd_last_bit = false;
    for _ in 0..1000 {
        let f = rng.next_f32();
        assert!((0.0..1.0).contains(&f));
        // A 22-bit source could never set the lowest significand bits of a
        // value in [0.5, 1).
        if f >= 0.5 && (f.to_bits() & 0b11) != 0 {
            odd_last_bit = true;
        }
    }
    assert!(
        odd_last_bit,
        "next_f32 is not using its full 24-bit resolution"
    );
}

#[test]
fn test_narrow_raw_draws_cover_their_type() {
    let mut rng = Parrot::new(10);
    let mut seen = [false; 256];
    for _ in 0..20_000 {
        seen[rng.next_u8() as usize] = true;
    }
    assert!(seen.iter().all(|&s| s), "next_u8 missed a value");
    let (mut neg, mut pos) = (false, false);
    for _ in 0..1000 {
        let v = rng.next_i16();
        neg |= v < 0;
        pos |= v > 0;
        let _ = rng.next_u16();
        let _ = rng.next_i8();
    }
    assert!(neg && pos);
}

#[test]
fn test_next_bool_is_fair() {
    let mut rng = Parrot::new(11);
    let heads = (0..100_000).filter(|_| rng.next_bool()).count();
    assert!((heads as i64 - 50_000).abs() < 1_000, "heads {heads}");
}

#[test]
fn test_gen_ratio_is_exact() {
    let mut rng = Parrot::new(12);
    let hits = (0..200_000).filter(|_| rng.gen_ratio(1, 20)).count();
    assert!((hits as i64 - 10_000).abs() < 500, "hits {hits}");
    assert!(!rng.gen_ratio(0, 5));
    assert!(rng.gen_ratio(5, 5));
}

#[test]
#[should_panic(expected = "numerator <= denominator")]
fn test_gen_ratio_rejects_bad_ratio() {
    Parrot::new(1).gen_ratio(3, 2);
}

#[test]
fn test_fill_bytes_matches_next_u64_le() {
    let mut a = Parrot::new(13);
    let mut b = Parrot::new(13);
    let mut buf = [0u8; 19];
    a.fill_bytes(&mut buf);
    let w0 = b.next_u64().to_le_bytes();
    let w1 = b.next_u64().to_le_bytes();
    let w2 = b.next_u64().to_le_bytes();
    assert_eq!(&buf[..8], &w0);
    assert_eq!(&buf[8..16], &w1);
    assert_eq!(&buf[16..], &w2[..3]);
    assert_eq!(a, b, "fill_bytes consumed a different number of words");

    let mut words = [0u64; 4];
    a.fill_u64(&mut words);
    for w in words {
        assert_eq!(w, b.next_u64());
    }
}
