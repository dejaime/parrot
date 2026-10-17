//! Gaussian samples, unit vectors and points in a disc/ball, plus the portable
//! `sqrt`/`ln` they rest on (checked here against `std`, which the tests link).

use parrot::Parrot;

// --- Gaussian ----------------------------------------------------------------

#[test]
fn test_gaussian_golden() {
    let mut rng = Parrot::new(42);
    let mut hash = 0u64;
    for _ in 0..10_000 {
        hash ^= rng.next_gaussian().to_bits();
        hash = hash.rotate_left(7).wrapping_add(0x9E37_79B9_7F4A_7C15);
    }
    assert_eq!(hash, 1_077_793_589_358_191_173, "0.11.0 gaussian checksum");
}

#[test]
fn test_gaussian_moments() {
    let mut rng = Parrot::new(7);
    let n = 400_000;
    let (mut sum, mut sum2, mut sum3, mut sum4) = (0.0f64, 0.0, 0.0, 0.0);
    let mut within_1 = 0u32;
    for _ in 0..n {
        let z = rng.next_gaussian();
        assert!(z.is_finite());
        sum += z;
        sum2 += z * z;
        sum3 += z * z * z;
        sum4 += z * z * z * z;
        if z.abs() < 1.0 {
            within_1 += 1;
        }
    }
    let n = n as f64;
    let mean = sum / n;
    let var = sum2 / n - mean * mean;
    let skew = sum3 / n;
    let kurt = sum4 / n;
    assert!(mean.abs() < 0.01, "mean {mean}");
    assert!((var - 1.0).abs() < 0.01, "variance {var}");
    assert!(skew.abs() < 0.03, "skewness {skew}");
    assert!((kurt - 3.0).abs() < 0.1, "kurtosis {kurt}");
    let p1 = within_1 as f64 / n;
    assert!((p1 - 0.6827).abs() < 0.005, "P(|z|<1) = {p1}");
}

#[test]
fn test_gen_normal_scales_and_shifts() {
    let mut a = Parrot::new(8);
    let mut b = Parrot::new(8);
    for _ in 0..100 {
        let z = a.next_gaussian();
        assert_eq!(b.gen_normal(100.0, 15.0), 100.0 + 15.0 * z);
    }
}

// --- Geometry ----------------------------------------------------------------

fn len2(v: &[f32]) -> f32 {
    v.iter().map(|c| c * c).sum::<f32>()
}

#[test]
fn test_unit_vectors_have_unit_length() {
    let mut rng = Parrot::new(9);
    for _ in 0..10_000 {
        assert!((len2(&rng.gen_unit_vec2()) - 1.0).abs() < 1e-6);
        assert!((len2(&rng.gen_unit_vec3()) - 1.0).abs() < 1e-6);
        assert!((len2(&rng.gen_unit_quat()) - 1.0).abs() < 1e-6);
    }
}

#[test]
fn test_points_stay_inside_the_unit_ball() {
    let mut rng = Parrot::new(10);
    let (mut outer2, mut outer3) = (0u32, 0u32);
    let n = 100_000;
    for _ in 0..n {
        let p = rng.gen_in_unit_circle();
        let r2 = len2(&p);
        assert!(r2 <= 1.0 + 1e-6);
        // A uniform disc has half its points beyond r = 1/sqrt(2).
        if r2 > 0.5 {
            outer2 += 1;
        }
        let q = rng.gen_in_unit_sphere();
        let r2 = len2(&q);
        assert!(r2 <= 1.0 + 1e-6);
        // A uniform ball has half its points beyond r = 2^(-1/3).
        if r2 > 0.629_960_5 {
            outer3 += 1;
        }
    }
    let f2 = outer2 as f64 / n as f64;
    let f3 = outer3 as f64 / n as f64;
    assert!((f2 - 0.5).abs() < 0.01, "disc radial distribution {f2}");
    assert!((f3 - 0.5).abs() < 0.01, "ball radial distribution {f3}");
}

#[test]
fn test_unit_vec2_is_uniform_in_angle() {
    let mut rng = Parrot::new(11);
    let mut octants = [0u32; 8];
    let n = 80_000;
    for _ in 0..n {
        let [x, y] = rng.gen_unit_vec2();
        let mut o = 0;
        if y < 0.0 {
            o += 4;
        }
        if x < 0.0 {
            o += 2;
        }
        if x.abs() < y.abs() {
            o += 1;
        }
        octants[o] += 1;
    }
    for c in octants {
        assert!((c as i64 - n / 8).abs() < n / 80, "octants {octants:?}");
    }
}

