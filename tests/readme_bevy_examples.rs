//! Compile-checks the Bevy snippets in README.md's "Bevy Integration" section.
//!
//! Each module below is the corresponding README snippet byte-for-byte, `fn main`
//! and `.run()` included. `run()` is the line most likely to break across Bevy
//! releases, so it is the one most worth holding onto. The only additions are the
//! `#[test]` wrappers at the end of each module.
#![cfg(feature = "bevy-support")]
#![allow(dead_code)]

mod resource_example {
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

    #[test]
    fn readme_resource_snippet_runs() {
        main();
    }
}

mod component_example {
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
            if npc.rng.gen_bool(0.25) {
                //25%
                println!("NPC decided to move!");
            }
        }
    }

    #[test]
    fn readme_component_snippet_runs() {
        let mut app = App::new();
        app.add_systems(Startup, spawn_npcs)
            .add_systems(Update, npc_decision);
        app.update();

        assert_eq!(
            app.world_mut().query::<&Npc>().iter(app.world()).count(),
            10
        );
    }
}
