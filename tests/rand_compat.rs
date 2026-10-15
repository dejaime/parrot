#[cfg(feature = "rand-support")]
#[test]
fn test_compatibility_with_rand_ecosystem() {
    use parrot::Parrot;
    use rand::SeedableRng;
    use rand::seq::SliceRandom;

    // 1. Create our Parrot RNG
    let mut rng = Parrot::new(42);

    // 2. Define a dataset
    let mut data = vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
    let original = data.clone();

    // 3. Use a standard `rand` method (shuffle)
    // .shuffle() requires &mut impl Rng
    data.shuffle(&mut rng);

    // 4. Verify it actually did something
    println!("Original: {original:?}");
    println!("Shuffled: {data:?}");

    assert_ne!(data, original, "The vector should be shuffled!");

    // 5. Verify Determinism is maintained through the wrapper
    // Create a second RNG with same seed
    let mut rng2 = Parrot::new(42);
    let mut data2 = original.clone();

    // Shuffle the second vector
    data2.shuffle(&mut rng2);

    assert_eq!(
        data, data2,
        "Shuffling should be deterministic given the same seed"
    );

    // 6. Test "Splitting" (SeedableRng::from_rng)
    let mut child_rng = Parrot::from_rng(&mut rng);
    let _val = child_rng.next_u64();
    assert_ne!(rng.next_u64(), child_rng.next_u64());
}