#[test]
fn test_unit_vec3_and_quat_are_symmetric() {
    // Each coordinate should average to zero and have variance 1/d.
    let mut rng = Parrot::new(12);
    let n = 100_000;
    let mut sum3 = [0.0f64; 3];
    let mut sq3 = [0.0f64; 3];
    let mut sum4 = [0.0f64; 4];
    let mut sq4 = [0.0f64; 4];
    for _ in 0..n {
        let v = rng.gen_unit_vec3();
        for i in 0..3 {
            sum3[i] += v[i] as f64;
            sq3[i] += (v[i] * v[i]) as f64;
        }
        let q = rng.gen_unit_quat();
        for i in 0..4 {
            sum4[i] += q[i] as f64;
            sq4[i] += (q[i] * q[i]) as f64;
        }
    }
    for i in 0..3 {
        assert!((sum3[i] / n as f64).abs() < 0.01, "vec3 mean {sum3:?}");
        assert!(
            (sq3[i] / n as f64 - 1.0 / 3.0).abs() < 0.01,
            "vec3 var {sq3:?}"
        );
    }
    for i in 0..4 {
        assert!((sum4[i] / n as f64).abs() < 0.01, "quat mean {sum4:?}");
        assert!((sq4[i] / n as f64 - 0.25).abs() < 0.01, "quat var {sq4:?}");
    }
}

#[test]
fn test_geometry_golden() {
    // Checksum over every geometry sampler for seed 1; any change here is a
    // determinism break.
    let mut rng = Parrot::new(1);
    let hash = (0..1000).fold(0u64, |h, _| {
        let [x, y] = rng.gen_unit_vec2();
        let [a, b, c] = rng.gen_unit_vec3();
        let [p, q, r, s] = rng.gen_unit_quat();
        let [i, j] = rng.gen_in_unit_circle();
        let [k, l, m] = rng.gen_in_unit_sphere();
        [x, y, a, b, c, p, q, r, s, i, j, k, l, m]
            .iter()
            .fold(h, |h, v| h.rotate_left(5) ^ v.to_bits() as u64)
    });
    assert_eq!(hash, GEOMETRY_CHECKSUM, "0.11.0 geometry checksum");
}

const GEOMETRY_CHECKSUM: u64 = 4_125_519_183_894_462_732;

// --- Portable math -----------------------------------------------------------

// `sqrt` and `ln` are private, so they are checked through the public samplers
// that depend on them.
#[test]
fn test_portable_sqrt_matches_std() {
    // gen_unit_vec2 divides by sqrt(s) with s in (0, 1]. Compare the length of
    // the result to one computed with std's sqrt: a sqrt more than an ulp or
    // two off would show up as a length error well above 1e-7.
    let mut rng = Parrot::new(13);
    for _ in 0..100_000 {
        let [x, y] = rng.gen_unit_vec2();
        let len = ((x as f64) * (x as f64) + (y as f64) * (y as f64)).sqrt();
        assert!((len - 1.0).abs() < 2.0e-7, "unit vector length {len}");
    }
}

#[test]
fn test_gaussian_against_hardware_math() {
    // Reproduce the polar method with std's ln/sqrt from the same uniforms and
    // check the portable version agrees to ~1e-14 relative.
    let mut rng = Parrot::new(14);
    let mut mirror = Parrot::new(14);
    for _ in 0..50_000 {
        let z = rng.next_gaussian();
        let expected = loop {
            let u = 2.0 * mirror.next_f64() - 1.0;
            let v = 2.0 * mirror.next_f64() - 1.0;
            let s = u * u + v * v;
            if s > 0.0 && s < 1.0 {
                break u * (-2.0 * s.ln() / s).sqrt();
            }
        };
        let err = (z - expected).abs();
        assert!(
            err <= 1e-14 * expected.abs().max(1e-300) + 1e-300,
            "portable gaussian {z} vs std {expected}"
        );
    }
    assert_eq!(rng, mirror, "the two consumed different numbers of draws");
}
