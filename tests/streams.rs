//! Seeding, state save/restore, and sub-stream derivation.

use parrot::Parrot;

// --- Seeding -----------------------------------------------------------------

#[test]
fn test_seeding_is_splitmix64() {
    // Reference values from an independent SplitMix64 implementation.
    assert_eq!(
        Parrot::new(42).state(),
        [13_679_457_532_755_275_413, 2_949_826_092_126_892_291]
    );
}

#[test]
fn test_seed_zero_is_a_normal_seed() {
    let mut zero = Parrot::new(0);
    let mut one = Parrot::new(1);
    assert_ne!(zero.state(), [0, 0]);
    assert_ne!(zero.next_u64(), one.next_u64());
}

#[test]
fn test_adjacent_seeds_avalanche() {
    // Mean Hamming distance between first outputs of adjacent seeds must be
    // close to 32 bits; a weak seeder shows up as a low number here.
    let n = 20_000u64;
    let mut adjacent = 0u64;
    let mut top_bit = 0u64;
    for s in 0..n {
        let a = Parrot::new(s).next_u64();
        adjacent += (a ^ Parrot::new(s + 1).next_u64()).count_ones() as u64;
        top_bit += (a ^ Parrot::new(s ^ (1 << 63)).next_u64()).count_ones() as u64;
    }
    let adjacent = adjacent as f64 / n as f64;
    let top_bit = top_bit as f64 / n as f64;
    assert!((adjacent - 32.0).abs() < 0.5, "adjacent seeds: {adjacent}");
    assert!((top_bit - 32.0).abs() < 0.5, "top-bit flip: {top_bit}");
}

// --- State -------------------------------------------------------------------

#[test]
fn test_state_round_trip_resumes_sequence() {
    let mut rng = Parrot::new(7);
    for _ in 0..5 {
        rng.next_u64();
    }
    let snapshot = rng.state();
    let mut restored = Parrot::from_state(snapshot).expect("valid state rejected");
    assert_eq!(rng, restored);
    for _ in 0..100 {
        assert_eq!(rng.next_u64(), restored.next_u64());
    }
}

#[test]
fn test_le_bytes_round_trip() {
    let mut rng = Parrot::new_from_str("save-game");
    rng.next_u64();
    let bytes = rng.to_le_bytes();
    assert_eq!(&bytes[..8], &rng.state()[0].to_le_bytes());
    assert_eq!(&bytes[8..], &rng.state()[1].to_le_bytes());
    let mut restored = Parrot::from_le_bytes(bytes).unwrap();
    assert_eq!(rng.next_f64(), restored.next_f64());
}

#[test]
fn test_all_zero_state_is_rejected() {
    assert!(Parrot::from_state([0, 0]).is_none());
    assert!(Parrot::from_le_bytes([0; 16]).is_none());
    // A single zero limb is a legal xoroshiro state.
    assert!(Parrot::from_state([0, 1]).is_some());
    assert!(Parrot::from_state([1, 0]).is_some());
}

#[test]
fn test_state_does_not_advance() {
    let rng = Parrot::new(3);
    assert_eq!(rng.state(), rng.state());
    let _ = rng.to_le_bytes();
    assert_eq!(rng.clone(), rng);
}

// --- Sub-streams -------------------------------------------------------------

#[test]
fn test_new_from_parts_is_order_and_length_sensitive() {
    let a = Parrot::new_from_parts(&[1, 2, 3]);
    assert_eq!(a, Parrot::new_from_parts(&[1, 2, 3]));
    assert_ne!(a, Parrot::new_from_parts(&[1, 3, 2]));
    assert_ne!(a, Parrot::new_from_parts(&[1, 2, 3, 0]));
    assert_ne!(Parrot::new_from_parts(&[5]), Parrot::new(5));
    assert_ne!(Parrot::new_from_parts(&[]), Parrot::new_from_parts(&[0]));
}

