//! The mark that tells the screen-space reflections (`nvforever::ssr`, the `ssr` graphics
//! switch) which surfaces may mirror the screen.
//!
//! The game's own data carries the two numbers that decide it, per material and per texel:
//! the shape's Glossiness, which `nif_spawn::gloss_roughness` reads as the material's
//! perceptual roughness, and its specular strength (`StandardMaterial::reflectance`),
//! which Bevy multiplies by the normal map's alpha where the shape has a specular mask
//! [documented: docs/spec-notes/nif.md §6 "Normal maps"]. A surface that is both smooth
//! and specular mirrors; the game's usual glossiness of 10 (roughness 0.64) does not, a
//! polished floor or a window (roughness below 0.5) does. The values are engineering
//! choices made from those two fields, not the original's rule for what reflects
//! [hypothesis].
//!
//! The mark rides in the frame's alpha: the material shader writes
//! `alpha = 1 - 0.5 * mirror_strength(roughness, reflectance)` when `REFLECT_MASK` is
//! compiled in (`nif_material.wesl`), and `ssr.wesl` reads it back ([`decode`]). 1.0 is
//! "no mark" — what every other shape writes (the sky, the terrain, water, decals, grass)
//! — so an unmarked pixel never reflects. The marked range 0.5..1.0 stays clear of the
//! Pip-Boy screen's 0.25 (`imagespace.wesl` `SCREEN_MARK`) and of the zero a zero-alpha
//! fragment writes. The picture is 8 bits a channel after tonemapping, so the mark has
//! 128 steps; a half-float view (a temporal upscaler) carries it exactly.
//!
//! Off (`set_enabled(false)`, the `ssr` switch off, or vanilla), the shader def is not
//! compiled in: the fragment shader is the one it was before and the picture — alpha
//! included — is byte for byte the same.
//!
//! The CPU functions here are the mirror of the shader's few lines
//! (`nif_material.wesl` `mirror_strength`, `ssr.wesl` `mirror_strength`); the shader
//! itself cannot be unit-tested, so the model is pinned here.

use std::sync::atomic::{AtomicBool, Ordering};

/// Whether the material shader writes the mark (`graphics::Graphics::ssr`), for materials
/// made from now on: an existing material keeps the shader it was made with, as with
/// `parallax` (`nvf_assets::parallax`).
static ENABLED: AtomicBool = AtomicBool::new(false);

/// Set the switch for materials made from now on (the settings page's row and
/// `graphics::apply`).
pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

/// The switch ([`set_enabled`]).
pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// Perceptual roughness at and below which a surface mirrors fully: a Glossiness of about
/// 500 in the game's data (`gloss_roughness`), a polished floor, a window pane, a chrome
/// trim [engineering choice].
pub const SMOOTH: f32 = 0.25;
/// Perceptual roughness at and above which it mirrors nothing: below the game's usual
/// Glossiness of 10 (roughness 0.64) and about a Glossiness of 30 (0.5), so the Mojave's
/// walls, sand, cloth and wood take no mark [engineering choice].
pub const ROUGH: f32 = 0.50;
/// Reflectance at and below which a surface's specular is too weak to mirror: 0 is a shape
/// without the specular flag (`nif_spawn::specular`), and 0.3 is one with the flag but no
/// normal map, whose reflectance Bevy halves to 0.15 through the mask [engineering choice].
pub const SPECULAR_NONE: f32 = 0.10;
/// Reflectance at and above which the specular strength counts as full: the masked
/// specular of a shape whose normal map's alpha is 1, halved by `KHR_materials_specular`
/// to 1.0 [engineering choice].
pub const SPECULAR_FULL: f32 = 0.55;

/// How much of the picture a surface with this roughness and specular strength may mirror
/// (0: none, 1: all of it, less the Fresnel term `ssr.rs` multiplies in). The CPU mirror
/// of `nif_material.wesl`'s `mirror_strength`.
pub fn mirror_strength(roughness: f32, reflectance: f32) -> f32 {
    let gloss = 1.0 - smoothstep(SMOOTH, ROUGH, roughness);
    let spec = smoothstep(SPECULAR_NONE, SPECULAR_FULL, reflectance);
    gloss * spec
}

