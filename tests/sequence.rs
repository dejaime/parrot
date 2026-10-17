//! Shuffling and choosing.

use parrot::Parrot;

#[test]
fn test_shuffle_is_a_permutation_and_deterministic() {
    let mut rng = Parrot::new(42);
    let mut deck: Vec<u8> = (0..10).collect();
    rng.shuffle(&mut deck);
    assert_eq!(
        deck,
        [3, 7, 9, 8, 5, 6, 0, 1, 2, 4],
        "0.11.0 golden shuffle"
    );

    let mut sorted = deck.clone();
    sorted.sort_unstable();
    assert_eq!(sorted, (0..10).collect::<Vec<_>>());

    let mut again: Vec<u8> = (0..10).collect();
    Parrot::new(42).shuffle(&mut again);
    assert_eq!(deck, again);
}

#[test]
fn test_shuffle_is_uniform() {
    // Every element must land in every position about equally often.
    let n = 5;
    let trials = 60_000;
    let mut counts = [[0u32; 5]; 5];
    let mut rng = Parrot::new(1);
    for _ in 0..trials {
        let mut v = [0, 1, 2, 3, 4];
        rng.shuffle(&mut v);
        for (pos, &elem) in v.iter().enumerate() {
            counts[elem][pos] += 1;
        }
    }
    let expected = trials / n;
    for row in counts {
        for c in row {
            assert!(
                (c as i64 - expected as i64).abs() < expected as i64 / 20,
                "shuffle bias: {counts:?}"
            );
        }
    }
}

#[test]
fn test_shuffle_trivial_slices_consume_nothing() {
    let mut rng = Parrot::new(2);
    let before = rng.clone();
    rng.shuffle::<u8>(&mut []);
    rng.shuffle(&mut [1]);
    assert_eq!(rng, before);
}

#[test]
fn test_partial_shuffle_draws_without_replacement() {
    let mut rng = Parrot::new(42);
    let mut deck: Vec<u8> = (0..10).collect();
    let (hand, rest) = rng.partial_shuffle(&mut deck, 3);
    assert_eq!(hand, [4, 3, 1], "0.11.0 golden hand");
    assert_eq!(rest.len(), 7);
    let mut all: Vec<u8> = hand.iter().chain(rest.iter()).copied().collect();
    all.sort_unstable();
    assert_eq!(all, (0..10).collect::<Vec<_>>());

    // Over-long requests shuffle everything, and the split is at the length.
    let mut small = [1, 2, 3];
    let (chosen, rest) = rng.partial_shuffle(&mut small, 10);
    assert_eq!(chosen.len(), 3);
    assert!(rest.is_empty());
}

#[test]
fn test_partial_shuffle_is_uniform() {
    // Each element should appear in the hand with probability k/n.
    let (n, k, trials) = (6usize, 2usize, 60_000);
    let mut appearances = [0u32; 6];
    let mut rng = Parrot::new(3);
    for _ in 0..trials {
        let mut v = [0, 1, 2, 3, 4, 5];
        let (hand, _) = rng.partial_shuffle(&mut v, k);
        for &e in hand.iter() {
            appearances[e] += 1;
        }
    }
    let expected = (trials * k / n) as i64;
    for a in appearances {
        assert!(
            (a as i64 - expected).abs() < expected / 20,
            "partial_shuffle bias: {appearances:?}"
        );
    }
}

#[test]
fn test_choose() {
    let mut rng = Parrot::new(4);
    let empty: [u8; 0] = [];
    let before = rng.clone();
    assert!(rng.choose(&empty).is_none());
    assert_eq!(rng, before, "choosing from an empty slice consumed a draw");

    let items = ["a", "b", "c"];
    let mut seen = [false; 3];
    for _ in 0..200 {
        let picked = rng.choose(&items).unwrap();
        seen[items.iter().position(|i| i == picked).unwrap()] = true;
    }
    assert!(seen.iter().all(|&s| s));

    let mut counters = [0u32; 4];
    for _ in 0..100 {
        *rng.choose_mut(&mut counters).unwrap() += 1;
    }
    assert_eq!(counters.iter().sum::<u32>(), 100);
    assert!(counters.iter().all(|&c| c > 0));
}

#[test]
fn test_choose_weighted_integer_proportions() {
    struct Drop(&'static str, u32);
    let table = [
        Drop("gold", 70),
        Drop("potion", 25),
        Drop("sword", 5),
        Drop("never", 0),
    ];
    let mut counts = [0u32; 4];
    let mut rng = Parrot::new(5);
    let trials = 100_000;
    for _ in 0..trials {
        let d = rng.choose_weighted(&table, |d| d.1).unwrap();
        counts[table.iter().position(|t| t.0 == d.0).unwrap()] += 1;
    }
    assert_eq!(counts[3], 0, "zero-weight element was chosen");
    for (i, expected) in [70_000i64, 25_000, 5_000].into_iter().enumerate() {
        assert!(
            (counts[i] as i64 - expected).abs() < expected / 10 + 200,
            "weighted bias: {counts:?}"
        );
    }
}

#[test]
fn test_choose_weighted_float_and_edge_cases() {
    let mut rng = Parrot::new(6);
    let weights = [0.1f64, 0.0, 0.9];
    let mut counts = [0u32; 3];
    for _ in 0..20_000 {
        let w = rng.choose_weighted(&weights, |&w| w).unwrap();
        counts[weights.iter().position(|x| x == w).unwrap()] += 1;
    }
    assert_eq!(counts[1], 0);
    assert!((counts[0] as i64 - 2_000).abs() < 300, "{counts:?}");

    // f32 weights work too.
    let w32 = [1.0f32, 3.0];
    assert!(rng.choose_weighted(&w32, |&w| w).is_some());

    // usize and u64 weights.
    assert!(rng.choose_weighted(&[1usize, 2], |&w| w).is_some());
    assert!(rng.choose_weighted(&[7u64], |&w| w).is_some());

    // All-zero or empty gives None.
    assert!(rng.choose_weighted(&[0u32, 0, 0], |&w| w).is_none());
    assert!(rng.choose_weighted(&[] as &[u32], |&w| w).is_none());
    assert!(rng.choose_weighted(&[0.0f64], |&w| w).is_none());
}

#[test]
#[should_panic(expected = "finite, non-negative")]
fn test_choose_weighted_rejects_negative_float() {
    Parrot::new(1).choose_weighted(&[1.0f64, -1.0], |&w| w);
}

#[test]
#[should_panic(expected = "finite, non-negative")]
fn test_choose_weighted_rejects_nan() {
    Parrot::new(1).choose_weighted(&[f32::NAN], |&w| w);
}

#[test]
#[should_panic(expected = "overflow")]
fn test_choose_weighted_rejects_overflow() {
    Parrot::new(1).choose_weighted(&[u32::MAX, 1], |&w| w);
}