#[test]
fn test_hash_at_is_stateless_and_well_mixed() {
    assert_eq!(Parrot::hash_at(9, &[1, -2]), Parrot::hash_at(9, &[1, -2]));
    assert_ne!(Parrot::hash_at(9, &[1, -2]), Parrot::hash_at(9, &[-2, 1]));
    assert_ne!(Parrot::hash_at(9, &[1, -2]), Parrot::hash_at(10, &[1, -2]));

    // Neighbouring tiles must look unrelated: ~32 of 64 bits differ.
    let mut total = 0u64;
    let samples = 10_000i64;
    for i in 0..samples {
        let (x, y) = (i % 100, i / 100);
        let here = Parrot::hash_at(1, &[x, y]);
        total += (here ^ Parrot::hash_at(1, &[x + 1, y])).count_ones() as u64;
    }
    let mean = total as f64 / samples as f64;
    assert!((mean - 32.0).abs() < 0.5, "neighbour hamming mean {mean}");
}

#[test]
fn test_fork_advances_parent_once_and_is_independent() {
    let mut parent = Parrot::new(11);
    let mut reference = Parrot::new(11);
    let expected_child_seed = reference.next_u64();

    let mut child = parent.fork();
    assert_eq!(parent, reference, "fork must consume exactly one draw");
    assert_eq!(child, Parrot::new(expected_child_seed));

    let a: Vec<u64> = (0..8).map(|_| child.next_u64()).collect();
    let b: Vec<u64> = (0..8).map(|_| parent.next_u64()).collect();
    assert_ne!(a, b);
}

/// Multiplies the 128x128 GF(2) transition matrix of xoroshiro128 to the power
/// 2^k and applies it to `state`: an independent oracle for `jump`.
fn advance_by_pow2(state: [u64; 2], k: u32) -> [u64; 2] {
    fn step(s: [u64; 2]) -> [u64; 2] {
        let s0 = s[0];
        let s1 = s[1] ^ s0;
        [s0.rotate_left(24) ^ s1 ^ (s1 << 16), s1.rotate_left(37)]
    }
    fn mul(a: &[u128; 128], b: &[u128; 128]) -> [u128; 128] {
        let mut r = [0u128; 128];
        for (j, col) in r.iter_mut().enumerate() {
            let mut acc = 0u128;
            for (i, a_col) in a.iter().enumerate() {
                if (b[j] >> i) & 1 == 1 {
                    acc ^= a_col;
                }
            }
            *col = acc;
        }
        r
    }
    let mut m = [0u128; 128];
    for (i, col) in m.iter_mut().enumerate() {
        let basis = if i < 64 {
            [1u64 << i, 0]
        } else {
            [0, 1u64 << (i - 64)]
        };
        let r = step(basis);
        *col = r[0] as u128 | ((r[1] as u128) << 64);
    }
    for _ in 0..k {
        m = mul(&m, &m);
    }
    let v = state[0] as u128 | ((state[1] as u128) << 64);
    let mut out = 0u128;
    for (i, col) in m.iter().enumerate() {
        if (v >> i) & 1 == 1 {
            out ^= col;
        }
    }
    [out as u64, (out >> 64) as u64]
}

#[test]
fn test_jump_is_2_pow_64_steps() {
    let base = Parrot::new(2024);
    let mut jumped = base.clone();
    jumped.jump();
    assert_eq!(jumped.state(), advance_by_pow2(base.state(), 64));
}

#[test]
fn test_long_jump_is_2_pow_96_steps() {
    let base = Parrot::new(2024);
    let mut jumped = base.clone();
    jumped.long_jump();
    assert_eq!(jumped.state(), advance_by_pow2(base.state(), 96));
}

#[test]
fn test_jumped_streams_differ() {
    let mut a = Parrot::new(5);
    let mut b = a.clone();
    b.jump();
    let mut c = b.clone();
    c.jump();
    let va: Vec<u64> = (0..4).map(|_| a.next_u64()).collect();
    let vb: Vec<u64> = (0..4).map(|_| b.next_u64()).collect();
    let vc: Vec<u64> = (0..4).map(|_| c.next_u64()).collect();
    assert_ne!(va, vb);
    assert_ne!(vb, vc);
}
