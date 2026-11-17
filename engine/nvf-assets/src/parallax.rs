//! Parallax (parallax occlusion mapping) of the game's materials, off unless the
//! `parallax` graphics switch is on (docs/design/graphics-enhanced.md, FRAMEWORKS-PARITY.md
//! "Parallax").
//!
//! The game's height maps are the `_p.dds` files: texture-set slot 3 of a NIF shape
//! [documented: nif.xml BSShaderTextureSet], and a texture set's `TX04` for a decal
//! [documented: xEdit TXST], with shader flags 11 `parallax_shader_index_15` / 28
//! `parallax_occlusion` [documented: nif.xml] and the stored `parallax_scale` and
//! `parallax_max_passes`. They are grayscale (bright = high) and are used only when they
//! look like a height map: nearly gray and the diffuse's size (`nif_spawn::shape_material`,
//! `texture::TextureUsage::Height`).
//!
//! Bevy's parallax samples a *depth* map, white = deepest, so [`TextureUsage::Height`]
//! stores `255 - luma` in one channel. `StandardMaterial::depth_map` then moves the UVs
//! before every texture of the material is sampled; the mesh needs tangents, which
//! `shape_material` generates when the height map is used.
//!
//! The values are engineering choices, not the original's: `parallax_scale` 1.0 in the
//! game's data is mapped to [`DEFAULT_DEPTH_SCALE`], and the stored passes (4 in the
//! game's parallax shapes) to [`layer_count`]. The cost is one height-map fetch per step
//! of Bevy's steep-parallax loop, about `layers + 3` fetches a fragment (see the module's
//! notes in FRAMEWORKS-PARITY.md). Off, a material is made exactly as before; a missing,
//! mismatched or non-gray `_p` file leaves it exactly as before too.

use std::sync::atomic::{AtomicBool, Ordering};

/// Tests that turn the one switch on or off hold this, so a parallel test does not read
/// the other's value.
#[cfg(test)]
pub(crate) static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Whether materials with a height map are made with parallax (`graphics::Graphics::parallax`).
static ENABLED: AtomicBool = AtomicBool::new(false);

/// Set the switch for materials made from now on (the settings page's Parallax row).
pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

/// The switch ([`set_enabled`]).
pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// How deep a height map of scale 1.0 displaces, in texture widths: a conservative
/// fraction of Bevy's 0.1 default (which its own notes call easy to distort). The game's
/// `parallax_scale` of 1.0 is a shader constant whose world meaning is not known
/// [hypothesis]; a shape that stores another value scales it here.
pub const DEFAULT_DEPTH_SCALE: f32 = 0.03;

/// The layer count when the material stores no `parallax_max_passes`: Bevy's 8 is finer
/// than the game's 4 and still about 11 fetches a fragment.
pub const DEFAULT_LAYERS: f32 = 8.0;

/// The fewest and most layers a stored `parallax_max_passes` maps to. Four is what the
/// game's parallax shapes store (`rwstairsstone01_nv.nif`, `rubblepile02.nif`); the cap
/// keeps a broken or aspiring file from asking for a hundred fetches [engineering choice].
pub const MIN_LAYERS: f32 = 4.0;
pub const MAX_LAYERS: f32 = 12.0;

/// The depth scale for a material's stored `parallax_scale` (1.0 when it stored none).
pub fn depth_scale(stored: f32) -> f32 {
    let scale = if stored > 0.0 { stored.clamp(0.25, 4.0) } else { 1.0 };
    DEFAULT_DEPTH_SCALE * scale
}

/// The layer count for a material's stored `parallax_max_passes` (Bevy's default when it
/// stored none).
pub fn layer_count(stored: f32) -> f32 {
    if stored >= 1.0 { stored.clamp(MIN_LAYERS, MAX_LAYERS) } else { DEFAULT_LAYERS }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_is_off_until_set_and_settable_again() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let was = enabled();
        set_enabled(true);
        assert!(enabled());
        set_enabled(false);
        assert!(!enabled());
        set_enabled(was);
    }

    #[test]
    fn stored_values_map_to_conservative_ones() {
        assert!((depth_scale(1.0) - DEFAULT_DEPTH_SCALE).abs() < 1e-6);
        assert!(depth_scale(0.0) == DEFAULT_DEPTH_SCALE, "no stored scale is 1.0");
        assert!(depth_scale(100.0) <= DEFAULT_DEPTH_SCALE * 4.0);
        assert!(depth_scale(0.01) >= DEFAULT_DEPTH_SCALE * 0.25);
        assert_eq!(layer_count(0.0), DEFAULT_LAYERS);
        assert_eq!(layer_count(4.0), 4.0);
        assert_eq!(layer_count(100.0), MAX_LAYERS);
        assert_eq!(layer_count(1.0), MIN_LAYERS);
    }
}
