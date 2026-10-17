use parrot::Perlin;

// 5. NOISE REPEATABILITY
#[test]
fn test_noise_repeatability() {
    let noise1 = Perlin::new_from_str("test-seed");
    let noise2 = Perlin::new_from_str("test-seed");
    assert_eq!(noise1.noise2d(10.5, 20.1), noise2.noise2d(10.5, 20.1));
}

#[test]
fn test_noise_string_seeds() {
    // Perlin Noise String Seed
    let noise_str = Perlin::new_from_str("parrot");
    let noise_val = noise_str.noise2d(1.0, 2.0);
    assert_eq!(
        noise_str.noise2d(1.0, 2.0),
        noise_val,
        "TEST Failed: Perlin noise from string seed was not deterministic"
    );
}

#[test]
fn test_noise_wrapping() {
    let noise = Perlin::new_from_str("wrapping-seed");

    let wrap_x = 10;
    let wrap_y = 10;

    let val1 = noise.noise2d_wrapped(1.5, 2.5, wrap_x, wrap_y);
    // Exact same relative position but one period to the right and up
    let val2 = noise.noise2d_wrapped(11.5, 12.5, wrap_x, wrap_y);
    // Same relative position but negative wrap offset
    let val3 = noise.noise2d_wrapped(-8.5, -7.5, wrap_x, wrap_y);

    assert_eq!(
        val1, val2,
        "Wrapped noise should repeat perfectly at the given period"
    );
    assert_eq!(
        val1, val3,
        "Wrapped noise should handle negative wrapping correctly"
    );

    // 1. Proof of Difference
    // Prove standard noise does NOT naturally repeat at a period of 10
    assert_ne!(
        noise.noise2d(1.5, 2.5),
        noise.noise2d(11.5, 12.5),
        "Standard noise should not accidentally repeat at period 10"
    );

    // 2. Asymmetric and Multi-Period Wrapping
    let asym_val1 = noise.noise2d_wrapped(3.1, 4.2, 10, 20);
    // x is 3 periods away (+30), y is -2 periods away (-40)
    let asym_val2 = noise.noise2d_wrapped(33.1, -35.8, 10, 20);
    assert!(
        (asym_val1 - asym_val2).abs() < 1e-10,
        "Asymmetric and multi-period wrapping should repeat correctly. Left: {}, Right: {}",
        asym_val1,
        asym_val2
    );

    // 3. The 256 Equivalence
    // Standard noise inherently wraps at 256. Verify our wrapped logic perfectly mirrors it.
    let std_val = noise.noise2d(300.7, -45.3);
    let wrap_256_val = noise.noise2d_wrapped(300.7, -45.3, 256, 256);
    assert_eq!(
        std_val, wrap_256_val,
        "noise2d_wrapped at period 256 should match standard noise2d"
    );
}

// 6. 3D NOISE
#[test]
fn test_noise3d_repeatability() {
    let noise1 = Perlin::new_from_str("test-seed");
    let noise2 = Perlin::new_from_str("test-seed");
    assert_eq!(
        noise1.noise3d(10.5, 20.1, -4.7),
        noise2.noise3d(10.5, 20.1, -4.7)
    );
}

#[test]
fn test_noise3d_is_zero_on_the_lattice() {
    // Gradient noise is zero at every lattice point by construction: each
    // corner's offset vector is zero there. This is the cheapest check that the
    // eight corners are wired to the right hashes.
    let noise = Perlin::new(42);
    for x in -3..3 {
        for y in -3..3 {
            for z in -3..3 {
                let val = noise.noise3d(x as f64, y as f64, z as f64);
                assert!(
                    val.abs() < 1e-12,
                    "noise3d({x}, {y}, {z}) was {val}, expected 0.0"
                );
            }
        }
    }
}

