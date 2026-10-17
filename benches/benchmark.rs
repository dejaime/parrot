use criterion::{Criterion, black_box, criterion_group, criterion_main};

#[cfg(feature = "rand-support")]
use parrot::Parrot;

#[cfg(feature = "rand-support")]
use rand::prelude::*;

#[cfg(feature = "rand-support")]
use rand::rngs::{SmallRng, StdRng};

#[cfg(feature = "rand-support")]
fn bench_rng_generation(c: &mut Criterion) {
    let mut group = c.benchmark_group("RNG Throughput");

    // 1. Benchmark Parrot (Your Library)
    group.bench_function("Parrot (next_u64)", |b| {
        let mut rng = Parrot::new(42);
        b.iter(|| {
            // black_box prevents the compiler from optimizing the loop away
            black_box(rng.next_u64())
        })
    });

    // 2. Benchmark SmallRng (The competition: fast, non-crypto)
    group.bench_function("SmallRng (next_u64)", |b| {
        let mut rng = SmallRng::seed_from_u64(42);
        b.iter(|| black_box(rng.next_u64()))
    });

    // 3. Benchmark StdRng (The standard: slower, crypto-secure)
    group.bench_function("StdRng (next_u64)", |b| {
        let mut rng = StdRng::seed_from_u64(42);
        b.iter(|| black_box(rng.next_u64()))
    });

    group.finish();
}

// Dummy for when rand-support is not enabled
#[cfg(not(feature = "rand-support"))]
fn bench_rng_generation(_: &mut Criterion) {
    println!("Skipping RNG benchmarks (enable 'rand-support' feature to run)");
}

fn bench_bounded_and_distributions(c: &mut Criterion) {
    let mut group = c.benchmark_group("Bounded & Distributions");
    let mut rng = parrot::Parrot::new(42);

    group.bench_function("gen_range u32", |b| {
        b.iter(|| black_box(rng.gen_range(0u32, black_box(1_000_000))))
    });
    group.bench_function("gen_range u64", |b| {
        b.iter(|| black_box(rng.gen_range(0u64, black_box(1_000_000_000_000))))
    });
    group.bench_function("gen_range f32", |b| {
        b.iter(|| black_box(rng.gen_range(black_box(-1.0f32), 1.0)))
    });
    group.bench_function("next_gaussian", |b| {
        b.iter(|| black_box(rng.next_gaussian()))
    });
    group.bench_function("gen_unit_vec3", |b| {
        b.iter(|| black_box(rng.gen_unit_vec3()))
    });
    group.bench_function("gen_unit_quat", |b| {
        b.iter(|| black_box(rng.gen_unit_quat()))
    });
    group.bench_function("shuffle 52", |b| {
        let mut deck: Vec<u8> = (0..52).collect();
        b.iter(|| {
            rng.shuffle(&mut deck);
            black_box(&deck);
        })
    });
    group.bench_function("Parrot::new", |b| {
        b.iter(|| black_box(parrot::Parrot::new(black_box(42))))
    });

    group.finish();
}

fn bench_perlin_noise(c: &mut Criterion) {
    let mut group = c.benchmark_group("Noise Generation");
    let perlin = parrot::Perlin::new(42);

    // A batch of precomputed coordinates, so the measurement is the sampler
    // alone: no constant folding (literal inputs let LLVM precompute the
    // floor/fade work) and no per-call `black_box` round trip.
    const BATCH: usize = 1024;
    let xs: Vec<f64> = (0..BATCH).map(|i| i as f64 * 0.137).collect();
    let xys: Vec<(f64, f64)> = xs.iter().map(|&t| (t, t * 0.61)).collect();
    let xyzs: Vec<(f64, f64, f64)> = xs.iter().map(|&t| (t, t * 0.61, t * -0.29)).collect();
    group.throughput(criterion::Throughput::Elements(BATCH as u64));

    group.bench_function("Perlin 1D", |b| {
        b.iter(|| xs.iter().map(|&x| perlin.noise1d(x)).sum::<f64>())
    });
    group.bench_function("Perlin 2D", |b| {
        b.iter(|| xys.iter().map(|&(x, y)| perlin.noise2d(x, y)).sum::<f64>())
    });
    group.bench_function("Perlin 2D wrapped (32)", |b| {
        b.iter(|| {
            xys.iter()
                .map(|&(x, y)| perlin.noise2d_wrapped(x, y, 32, 32))
                .sum::<f64>()
        })
    });
    group.bench_function("Perlin 2D wrapped (30)", |b| {
        b.iter(|| {
            xys.iter()
                .map(|&(x, y)| perlin.noise2d_wrapped(x, y, 30, 30))
                .sum::<f64>()
        })
    });
    group.bench_function("Perlin 3D", |b| {
        b.iter(|| {
            xyzs.iter()
                .map(|&(x, y, z)| perlin.noise3d(x, y, z))
                .sum::<f64>()
        })
    });
    group.bench_function("Perlin 2D 4 octaves", |b| {
        b.iter(|| {
            xys.iter()
                .map(|&(x, y)| perlin.noise2d_octaves(x, y, 4, 2.0, 0.5))
                .sum::<f64>()
        })
    });

    group.finish();
}

criterion_group!(
    benches,
    bench_rng_generation,
    bench_bounded_and_distributions,
    bench_perlin_noise
);
criterion_main!(benches);
