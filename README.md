# Parrot 🦜

[![CI](https://github.com/dejaime/parrot/actions/workflows/ci.yml/badge.svg)](https://github.com/dejaime/parrot/actions/workflows/ci.yml)
[![Crates.io](https://img.shields.io/crates/v/parrot-rng.svg)](https://crates.io/crates/parrot-rng)

Parrot is a no dependency, lightweight, strictly deterministic procedural generation library for Rust. It is designed to produce identical results across all platforms (`x86`, `ARM`, `WASM`) and is fully compatible with embedded (`no_std`) environments.

[![Documentation](https://docs.rs/parrot-rng/badge.svg)](https://docs.rs/parrot-rng)

## Features

- **Lightweight**: Implements Xoroshiro128** for high-performance random number generation, with SplitMix64 seeding and Lemire's nearly-divisionless bounded draws.

- **Embedded Ready**: `no_std` by default, supports anything from ARM to WASM to embedded use cases.

- **Deterministic all the way down**: every draw, including floats, Gaussian samples, unit vectors and quaternions, uses only IEEE-exact arithmetic, a correctly rounded `sqrt` (hardware where the target has one, a bit-identical integer fallback where it doesn't) and the crate's own `ln`. Nothing goes through the platform `libm`, so a desktop, a phone and a browser agree to the last bit.

- **Convenient Seeding**: Use `u64` or `str` seeds for creative products and games, hash several parts together for per-chunk streams (`new_from_parts`), or carve provably independent streams with `fork`, `jump` and `long_jump`.

- **Slices and Tables**: `shuffle`, `partial_shuffle` ("deal five cards"), `choose`, `choose_mut` and weighted `choose_weighted` for loot tables.

- **Save and Restore**: `state()` / `from_state()` and `to_le_bytes()` / `from_le_bytes()` snapshot a generator with no `serde` needed.

- **Deterministic and Thread Safe Perlin Noise**: Spatially coherent 1D, 2D and 3D noise that uses a static permutation table (no "TV static" artifacts or mutable state). The noise generator is immutable (&self) and can be shared across threads without locking. `noise2d_wrapped` and `noise3d_wrapped` tile seamlessly at a chosen period, `noise2d_octaves` / `noise3d_octaves` layer fBm octaves for terrain, and `noise3d` is what you want for anything that isn't a plane. Sampling a sphere through a longitude/latitude parameterisation stretches at the equator, pinches at the poles and needs a seam; sampling a 3D field at a point on the sphere has none of those.

- **Serde Support**: need to save and load the current generator state? Easy done with serde support.

- **Bevy Support**: first class implementations for the basic Bevy Engine types, including spatial vectors (e.g. Vec3), Colors and more.

## Installation

Add this to your Cargo.toml:

```toml
[dependencies]
parrot-rng = "0.11.0"
```

Or alternatively, if don't need `no_std` and want more features, pick and choose:

```toml
[dependencies]
parrot-rng = { version = "0.11.0", features = ["rand-support", "serde-support", "bevy-support"] }
```

## Usage
1. Repeatable Random Numbers

Generate numbers that are guaranteed to be the same on every machine for a given seed.

```rust
use parrot::prelude::*;

fn main() {
    // Use a string or a u64 seed
    let mut rng = Parrot::new_from_str("parrot");

    // Generate values
    let val = rng.gen_range(0, 100);        // [0, 100)
    let d20 = rng.gen_in_range(1..=20);     // 1..=20, same as gen_range_inclusive(1, 20)
    let u64_val = rng.next_u64();           // [0, u64::MAX]
    let f64_val = rng.next_f64();           // [0.0, 1.0)
    let crit = rng.gen_ratio(1, 20);        // exactly 1 in 20
    let index = rng.gen_range(0, 5usize);   // usize works, for indexing

    println!("Deterministic value: {val}, {d20}, {u64_val}, {f64_val}, {crit}, {index}");
}
```

Slices, loot tables and distributions:

```rust
use parrot::prelude::*;

struct Drop { name: &'static str, weight: u32 }

fn main() {
    let mut rng = Parrot::new(7);

    let mut deck: Vec<u32> = (1..=52).collect();
    rng.shuffle(&mut deck);
    let (hand, _rest) = rng.partial_shuffle(&mut deck, 5); // deal five, without replacement
    let spawn = rng.choose(&[(0, 0), (10, 5), (3, 8)]).unwrap();

    let table = [
        Drop { name: "gold", weight: 70 },
        Drop { name: "potion", weight: 25 },
        Drop { name: "sword", weight: 5 },
    ];
    let loot = rng.choose_weighted(&table, |d| d.weight).unwrap();

    let damage = rng.gen_normal(10.0, 2.0);  // Gaussian, bit-identical on every platform
    let dir = rng.gen_unit_vec3();           // uniformly random direction
    let q = rng.gen_unit_quat();             // uniformly random rotation [x, y, z, w]

    println!("{hand:?} {spawn:?} {} {damage} {dir:?} {q:?}", loot.name);
}
```

Sub-streams and save/restore:

```rust
use parrot::prelude::*;

fn main() {
    let world_seed = 1234;

    // One stream per chunk, independent of visit order
    let mut chunk = Parrot::new_from_parts(&[world_seed, 17, 3]);

    // Or a stateless value for a tile, with no generator at all
    let is_tree = Parrot::hash_at(world_seed, &[12, -4]) % 10 == 0;

    // Fork a child stream for a sub-system; the parent advances by one draw
    let mut weather = chunk.fork();

    // Non-overlapping streams for parallel workers: each jump is 2^64 steps
    let mut worker = Parrot::new(world_seed);
    worker.jump();

    // Snapshot and resume without serde
    let saved = chunk.state();
    let mut resumed = Parrot::from_state(saved).unwrap();
    assert_eq!(chunk.next_u64(), resumed.next_u64());

    println!("{is_tree} {} {}", weather.next_f32(), worker.next_u32());
}
```

2. Terrain Generation (Perlin Noise)

Generate smooth, continuous noise for terrain, clouds, or textures.
```rust
use parrot::prelude::*;

fn main() {
    // The seed determines the "shape" of the terrain
    let noise = Perlin::new(98765);

    // Get the height at coordinate (10.5, 20.0)
    // This is immutable and thread-safe!
    let height = noise.noise2d(10.5, 20.0);

    // Four octaves of detail (lacunarity 2.0, persistence 0.5), still in [-1, 1]
    let terrain = noise.noise2d_octaves(10.5, 20.0, 4, 2.0, 0.5);

    // Tiles seamlessly every 64 units, for texture atlases
    let tile = noise.noise2d_wrapped(10.5, 20.0, 64, 64);

    // 1D for camera shake, 3D for anything that isn't a plane
    let shake = noise.noise1d(12.75);
    let planet = noise.noise3d(0.3, -0.5, 0.8);

    println!("Height: {height} {terrain} {tile} {shake} {planet}");
}
```

3. Ecosystem Compatibility (rand-support)

Requires `features = ["rand-support"]`

Parrot implements `rand_core`'s `Rng` and `SeedableRng`, allowing you to use it with the rest of the Rust ecosystem.
```rust
use parrot::prelude::*;
use rand::seq::SliceRandom; // From the 'rand' crate

fn main() {
    let mut rng = Parrot::new(42);
    let mut deck = vec!["Ace", "King", "Queen", "Jack"];

    // Use standard rand methods!
    deck.shuffle(&mut rng);
    
    println!("Shuffled: {:?}", deck);
}
```

Parrot comes with several examples to demonstrate its features, from visual terrain generation to statistical verification.
1. Procedural Terrain (Perlin Noise)

Generate an ASCII terrain map using 2D Perlin noise. You can pass any string (like your name or a location) as a seed.
You should see the exact same pattern if running on your local system with `"archipelago" 60 20`

`# Usage: cargo run --example perlin <SEED_STRING> <WIDTH> <HEIGHT>`

```text
$ cargo run --example perlin "archipelago" 60 20
Parrot Perlin Noise Demo
Input: "archipelago" (Seed: 14687753634797702582)
Size: 60x20
------------------------------------------------------------
~~~....~~~~...~~~~..~~~~...~~~~...~~~...~~    ~.......~~~~~~
.......~~~....~~~~~.~~~~~.~~~~~~~~~~~....~~   ~~............
∩...∩∩..~~.....~~~..~~~~~~~     ~    ~...~~    ~~.∩∩∩∩∩∩∩∩∩∩
∩∩∩∩∩∩∩..............~~..~~          ~~.~~~  ~~~~..∩▲▲∩∩∩∩∩∩
∩∩..∩∩∩∩.......∩∩∩∩.......~~          ~~~~~~~~~~~~.∩∩∩∩∩∩∩∩∩
∩.....∩∩.......∩∩∩∩...∩∩∩..~         ~~~~~~....~~~..∩∩...∩∩.
.~~~~....~~~~..∩∩∩.....∩∩∩.~~   ~~~~~~~~~~..∩..~~~~....~....
~~  ~~~~~~  ~~.....~~~..∩∩.~~  ~~..........∩∩∩.~~~~..~~~~...
~~    ~~~    ~~...~~~~~....~~~~~..........∩∩∩..~~~~~~~~~~...
~~         ~~~....~~~~~....~~~~............∩..~~  ~~.~~~~...
~~      ~~~~........~~~~~~~~~~~~~~............~   ~...~~~~..
.~     ~...............~~~~....~~~~~....~~~~~~~   ~....~~~..
.~~   ~..∩∩∩...........~~~~.....~~~~....~~~~~~~~ ~~....~~~~.
.~    ~..∩∩...........~~  ~..∩∩..~~.....~~~~...~~~~...~~   ~
~~    ~..∩..~~~~~~~~~~~   ~..∩∩∩....∩∩∩..~~.....~~~..~~    ~
~~    ~~...~       ~~~    ~~.∩∩∩....∩∩∩∩∩...∩∩..~~~~~~      
~~~   ~~~~~        ~~~~    ~~..∩.....∩∩∩∩∩∩∩∩∩..~~          
...~~~~~~~~        ~~.~~    ~~....~~~.∩∩∩∩∩∩∩..~~           
..∩..~~~  ~~~     ~~....~~  ~~...~~~ ~..∩∩∩∩∩.~~       ~    
..∩∩∩.~~~~~~~~~   ~~..∩..~~~~~...~~   ~..∩∩∩∩.~~     ~~~~~~~
[Run the example to see the new terrain generation]
```

2. Reverse-Engineering Seeds ("Hello World")

Parrot is strictly deterministic. This means we can "brute force" a seed that forces the RNG to generate a specific sequence of numbers.

We included a tool that finds a seed which generates your specific word when mapped to ASCII characters.
Bash

### Find a seed that generates "parrot"

```shell
$ cargo run --release --example brute_force_finder "parrot" 400M
Searching for seed to generate: "parrot"
Search Range: 0..400000000 seeds
--------------------------------------------------
Found 9 matching seeds in range 0-400000000
Seeds for "parrot": [128902492, 230495915, 244608225, 269130436, 297337196, 297688915, 326162939, 338227819, 351493593]
```

You can then verify this behavior using the demo example, which hardcodes these discovered seeds to print "Hello World".

3. Statistical Distribution Check

Verify the uniformity of the RNG by simulating a large number of die rolls.
Bash

### Roll a 10-sided die (0-9) 500,000 times

Output:
```shell
$ cargo run --release --example run_rng_range -- "test_seed" 0 10 500000

🦜 Rolling 500000 times (Range: [0, 10), Seed: "test_seed")...

Value      | Count      | Percent   
-----------+------------+-----------
0          | 50123      | 10.02 %
1          | 49890      | 9.98  %
2          | 50005      | 10.00 %
...
```
All values should hover close to 10.00%

## Benchmarks 🚀

Parrot is tuned for performance. On a modern desktop CPU it generates a `u64` in
under a nanosecond, in the same bracket as `rand`'s `SmallRng` (which is the
closely related Xoshiro256++).

| Generator | Time per u64 | Ops / Sec | Notes |
|-----------|--------------|-----------|-------|
| StdRng | 2.41 ns | ~415 Million | `rand::rngs::StdRng` (ChaCha12) |
| SmallRng | 0.83 ns | ~1.21 Billion | `rand::rngs::SmallRng` |
| **Parrot** | **1.09 ns** | **~920 Million** | `Xoroshiro128**` |

Bounded and derived draws, same machine:

| Operation | Time | Notes |
|-----------|------|-------|
| `gen_range` (u32 / u64) | 1.37 ns / 1.28 ns | Lemire's method: no division on the common path |
| `gen_range` (f32) | 1.66 ns | |
| `Parrot::new` | 2.49 ns | SplitMix64, no warm-up |
| `next_gaussian` | 23.3 ns | Marsaglia polar; software `ln`, hardware `sqrt` |
| `gen_unit_vec3` / `gen_unit_quat` | 19.9 ns / 32.8 ns | Rejection-sampled |
| `shuffle` of 52 elements | 75.5 ns | |
| Perlin 1D / 2D / 3D | 4.4 ns / 12.0 ns / 26.1 ns | Per sample over a batch of varying coordinates |
| Perlin 2D wrapped, period 32 / 30 | 12.0 ns / 15.0 ns | Power-of-two periods avoid the division |
| Perlin 2D, 4 octaves | 43.3 ns | |

*Benchmarks run on Linux x86_64, single-threaded on a Ryzen 7, `opt-level = 3`
with LTO. Earlier READMEs quoted the noise samplers with literal coordinates,
which let the compiler precompute most of the work (3.28 ns for 2D); the
numbers above feed each call varying inputs. Measured the same way, 0.10 and
0.11 noise are within a few percent of each other.*

To run these benchmarks yourself:
```bash
cargo bench --features rand-support
```

### Multithreaded Performance ⚡

Parrot scales linearly across cores. Because the noise generator is immutable and lock-free, adding more threads yields a near-perfect speedup.

| Threads | RNG Throughput | Perlin Throughput | Speedup |
|---------|----------------|-------------------|---------|
| 1       | 0.95 Billion/s | 116 Million/s     | 1.0x    |
| 2       | 1.89 Billion/s | 228 Million/s     | 1.98x   |
| 4       | 3.71 Billion/s | 448 Million/s     | 3.89x   |
| 8       | 6.92 Billion/s | 793 Million/s     | 7.25x   |

*Benchmarks run on Linux x86_64, on a Ryzen 7 modern CPU.*
*Up to 8 threads run on a 16-core CPU. Scaling is effectively linear until hardware saturation.*

To run these benchmarks yourself:
```bash
cargo bench --bench multithreaded --features rand-support
```

### Why is it fast?

Parrot does not need to be cryptographically secure!

The security requirements are different for a deterministic random number generator. We do not have to be cryptographically secure as `StdRng` does.

Parrot is not supposed to be used in high security sensitive contexts, and can optimise for speed.

## Bevy Integration

Enable Bevy Engine integration with the `"bevy-support"` feature.

```toml
[dependencies]
parrot-rng = { version = "0.11.0", features = ["rand-support", "bevy-support"] }
```

### 1. Global Deterministic RNG (Resource)

`Parrot` implements Bevy's `Resource`, so it can be inserted directly to share a
single random number generator across systems.

```rust
use bevy::prelude::*;
use parrot::prelude::*;

fn main() {
    let player_defined_seed = "dungeon-level-1";

    App::new()
        .insert_resource(Parrot::new_from_str(player_defined_seed))
        .add_systems(Update, print_d20_roll)
        .run();
}

fn print_d20_roll(mut rng: ResMut<Parrot>) {
    // Generate a number from 1 to 20
    println!("Player rolled a: {}", rng.gen_range(1, 21)); //[1, 21)
}
```

A single shared resource means the sequence depends on the order systems happen
to run in. Use the component pattern below when you need per-entity determinism.

`Perlin` is a `Resource` too, and is a natural fit for one since it is immutable
and thread-safe, so a whole world can share one noise field:

```rust
app.insert_resource(Perlin::new_from_str("overworld"));

fn sample_height(noise: Res<Perlin>) {
    let h = noise.noise2d(12.5, 40.25);
}
```

### 2. Context-Specific RNG (Component)

Give each entity its own `Parrot` so its behavior stays deterministic regardless
of system execution order. Wrap it in your own component rather than querying for
`Parrot` directly: as of Bevy 0.20 a `Resource` *is* a unique component stored on
one dedicated entity, so the same type cannot also be used as a per-entity
component.

```rust
use bevy::prelude::*;
use parrot::prelude::*;

#[derive(Component)]
struct Npc {
    rng: Parrot,
}

const GLOBAL_SEED: u64 = 1234;

fn spawn_npcs(mut commands: Commands) {
    for npc_id in 0..10 {
        commands.spawn(Npc {
            // Hashing the seed with a stable per-entity id keeps every NPC on
            // its own reproducible stream.
            rng: Parrot::new_from_parts(&[GLOBAL_SEED, npc_id]),
        });
    }
}

fn npc_decision(mut query: Query<&mut Npc>) {
    for mut npc in &mut query {
        if npc.rng.gen_bool(0.25) { //25%
            println!("NPC decided to move!");
        }
    }
}
```

## Determinism Breaks

Parrot's contract is that a seed produces the same values on every platform
*and* every release. A change to the values a seed produces is therefore a
breaking release, and is listed here.

### 0.11.0

Every value a seed produces has changed: seeding is now SplitMix64, bounded
draws use Lemire's method, `next_f32` uses all 24 bits, and the noise samplers
are rescaled to exactly `[-1.0, 1.0]`. The Bevy helpers no longer call the
platform `sin`/`cos`/`cbrt`. API: `Parrot` is no longer `Copy` (use `clone()`
or `fork()`), wrap periods are `u16`, and `Perlin::new_from_string` is now
`new_from_str`. The minimum supported Rust version is 1.86.

### 0.10.0

`gen_range` was biased on wider ranges and `noise2d` had axis-aligned
gradients. Both are fixed in 0.10.0, which means the values a seed produces have
changed.

## License

Licensed under your choice of:

- MIT License
- Apache License, Version 2.0
- GPLv3
- LGPLv3
