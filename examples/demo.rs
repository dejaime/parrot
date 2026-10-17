use parrot::Parrot;

const ASCII_MIN: u64 = 100;
const ASCII_MAX: u64 = 120;

fn main() {
    // The seeds below were found by brute force for the 0.11.0 stream: mapping
    // their first five draws in [100, 120) to ASCII spells "hello" and "world".
    // See examples/brute_force_finder.rs for the search.

    // HELLO
    // Matching seeds: [325902, 2434465, 5846390, 6247078, 8175742, 10164249]
    let mut hello_rng = Parrot::new(325902);

    // WORLD
    // Matching seeds: [301803, 4502643, 10816897, 12285105, 13059578, 13384190]
    let mut world_rng = Parrot::new(301803);

    let generated = format!(
        "{}{}{}{}{} {}{}{}{}{}",
        // This `hello_rng` will always generate these values in this order
        hello_rng.gen_range(ASCII_MIN, ASCII_MAX) as u8 as char,
        hello_rng.gen_range(ASCII_MIN, ASCII_MAX) as u8 as char,
        hello_rng.gen_range(ASCII_MIN, ASCII_MAX) as u8 as char,
        hello_rng.gen_range(ASCII_MIN, ASCII_MAX) as u8 as char,
        hello_rng.gen_range(ASCII_MIN, ASCII_MAX) as u8 as char,
        // Same here with `world_rng`
        world_rng.gen_range(ASCII_MIN, ASCII_MAX) as u8 as char,
        world_rng.gen_range(ASCII_MIN, ASCII_MAX) as u8 as char,
        world_rng.gen_range(ASCII_MIN, ASCII_MAX) as u8 as char,
        world_rng.gen_range(ASCII_MIN, ASCII_MAX) as u8 as char,
        world_rng.gen_range(ASCII_MIN, ASCII_MAX) as u8 as char,
    );
    let target = "hello world";

    println!("Generated: {generated}");
    println!("Target: {target}");
    assert_eq!(generated, target);
}
