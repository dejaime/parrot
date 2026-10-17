//! Bevy integration: `Resource` derives and the [`ParrotBevyExt`] helpers.

use crate::Parrot;
use crate::RandomRange;
use bevy::prelude::*;

/// Extension methods for generating Bevy types; thin wrappers over the
/// portable samplers in [`Parrot`], so equally deterministic.
pub trait ParrotBevyExt {
    /// Generates a random standard Color (sRGB) with components in `[0.0, 1.0)`.
    fn gen_color_srgb(&mut self) -> Color;

    /// Generates a random HSLA color.
    ///
    /// Each `Vec2` is a `(min, max)` pair; `min == max` fixes that channel.
    fn gen_color_hsla(
        &mut self,
        hue_range: Vec2,
        saturation_range: Vec2,
        lightness_range: Vec2,
        alpha: f32,
    ) -> Color;

    /// Generates a random Oklcha color.
    ///
    /// Each `Vec2` is a `(min, max)` pair; `min == max` fixes that channel.
    fn gen_color_oklcha(
        &mut self,
        l_range: Vec2,
        c_range: Vec2,
        h_range: Vec2,
        alpha: f32,
    ) -> Color;

    /// Generates a uniformly random rotation.
    fn gen_quat(&mut self) -> Quat;

    /// Generates a uniformly random 2D direction.
    fn gen_dir2(&mut self) -> Dir2;

    /// Generates a uniformly random 3D direction.
    fn gen_dir3(&mut self) -> Dir3;

    /// Generates a uniformly random point in the disc of the given `radius`.
    fn gen_point_in_circle(&mut self, radius: f32) -> Vec2;

    /// Generates a uniformly random point in the ball of the given `radius`.
    fn gen_point_in_sphere(&mut self, radius: f32) -> Vec3;
}

impl ParrotBevyExt for Parrot {
    fn gen_color_srgb(&mut self) -> Color {
        Color::srgb(self.next_f32(), self.next_f32(), self.next_f32())
    }

    fn gen_color_hsla(
        &mut self,
        hue_range: Vec2,
        saturation_range: Vec2,
        lightness_range: Vec2,
        alpha: f32,
    ) -> Color {
        Color::hsla(
            self.gen_range(hue_range.x, hue_range.y),
            self.gen_range(saturation_range.x, saturation_range.y),
            self.gen_range(lightness_range.x, lightness_range.y),
            alpha,
        )
    }

    fn gen_color_oklcha(&mut self, l: Vec2, c: Vec2, h: Vec2, a: f32) -> Color {
        Color::oklcha(
            self.gen_range(l.x, l.y),
            self.gen_range(c.x, c.y),
            self.gen_range(h.x, h.y),
            a,
        )
    }

    fn gen_quat(&mut self) -> Quat {
        let [x, y, z, w] = self.gen_unit_quat();
        Quat::from_xyzw(x, y, z, w)
    }

    fn gen_dir2(&mut self) -> Dir2 {
        // Already unit length; a second normalisation could perturb the last bit.
        let [x, y] = self.gen_unit_vec2();
        Dir2::new_unchecked(Vec2::new(x, y))
    }

    fn gen_dir3(&mut self) -> Dir3 {
        let [x, y, z] = self.gen_unit_vec3();
        Dir3::new_unchecked(Vec3::new(x, y, z))
    }

    fn gen_point_in_circle(&mut self, radius: f32) -> Vec2 {
        let [x, y] = self.gen_in_unit_circle();
        Vec2::new(x * radius, y * radius)
    }

    fn gen_point_in_sphere(&mut self, radius: f32) -> Vec3 {
        let [x, y, z] = self.gen_in_unit_sphere();
        Vec3::new(x * radius, y * radius, z * radius)
    }
}

macro_rules! impl_random_range_vec {
    ($($t:ty { $($field:ident),+ }),* $(,)?) => {$(
        impl RandomRange for $t {
            fn generate_range(rng: &mut Parrot, min: Self, max: Self) -> Self {
                <$t>::new($(rng.gen_range(min.$field, max.$field)),+)
            }

            fn generate_range_inclusive(rng: &mut Parrot, min: Self, max: Self) -> Self {
                <$t>::new($(rng.gen_range_inclusive(min.$field, max.$field)),+)
            }
        }
    )*};
}

impl_random_range_vec! {
    Vec2 { x, y },
    Vec3 { x, y, z },
    IVec2 { x, y },
    IVec3 { x, y, z },
    UVec2 { x, y },
    UVec3 { x, y, z },
}
