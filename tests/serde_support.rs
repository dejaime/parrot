#![cfg(feature = "serde-support")]

use parrot::{Parrot, Perlin};

#[test]
fn test_parrot_state_restoration() {
    let mut rng1 = Parrot::new(42);

    // 1. Advance the state slightly
    let _ = rng1.next_u64();
    let _ = rng1.next_u64();

    // 2. Serialize to JSON
    let serialized = serde_json::to_string(&rng1).expect("Failed to serialize Parrot");

    // 3. Deserialize into a new instance
    let mut rng2: Parrot = serde_json::from_str(&serialized).expect("Failed to deserialize Parrot");

    // 4. Verify both continue generating the EXACT same sequence
    assert_eq!(rng1.next_u64(), rng2.next_u64());
    assert_eq!(rng1.next_u64(), rng2.next_u64());
    assert_eq!(rng1.next_f64(), rng2.next_f64());
}

#[test]
fn test_perlin_reconstruction() {
    // 1. Create noise with a specific seed
    let perlin1 = Perlin::new(12345);

    // 2. Serialize
    // This tests the Proxy Pattern: strictly speaking, the output JSON
    // should be very short (just the seed), not a huge array.
    let serialized = serde_json::to_string(&perlin1).expect("Failed to serialize Perlin");
    println!("Perlin Serialized: {}", serialized); // Should look like: {"seed":12345}

    // 3. Deserialize
    // This triggers the From<PerlinSeed> logic which regenerates the 512-byte table.
    let perlin2: Perlin = serde_json::from_str(&serialized).expect("Failed to deserialize Perlin");

    // 4. Verify the table was regenerated correctly by checking noise output
    assert_eq!(
        perlin1.noise2d(10.5, 20.5),
        perlin2.noise2d(10.5, 20.5),
        "Noise values do not match after deserialization!"
    );
}

#[test]
fn test_all_zero_state_is_rejected() {
    // [0, 0] is absorbing: it emits 0 forever.
    let result: Result<Parrot, _> = serde_json::from_str(r#"{"state":[0,0]}"#);
    assert!(
        result.is_err(),
        "all-zero state deserialized into a dead RNG: {:?}",
        result.map(|mut p| (0..4).map(|_| p.next_u64()).collect::<Vec<_>>())
    );

    // A single zero limb is a legal xoroshiro state and must still load.
    for json in [r#"{"state":[0,1]}"#, r#"{"state":[1,0]}"#] {
        let mut rng: Parrot = serde_json::from_str(json).expect("valid state rejected");
        let values: Vec<u64> = (0..4).map(|_| rng.next_u64()).collect();
        assert!(
            values.iter().any(|&v| v != 0),
            "{json} produced only zeros: {values:?}"
        );
    }
}
