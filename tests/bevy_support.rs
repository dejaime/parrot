#![cfg(feature = "bevy-support")]

use bevy::prelude::*;
use parrot::{Parrot, ParrotBevyExt};

#[test]
fn test_bevy_determinism() {
    // Two parrots with the same seed must generate the same Bevy types
    let mut rng1 = Parrot::new(999);
    let mut rng2 = Parrot::new(999);

    let v1: Vec3 = rng1.gen_range(Vec3::ZERO, Vec3::ONE);
    let v2: Vec3 = rng2.gen_range(Vec3::ZERO, Vec3::ONE);
    assert_eq!(v1, v2);

    let v3: Vec3 = rng1.gen_range(Vec3::ZERO, Vec3::ONE);
    let v4: Vec3 = rng2.gen_range(Vec3::ZERO, Vec3::ONE);
    assert_eq!(v3, v4);
}

#[test]
fn test_geometric_bounds() {
    let mut rng = Parrot::new(123);

    // Test Vec2 range
    let min = Vec2::new(10.0, 10.0);
    let max = Vec2::new(20.0, 20.0);
    for _ in 0..10 {
        let v: Vec2 = rng.gen_range(min, max);
        assert!(v.x >= 10.0 && v.x < 20.0);
        assert!(v.y >= 10.0 && v.y < 20.0);
    }

    // Test Point in Circle (Radius check)
    for _ in 0..10 {
        let p = rng.gen_point_in_circle(5.0);
        assert!(p.length() <= 5.0001); // Float tolerance
    }

    // Test Point in Sphere (Radius check)
    for _ in 0..10 {
        let p = rng.gen_point_in_sphere(3.0);
        assert!(p.length() <= 3.0001);
    }
}

#[test]
fn test_directions_are_normalized() {
    let mut rng = Parrot::new(555);

    // Dir2 and Dir3 should always be length 1.0
    for _ in 0..10 {
        let d2 = rng.gen_dir2();
        // Dir2 usually implements Deref<Target=Vec2>
        assert!((d2.length() - 1.0).abs() < 1e-5);

        let d3 = rng.gen_dir3();
        assert!((d3.length() - 1.0).abs() < 1e-5);
    }
}

#[test]
fn test_rotations() {
    let mut rng = Parrot::new(777);

    // Just verify quats are normalized (valid rotations)
    for _ in 0..10 {
        let q = rng.gen_quat();
        assert!((q.length() - 1.0).abs() < 1e-5);
    }
}

// Mirrors the Resource example in the README
#[test]
fn test_parrot_as_resource() {
    #[derive(Resource, Default)]
    struct Rolls(Vec<i32>);

    fn roll_d20(mut rng: ResMut<Parrot>, mut rolls: ResMut<Rolls>) {
        rolls.0.push(rng.gen_range(1, 21));
    }

    let mut app = App::new();
    app.insert_resource(Parrot::new_from_str("player-defined-seed"))
        .init_resource::<Rolls>()
        .add_systems(Update, roll_d20);

    for _ in 0..5 {
        app.update();
    }

    let rolls = &app.world().resource::<Rolls>().0;
    assert_eq!(rolls.len(), 5);
    assert!(rolls.iter().all(|r| (1..21).contains(r)));

    // The resource keeps advancing across frames
    let mut expected = Parrot::new_from_str("player-defined-seed");
    let expected: Vec<i32> = (0..5).map(|_| expected.gen_range(1, 21)).collect();
    assert_eq!(rolls, &expected);
}

// Mirrors the Component example in the README.
// Parrot is wrapped: since Bevy 0.20 a Resource is a unique component, so one
// type cannot also be a per-entity component.
#[test]
fn test_parrot_as_component() {
    #[derive(Component)]
    struct Npc {
        rng: Parrot,
        moves: u32,
    }

    fn npc_decision(mut query: Query<&mut Npc>) {
        for mut npc in &mut query {
            if npc.rng.gen_bool(0.25) {
                npc.moves += 1;
            }
        }
    }

    let mut app = App::new();
    app.add_systems(Update, npc_decision);

    let a = app
        .world_mut()
        .spawn(Npc {
            rng: Parrot::new(1000),
            moves: 0,
        })
        .id();
    let b = app
        .world_mut()
        .spawn(Npc {
            rng: Parrot::new(1001),
            moves: 0,
        })
        .id();

    for _ in 0..100 {
        app.update();
    }

    // Each entity owns its stream, so query order cannot affect the result
    let mut solo_a = Parrot::new(1000);
    let expected_a = (0..100).filter(|_| solo_a.gen_bool(0.25)).count() as u32;
    let mut solo_b = Parrot::new(1001);
    let expected_b = (0..100).filter(|_| solo_b.gen_bool(0.25)).count() as u32;

    assert_ne!(
        expected_a, expected_b,
        "seeds should yield distinct streams"
    );
    assert_eq!(app.world().get::<Npc>(a).unwrap().moves, expected_a);
    assert_eq!(app.world().get::<Npc>(b).unwrap().moves, expected_b);
}

// The Bevy helpers must be thin wrappers over the portable core samplers, so
// their determinism guarantee is exactly the core one.
#[test]
fn test_bevy_helpers_wrap_core_samplers() {
    let mut bevy = Parrot::new(2024);
    let mut core = Parrot::new(2024);
    for _ in 0..200 {
        let [x, y, z, w] = core.gen_unit_quat();
        assert_eq!(bevy.gen_quat(), Quat::from_xyzw(x, y, z, w));
        let [x, y] = core.gen_unit_vec2();
        assert_eq!(*bevy.gen_dir2(), Vec2::new(x, y));
        let [x, y, z] = core.gen_unit_vec3();
        assert_eq!(*bevy.gen_dir3(), Vec3::new(x, y, z));
        let [x, y] = core.gen_in_unit_circle();
        assert_eq!(bevy.gen_point_in_circle(2.5), Vec2::new(x * 2.5, y * 2.5));
        let [x, y, z] = core.gen_in_unit_sphere();
        assert_eq!(
            bevy.gen_point_in_sphere(4.0),
            Vec3::new(x * 4.0, y * 4.0, z * 4.0)
        );
    }
    assert_eq!(bevy, core);
}

#[test]
fn test_bevy_color_ranges_accept_fixed_channels() {
    let mut rng = Parrot::new(3);
    let c = rng.gen_color_hsla(
        Vec2::new(200.0, 200.0),
        Vec2::new(0.5, 0.5),
        Vec2::new(0.0, 1.0),
        1.0,
    );
    let Color::Hsla(h) = c else {
        panic!("expected Hsla")
    };
    assert_eq!(h.hue, 200.0);
    assert_eq!(h.saturation, 0.5);
    let _ = rng.gen_color_oklcha(
        Vec2::new(0.5, 0.5),
        Vec2::new(0.1, 0.1),
        Vec2::new(0.0, 360.0),
        1.0,
    );
    let _ = rng.gen_color_srgb();
}

#[test]
fn test_bevy_inclusive_vector_ranges() {
    let mut rng = Parrot::new(4);
    for _ in 0..100 {
        let v: IVec2 = rng.gen_range_inclusive(IVec2::new(-1, -1), IVec2::new(1, 1));
        assert!((-1..=1).contains(&v.x) && (-1..=1).contains(&v.y));
        let v: UVec3 = rng.gen_in_range(UVec3::ZERO..=UVec3::ONE);
        assert!(v.max_element() <= 1);
        let v: Vec2 = rng.gen_in_range(Vec2::ZERO..Vec2::ONE);
        assert!(v.x < 1.0 && v.y < 1.0);
    }
}