#[test]
fn test_noise3d_range_and_spread() {
    let noise = Perlin::new(1234);
    let (mut min, mut max) = (f64::MAX, f64::MIN);
    let mut sum = 0.0;
    let samples = 100_000;
    for i in 0..samples {
        let t = i as f64;
        let val = noise.noise3d(t * 0.0137, t * 0.0219, t * 0.0071);
        assert!(
            (-1.0..=1.0).contains(&val),
            "noise3d escaped [-1, 1] with {val}"
        );
        min = min.min(val);
        max = max.max(val);
        sum += val;
    }
    // A field pinned near zero would satisfy the bound above and be useless.
    assert!(
        min < -0.5 && max > 0.5,
        "noise3d only spanned {min}..{max}, which is not a usable field"
    );
    let mean = sum / samples as f64;
    assert!(mean.abs() < 0.05, "noise3d is biased: mean was {mean}");
}

#[test]
fn test_noise3d_is_continuous() {
    // Neighbouring samples must not jump: a discontinuity in the field is a
    // cliff in whatever terrain is generated from it.
    let noise = Perlin::new_from_str("continuity");
    for i in 0..5_000 {
        let t = i as f64 * 0.037;
        let (x, y, z) = (t, t * 0.61, t * -0.29);
        let step = 1e-4;
        let delta = (noise.noise3d(x + step, y, z) - noise.noise3d(x, y, z)).abs();
        assert!(
            delta < 0.01,
            "noise3d jumped {delta} across a step of {step} near ({x}, {y}, {z})"
        );
    }
}

#[test]
fn test_noise3d_varies_along_every_axis() {
    // A field that silently ignored one of its inputs would pass every test
    // above, so check each axis moves the value on its own.
    //
    // Sampled over many points rather than one: the first version of this test
    // compared the cube centres (0.5, 0.5, 0.5) and (0.5, 0.5, 1.5) and failed,
    // because at a cube centre every fade is exactly 0.5 and the result is a
    // plain mean of the eight corner gradients, a value that collides readily.
    // The field was fine; the test was measuring one unlucky point.
    let noise = Perlin::new(99);
    for (axis, delta) in [
        ("x", (1.0, 0.0, 0.0)),
        ("y", (0.0, 1.0, 0.0)),
        ("z", (0.0, 0.0, 1.0)),
    ] {
        let mut differing = 0;
        let samples = 500;
        for i in 0..samples {
            let (x, y, z) = (i as f64 * 0.31, i as f64 * -0.17, i as f64 * 0.23);
            let moved = noise.noise3d(x + delta.0 * 0.37, y + delta.1 * 0.37, z + delta.2 * 0.37);
            if (moved - noise.noise3d(x, y, z)).abs() > 1e-9 {
                differing += 1;
            }
        }
        assert!(
            differing > samples * 9 / 10,
            "moving along {axis} changed the field in only {differing}/{samples} samples"
        );
    }
}

// Coordinate-handling regressions.

#[test]
fn test_wrapped_noise_survives_huge_coordinates() {
    let noise = Perlin::new(42);
    for x in [3.0e9f64, -3.0e9, 1.0e18, f64::MAX] {
        let v = noise.noise2d_wrapped(x, 0.0, 10, 10);
        assert!(
            (-1.0..=1.0).contains(&v),
            "noise2d_wrapped({x}) returned {v}, outside [-1.0, 1.0]"
        );
    }
}

#[test]
fn test_noise_stays_in_range_for_extreme_coordinates() {
    let noise = Perlin::new(42);
    for x in [
        1.0e18f64,
        1.0e30,
        1.0e300,
        f64::MAX,
        -1.0e30,
        f64::INFINITY,
        f64::NAN,
    ] {
        for f in [noise.noise2d(x, 0.25), noise.noise3d(x, 0.25, 0.5)] {
            assert!(
                (-1.0..=1.0).contains(&f),
                "noise at x={x} returned {f}, outside the documented [-1.0, 1.0]"
            );
        }
    }
}

#[test]
fn test_noise_tiles_with_period_256_past_2_pow_31() {
    let noise = Perlin::new(42);
    let base = 2_147_483_648.0f64; // 2^31

    // The field must vary from cell to cell.
    let a = noise.noise2d(base + 0.25, 0.25);
    let b = noise.noise2d(base + 1000.0 + 0.25, 0.25);
    assert_ne!(
        a, b,
        "field is constant past 2^31; the lattice cell is pinned"
    );

    // And tile with period 256 on both sides of 2^31.
    for x in [0.25f64, 100.75, base + 0.25, base + 100.75] {
        assert_eq!(
            noise.noise2d(x, 0.25),
            noise.noise2d(x + 256.0, 0.25),
            "noise2d is not period-256 in x at {x}"
        );
    }
}