/// The frame's alpha a surface of `mirror` strength writes: 1.0 for none, 0.5 for a mirror
/// (the CPU mirror of the shader's one line, and of [`decode`]).
pub fn encode(mirror: f32) -> f32 {
    1.0 - 0.5 * mirror.clamp(0.0, 1.0)
}

/// The mirror strength `alpha` holds, 0 for a mark that is none of ours (1.0, the Pip-Boy
/// screen's 0.25, a cut-out's coverage, NaN). The CPU mirror of `ssr.wesl`
/// `mirror_strength`.
pub fn decode(alpha: f32) -> f32 {
    if !(0.5..=1.0).contains(&alpha) {
        return 0.0;
    }
    ((1.0 - alpha) * 2.0).clamp(0.0, 1.0)
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nif_spawn::gloss_roughness;

    /// The specular strength the spawner leaves for the game's two cases
    /// (`nif_spawn::specular`: the flag with a normal map is masked to 2.0, without one 0.3,
    /// and Bevy's `KHR_materials_specular` factor halves the masked value by its texel).
    fn specular_mask(texel: f32) -> f32 {
        2.0 * texel * 0.5
    }

    #[test]
    fn the_switches_mark_only_materials_made_from_now_on() {
        let was = enabled();
        set_enabled(true);
        assert!(enabled());
        set_enabled(false);
        assert!(!enabled());
        set_enabled(was);
    }

    #[test]
    fn a_wall_of_the_games_usual_glossiness_mirrors_nothing() {
        // Glossiness 10 is the default the spawner gives a shape that stores none.
        let roughness = gloss_roughness(10.0);
        assert!(roughness > ROUGH, "{roughness}");
        assert_eq!(mirror_strength(roughness, specular_mask(1.0)), 0.0);
        assert_eq!(mirror_strength(roughness, 0.3), 0.0);
        // A wall seen at any angle keeps its look: its alpha is the unmarked 1.0.
        assert_eq!(encode(0.0), 1.0);
    }

    #[test]
    fn polished_and_metal_surfaces_mirror_by_their_gloss_and_specular() {
        // A polished floor and a window pane: Glossiness 500 and 1000 are smooth.
        let floor = mirror_strength(gloss_roughness(500.0), specular_mask(1.0));
        let pane = mirror_strength(gloss_roughness(1000.0), specular_mask(1.0));
        assert!(floor > 0.99, "{}", gloss_roughness(500.0));
        assert_eq!(pane, 1.0);
        // A scratched one (Glossiness 100) is partly rough, so it mirrors half as much.
        let scratched = mirror_strength(gloss_roughness(100.0), specular_mask(1.0));
        assert!(scratched > 0.2 && scratched < 0.7, "{scratched}");
        // The same surface without the specular flag in its data never mirrors.
        assert_eq!(mirror_strength(gloss_roughness(500.0), 0.0), 0.0);
        // A specular shape with no normal map (reflectance 0.3) mirrors a little.
        let plain = mirror_strength(gloss_roughness(500.0), 0.3);
        assert!(plain > 0.3 && plain < 0.5, "{plain}");
    }

    #[test]
    fn the_mark_is_the_frame_alpha_and_round_trips() {
        for m in [0.0, 0.13, 0.5, 0.87, 1.0] {
            let alpha = encode(m);
            assert!((0.5..=1.0).contains(&alpha));
            assert!((decode(alpha) - m).abs() < 1e-6, "{m} -> {alpha}");
        }
        // What else the alpha holds is no mark of ours: an untouched 1.0, the Pip-Boy
        // screen's 0.25 (imagespace.wesl SCREEN_MARK), a cut-out's partial coverage, a
        // NaN from a broken shader.
        for a in [1.0, 0.25, 0.0, 0.4, f32::NAN] {
            assert_eq!(decode(a), 0.0, "{a}");
        }
        // Eight bits of alpha after tonemapping still tell 128 strengths apart.
        let quantised = |a: f32| (a * 255.0).round() / 255.0;
        for m in [0.0, 0.25, 0.5, 0.75, 1.0] {
            assert!((decode(quantised(encode(m))) - m).abs() < 0.01, "{m}");
        }
    }
}