#[test]
fn test_2d_gradients_are_not_axis_aligned() {
    // Sampling a circle inside one cell should vary smoothly rather than snap
    // to the axes.
    let noise = Perlin::new(1234);
    let mut distinct = std::collections::HashSet::new();
    for i in 0..64 {
        let t = i as f64 / 64.0 * std::f64::consts::TAU;
        let v = noise.noise2d(10.5 + 0.4 * t.cos(), 20.5 + 0.4 * t.sin());
        distinct.insert((v * 1.0e6) as i64);
    }
    assert!(
        distinct.len() > 50,
        "only {} distinct values around a cell; gradients look degenerate",
        distinct.len()
    );
}

#[test]
fn test_seed_is_readable_without_consuming() {
    let noise = Perlin::new(9876);
    assert_eq!(noise.seed(), 9876);
    assert_eq!(u64::from(&noise), 9876);
    let _ = noise.noise2d(0.5, 0.5);
    assert_eq!(u64::from(noise), 9876);
}

// Golden values for the 0.11.0 seeding, gradient set and 3D normalisation.
#[test]
fn test_noise2d_golden_values() {
    let noise = Perlin::new(42);
    assert_eq!(noise.noise2d(0.25, 0.25), 0.24911070368236937);
    assert_eq!(noise.noise2d(10.5, -3.2), 0.2627524189008823);
    assert_eq!(noise.noise2d(123.456, 78.9), 0.00568210367986649);
}

#[test]
fn test_noise3d_golden_values() {
    let noise = Perlin::new(42);
    assert_eq!(noise.noise3d(0.25, 0.25, 0.25), -0.4016499999264622);
    assert_eq!(noise.noise3d(10.5, -3.2, 0.7), 0.16415973300236436);
}

#[test]
fn test_noise1d_golden_and_properties() {
    let noise = Perlin::new(42);
    assert_eq!(noise.noise1d(0.25), -0.29296875);
    assert_eq!(noise.noise1d(12.75), -0.603515625);

    for x in -5..5 {
        assert_eq!(
            noise.noise1d(x as f64),
            0.0,
            "noise1d is zero on the lattice"
        );
    }
    let (mut min, mut max) = (f64::MAX, f64::MIN);
    for i in 0..100_000 {
        let v = noise.noise1d(i as f64 * 0.0173);
        assert!((-1.0..=1.0).contains(&v));
        min = min.min(v);
        max = max.max(v);
    }
    assert!(min < -0.9 && max > 0.9, "noise1d only spanned {min}..{max}");
    assert_eq!(
        noise.noise1d(3.25),
        noise.noise1d(3.25 + 256.0),
        "period 256"
    );
}

#[test]
fn test_noise3d_wrapped_tiles() {
    let noise = Perlin::new_from_str("tiling-3d");
    let v = noise.noise3d_wrapped(1.5, 2.5, 3.5, 8, 16, 4);
    assert_eq!(v, noise.noise3d_wrapped(9.5, 2.5, 3.5, 8, 16, 4));
    assert_eq!(v, noise.noise3d_wrapped(1.5, 18.5, 3.5, 8, 16, 4));
    assert_eq!(v, noise.noise3d_wrapped(1.5, 2.5, -0.5, 8, 16, 4));
    assert_eq!(v, noise.noise3d_wrapped(-6.5, -13.5, 7.5, 8, 16, 4));
    assert_ne!(noise.noise3d(1.5, 2.5, 3.5), noise.noise3d(9.5, 2.5, 3.5));
    assert_eq!(
        noise.noise3d(300.7, -45.3, 2.2),
        noise.noise3d_wrapped(300.7, -45.3, 2.2, 256, 256, 256)
    );
    assert_eq!(
        Perlin::new(42).noise3d_wrapped(10.5, -3.2, 0.7, 16, 16, 4),
        -0.048535654003161774
    );
}

#[test]
#[should_panic(expected = "wrap_z must be in the range 1..=256")]
fn test_noise3d_wrapped_rejects_zero_period() {
    Perlin::new(1).noise3d_wrapped(0.5, 0.5, 0.5, 8, 8, 0);
}

#[test]
fn test_octaves() {
    let noise = Perlin::new(42);
    assert_eq!(
        noise.noise2d_octaves(10.5, -3.2, 4, 2.0, 0.5),
        0.1987306369251092
    );
    assert_eq!(
        noise.noise3d_octaves(10.5, -3.2, 0.7, 4, 2.0, 0.5),
        0.139573970765644
    );
    // One octave is plain noise.
    assert_eq!(
        noise.noise2d_octaves(3.3, 4.4, 1, 2.0, 0.5),
        noise.noise2d(3.3, 4.4)
    );
    assert_eq!(
        noise.noise3d_octaves(3.3, 4.4, 5.5, 1, 2.0, 0.5),
        noise.noise3d(3.3, 4.4, 5.5)
    );
    // Stays bounded for any parameters.
    for i in 0..20_000 {
        let t = i as f64 * 0.013;
        let a = noise.noise2d_octaves(t, t * 0.7, 8, 2.3, 0.9);
        let b = noise.noise3d_octaves(t, t * 0.7, -t, 6, 1.9, 0.6);
        assert!((-1.0..=1.0).contains(&a) && (-1.0..=1.0).contains(&b));
    }
}

#[test]
#[should_panic(expected = "octaves must be at least 1")]
fn test_octaves_rejects_zero() {
    Perlin::new(1).noise2d_octaves(0.5, 0.5, 0, 2.0, 0.5);
}

// The 0.10.0 overshoots: 2D by one ulp at an all-inward cell centre, 3D by
// ~0.3% near one. Both are now inside the contract; sweep cell centres and a
// neighbourhood of the worst-known 3D point for every seed below.
#[test]
fn test_noise_never_exceeds_unit_range() {
    for seed in 0..16u64 {
        let noise = Perlin::new(seed);
        for cx in 0..256 {
            for cy in 0..256 {
                let v = noise.noise2d(cx as f64 + 0.5, cy as f64 + 0.5);
                assert!(v.abs() <= 1.0, "seed {seed}: noise2d({cx}.5, {cy}.5) = {v}");
            }
        }
        for cx in 0..32 {
            for cy in 0..32 {
                for cz in 0..32 {
                    for (dx, dz) in [(0.5, 0.5), (0.48, 0.48), (0.355, 0.5)] {
                        let (x, y, z) = (cx as f64 + dx, cy as f64 + 0.5, cz as f64 + dz);
                        let v = noise.noise3d(x, y, z);
                        assert!(v.abs() <= 1.0, "seed {seed}: noise3d({x}, {y}, {z}) = {v}");
                    }
                }
            }
        }
    }
    // The exact coordinates found to overshoot in 0.10.0.
    assert!(Perlin::new(0).noise2d(4.5, 208.5).abs() <= 1.0);
    assert!(Perlin::new(0).noise3d(25.48, 23.5, 12.48).abs() <= 1.0);
}

#[test]
fn test_noise2d_reaches_the_full_range() {
    // A cell whose four corners all point inward hits exactly 1.0 at its centre.
    let mut hit_top = false;
    let mut hit_bottom = false;
    for seed in 0..64u64 {
        let noise = Perlin::new(seed);
        for cx in 0..256 {
            for cy in 0..256 {
                let v = noise.noise2d(cx as f64 + 0.5, cy as f64 + 0.5);
                hit_top |= v == 1.0;
                hit_bottom |= v == -1.0;
            }
        }
    }
    assert!(
        hit_top && hit_bottom,
        "the 2D field no longer spans [-1, 1]"
    );
}

#[test]
fn test_perlin_equality_and_debug() {
    let a = Perlin::new(5);
    assert_eq!(a, Perlin::new(5));
    assert_eq!(a, a.clone());
    assert_ne!(a, Perlin::new(6));
    assert_eq!(format!("{a:?}"), "Perlin { seed: 5 }");
    assert_eq!(Perlin::new_from_str("x"), Perlin::new_from_str("x"));
}
