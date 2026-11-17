//! The mod-facing settings of three framework plugins whose code NVForever builds
//! natively: Better Transitions, LOD Fixes and Improvements, and Climate Control NVSE
//! (with the optional Longer Weather Transitions). None of the three registers a script
//! function in `schemas/script/functions.json` except Climate Control's
//! GetOutgoingWeather; what a mod configures is their INI and the GameSettings the
//! plugins register (`fDoorFadeToBlackFadeSeconds`, `fFastTravelFadeToBlackFadeSeconds`,
//! `uiSpecularShine`). This module reads those files and keeps the values the engine and
//! the scripts share.
//!
//! **What is documented, and what is a hypothesis**
//!
//! - `fDoorFadeToBlackFadeSeconds` and `fFastTravelFadeToBlackFadeSeconds` are the
//!   gamesettings Better Transitions 1.1/1.21 add; the first controls the fade's length
//!   and its default is 0.2 s [documented: the mod page's changelog, 2026-11-17]. The
//!   second's default is not stated; 0.2 s is [hypothesis: the same fade, the page's
//!   "self explanatory"].
//! - `uiSpecularShine` is "specular exponent for Object LOD" and the page's example
//!   value is 65 [documented: LOD Fixes 1.33's changelog and a post quoting its INI,
//!   2026-11-17]. The INI's other keys are not documented anywhere we may read: they are
//!   kept in [`Lod::unknown`] and said in the log, never guessed at.
//! - `fTransitionMultiplier` (20 in the optional file) is [hypothesis: the optional Longer
//!   Weather Transitions is documented as "extends the transition time by a factor of
//!   20"; its own key name is not documented]. `fWeatherTransitionMultiplier` and
//!   `iWeatherTransitionMultiplier` are read as the same value, since a mod may spell it
//!   either way.
//! - The INI's path is [hypothesis]: WallSoGB's plugins ship an INI beside the plugin
//!   (`NVSE\Plugins\<name>.ini`) or under `Config`; both are tried, and the first file
//!   found wins. The values are read once at the game's start, as the plugins read theirs.
//!
//! **Where a value goes**
//!
//! - The two fade gamesettings are registered in the world's settings (so
//!   `GetNumericGameSetting`/`SetNumericGameSetting` see them) and read again every frame
//!   by nvforever, which hands them to `nvf_play::loading::ScreenFade`.
//! - `uiSpecularShine` becomes the roughness of Object LOD materials
//!   (`perceptual_roughness`, [hypothesis: the common Blinn-Phong exponent to GGX
//!   roughness conversion, sqrt(2 / (n + 2))]) and is read by nvforever's LOD spawn.
//!   `[TerrainManager]` distance keys are honoured when a mod's INI carries them; the
//!   engine's own LOD distance lives in `nvforever::lod::LodSettings` (from `--lod-*`,
//!   whose defaults are the owner's `FalloutPrefs.ini` values).
//! - The weather multiplier scales the sky's fade in `nvforever::sky::SkyState`
//!   (`scaled_transition_seconds`). Nothing else in Climate Control NVSE is a script
//!   function: the plugin's other documented work is its interior-weather fix, which
//!   NVForever's sky already does by following the climate wherever the camera is
//!   (`SkyState::follow_climate` is not gated on outdoors).

use crate::game::Game;
use fnv_sim::World;
use std::path::Path;

/// Better Transitions' fade-out length, a GameSetting it registers [documented: the mod
/// page's version 1.1 changelog].
pub const DOOR_FADE_SETTING: &str = "fDoorFadeToBlackFadeSeconds";
/// Better Transitions' fast-travel fade length [documented: the mod page's version 1.21
/// changelog].
pub const FAST_TRAVEL_FADE_SETTING: &str = "fFastTravelFadeToBlackFadeSeconds";
/// LOD Fixes' Object LOD specular exponent [documented: the mod page's version 1.3.0
/// changelog and an INI post].
pub const SPECULAR_SHINE_SETTING: &str = "uiSpecularShine";
/// The multiplier of the optional Longer Weather Transitions [hypothesis: its key name].
pub const WEATHER_MULTIPLIER_SETTING: &str = "fWeatherTransitionMultiplier";

/// Better Transitions' default fade, real seconds [documented: version 1.1's "default
/// value is 0.2s"].
pub const DEFAULT_DOOR_FADE: f32 = 0.2;
/// The fast-travel fade's default [hypothesis: the same as the door's].
pub const DEFAULT_FAST_TRAVEL_FADE: f32 = 0.2;

/// The files tried for Better Transitions' INI, highest precedence first [hypothesis: the
/// plugin's file beside it, or the Config folder WallSoGB's MCM menus write].
const TRANSITION_FILES: [&str; 4] = [
    "NVSE\\Plugins\\BetterTransitions.ini",
    "Config\\BetterTransitions.ini",
    "NVSE\\Plugins\\Better Transitions.ini",
    "Config\\Better Transitions.ini",
];
/// The files tried for LOD Fixes' INI [hypothesis: as above].
const LOD_FILES: [&str; 4] =
    ["NVSE\\Plugins\\LODFixes.ini", "Config\\LODFixes.ini", "NVSE\\Plugins\\LOD Fixes.ini", "Config\\LOD Fixes.ini"];
/// The files tried for Climate Control's and Longer Weather Transitions' INI [hypothesis:
/// as above].
const CLIMATE_FILES: [&str; 6] = [
    "NVSE\\Plugins\\ClimateControl.ini",
    "Config\\ClimateControl.ini",
    "NVSE\\Plugins\\LongerWeatherTransitions.ini",
    "Config\\LongerWeatherTransitions.ini",
    "NVSE\\Plugins\\Longer Weather Transitions.ini",
    "Config\\Longer Weather Transitions.ini",
];

/// Better Transitions' values.
#[derive(Debug, Clone, PartialEq)]
pub struct Transitions {
    /// `fDoorFadeToBlackFadeSeconds`: seconds the picture fades to black before a load
    /// door's screen and back after it.
    pub door_seconds: f32,
    /// `fFastTravelFadeToBlackFadeSeconds`: the same for fast travel.
    pub fast_travel_seconds: f32,
    /// The INI's "disable door animations" switch [hypothesis: its key is
    /// `bDisableDoorAnimations`; the page names the setting but not its spelling]. The
    /// engine's door animation path does not read it yet; it is kept for the log and for
    /// a later wire-up.
    pub door_animations: bool,
    /// Keys this build does not know, as (section, key, value), in file order.
    pub unknown: Vec<(String, String, String)>,
}

impl Default for Transitions {
    fn default() -> Transitions {
        Transitions { door_seconds: DEFAULT_DOOR_FADE, fast_travel_seconds: DEFAULT_FAST_TRAVEL_FADE, door_animations: true, unknown: Vec::new() }
    }
}

/// LOD Fixes' values and the `[TerrainManager]` distances a mod's INI may carry.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lod {
    /// `uiSpecularShine`: the exponent Object LOD materials are given.
    pub specular_shine: Option<f32>,
    /// `[TerrainManager] fBlockLoadDistance`: `LodSettings::far`.
    pub block_load_distance: Option<f32>,
    /// `[TerrainManager] fBlockLoadDistanceLow`: `LodSettings::near`.
    pub block_load_distance_low: Option<f32>,
    /// `[TerrainManager] fSplitDistanceMult`: `LodSettings::split`.
    pub split_distance_mult: Option<f32>,
    /// `[TerrainManager] fTreeLoadDistance`: `LodSettings::trees`.
    pub tree_load_distance: Option<f32>,
    /// Keys this build does not know, as (section, key, value), in file order.
    pub unknown: Vec<(String, String, String)>,
}

/// Climate Control's and Longer Weather Transitions' values.
#[derive(Debug, Clone, PartialEq)]
pub struct Climate {
    /// A weather fade's length is multiplied by this (`1`: as the WTHR's Trans Delta
    /// says). The optional file uses 20 [hypothesis: the optional mod's documented "by a
    /// factor of 20"; the key's spelling is not documented].
    pub transition_multiplier: f32,
    /// Keys this build does not know, as (section, key, value), in file order.
    pub unknown: Vec<(String, String, String)>,
}

impl Default for Climate {
    fn default() -> Climate {
        Climate { transition_multiplier: 1.0, unknown: Vec::new() }
    }
}

/// What the three frameworks' installed INIs say.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FrameworkConfig {
    pub transitions: Transitions,
    pub lod: Lod,
    pub climate: Climate,
    /// The files read, in the order they were read (Data-relative paths).
    pub sources: Vec<String>,
}

impl FrameworkConfig {
    /// The values of the files `read` finds, trying each framework's candidate paths in
    /// their stated order. `read` is a Data-relative path to its text (the mods layer
    /// first, then the game's Data).
    pub fn read_with(mut read: impl FnMut(&str) -> Option<String>) -> FrameworkConfig {
        let mut c = FrameworkConfig::default();
        for (files, kind) in [
            (&TRANSITION_FILES[..], Kind::Transitions),
            (&LOD_FILES[..], Kind::Lod),
            (&CLIMATE_FILES[..], Kind::Climate),
        ] {
            for f in files {
                let Some(text) = read(f) else { continue };
                c.merge(kind, f, &text);
                break;
            }
        }
        c
    }

    /// The values of the mods layer's files (`mods` is [`fnv_install::EngineHome::mods`]).
    /// Without a mods folder the defaults stand.
    pub fn read_installed(mods: Option<&Path>) -> FrameworkConfig {
        let Some(mods) = mods else { return FrameworkConfig::default() };
        FrameworkConfig::read_with(|rel| {
            let path = fnv_install::mods::resolve(mods, rel)?;
            std::fs::read_to_string(path).ok()
        })
    }

    fn merge(&mut self, kind: Kind, file: &str, text: &str) {
        self.sources.push(file.to_string());
        for (section, key, value) in pairs(text) {
            match kind {
                Kind::Transitions => merge_transition(&mut self.transitions, &section, &key, &value),
                Kind::Lod => merge_lod(&mut self.lod, &section, &key, &value),
                Kind::Climate => merge_climate(&mut self.climate, &section, &key, &value),
            }
        }
    }

    /// Put the values into the world's settings, so a script's `GetNumericGameSetting` and
    /// `SetNumericGameSetting` see the same numbers the engine reads. A value the INI does
    /// not carry is left at the plugin's default and is still registered: the plugins
    /// register their GameSettings whether the player has the INI or not.
    pub fn register(&self, world: &mut World) {
        use fnv_sim::settings::Setting;
        world.register_setting(DOOR_FADE_SETTING, Setting::Float(self.transitions.door_seconds));
        world.register_setting(FAST_TRAVEL_FADE_SETTING, Setting::Float(self.transitions.fast_travel_seconds));
        if let Some(s) = self.lod.specular_shine {
            world.register_setting(SPECULAR_SHINE_SETTING, Setting::Float(s));
        }
        world.register_setting(WEATHER_MULTIPLIER_SETTING, Setting::Float(self.climate.transition_multiplier));
    }

    /// The line said once at the start: which files were read and which keys this build
    /// did not know.
    pub fn log_line(&self) -> Option<String> {
        let mut unknown = 0;
        for (what, keys) in [
            ("Better Transitions", &self.transitions.unknown),
            ("LOD Fixes", &self.lod.unknown),
            ("Climate Control", &self.climate.unknown),
        ] {
            for (section, key, _) in keys {
                tracing::warn!("{what}: INI key [{section}] {key} is not one this build knows; kept, not applied");
                unknown += 1;
            }
        }
        if self.sources.is_empty() && unknown == 0 {
            return None;
        }
        Some(format!(
            "framework INIs: {} read ({}), {} key(s) not applied",
            self.sources.len(),
            self.sources.join(", "),
            unknown
        ))
    }
}

#[derive(Clone, Copy)]
enum Kind {
    Transitions,
    Lod,
    Climate,
}

fn merge_transition(t: &mut Transitions, section: &str, key: &str, value: &str) {
    match key.to_ascii_lowercase().as_str() {
        "fdoorfadetoblackfadeseconds" => {
            if let Some(v) = number(value) {
                t.door_seconds = v.clamp(0.0, 60.0);
            }
        }
        "ffasttravelfadetoblackfadeseconds" => {
            if let Some(v) = number(value) {
                t.fast_travel_seconds = v.clamp(0.0, 60.0);
            }
        }
        "bdisabledooranimations" => {
            if let Some(v) = switch(value) {
                t.door_animations = !v;
            }
        }
        _ => t.unknown.push((section.to_string(), key.to_string(), value.to_string())),
    }
}

fn merge_lod(l: &mut Lod, section: &str, key: &str, value: &str) {
    let n = number(value);
    match key.to_ascii_lowercase().as_str() {
        "uispecularshine" => {
            if let Some(v) = n {
                l.specular_shine = Some(v.clamp(0.0, 1000.0));
            }
        }
        "fblockloaddistance" if section.eq_ignore_ascii_case("TerrainManager") => {
            l.block_load_distance = n.map(|v| v.max(0.0));
        }
        "fblockloaddistancelow" if section.eq_ignore_ascii_case("TerrainManager") => {
            l.block_load_distance_low = n.map(|v| v.max(0.0));
        }
        "fsplitdistancemult" if section.eq_ignore_ascii_case("TerrainManager") => {
            l.split_distance_mult = n.map(|v| v.max(0.0));
        }
        "ftreeloaddistance" if section.eq_ignore_ascii_case("TerrainManager") => {
            l.tree_load_distance = n.map(|v| v.max(0.0));
        }
        _ => l.unknown.push((section.to_string(), key.to_string(), value.to_string())),
    }
}

fn merge_climate(c: &mut Climate, section: &str, key: &str, value: &str) {
    match key.to_ascii_lowercase().as_str() {
        "ftransitionmultiplier" | "fweathertransitionmultiplier" | "iweathertransitionmultiplier" => {
            if let Some(v) = number(value) {
                c.transition_multiplier = v.clamp(0.01, 1000.0);
            }
        }
        _ => c.unknown.push((section.to_string(), key.to_string(), value.to_string())),
    }
}

/// The `key=value` lines of an INI text with their section, comments and blanks left out,
/// section names kept as written, keys in file order. A line without `=` and a section
/// line are not pairs. A byte order mark before the first section is passed over.
fn pairs(text: &str) -> Vec<(String, String, String)> {
    let mut section = String::new();
    let mut out = Vec::new();
    for line in text.trim_start_matches('\u{feff}').lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with(';') || t.starts_with('#') {
            continue;
        }
        if let Some(name) = t.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
            section = name.trim().to_string();
            continue;
        }
        if let Some((k, v)) = t.split_once('=') {
            let k = k.trim();
            if !k.is_empty() {
                out.push((section.clone(), k.to_string(), v.trim().to_string()));
            }
        }
    }
    out
}

/// A finite number, `None` for anything else (a comment after the number included).
fn number(v: &str) -> Option<f32> {
    let v = v.split(';').next().unwrap_or(v).trim();
    v.parse::<f32>().ok().filter(|x| x.is_finite())
}

/// A switch's value: 1/0, true/false, yes/no, on/off (case without regard).
fn switch(v: &str) -> Option<bool> {
    match v.split(';').next().unwrap_or(v).trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

/// A weather fade's length with the multiplier applied: `base` seconds × `multiplier`,
/// never less than 1% of the base (a file that says 0 must not make a fade instantaneous)
/// [hypothesis: the optional mod multiplies the transition, so the scale is linear].
pub fn scaled_transition_seconds(base: f32, multiplier: f32) -> f32 {
    let m = if multiplier.is_finite() { multiplier.clamp(0.01, 1000.0) } else { 1.0 };
    base.max(0.0) * m
}

/// A specular exponent as GGX perceptual roughness [hypothesis: sqrt(2 / (n + 2)), the
/// usual conversion from a Blinn-Phong exponent; 65 → about 0.17].
pub fn perceptual_roughness(shine: f32) -> f32 {
    if !shine.is_finite() || shine <= 0.0 {
        return 1.0;
    }
    (2.0 / (shine + 2.0)).sqrt().clamp(0.02, 1.0)
}

/// The black a screen fade draws at `progress` (0..1): 0 clear, 1 black. `out` fades the
/// picture to black, otherwise black to the picture. Clamped, and flat at both ends.
pub fn fade_alpha(progress: f32, out: bool) -> f32 {
    let p = if progress.is_finite() { progress.clamp(0.0, 1.0) } else { 0.0 };
    if out {
        p
    } else {
        1.0 - p
    }
}

impl Game<'_> {
    /// Better Transitions' door fade, as a script may have changed it since the INI.
    pub fn framework_door_fade(&self) -> f32 {
        self.world.setting_f32(DOOR_FADE_SETTING).filter(|v| v.is_finite()).unwrap_or(self.frameworks.transitions.door_seconds)
    }

    /// Better Transitions' fast-travel fade.
    pub fn framework_fast_travel_fade(&self) -> f32 {
        self.world
            .setting_f32(FAST_TRAVEL_FADE_SETTING)
            .filter(|v| v.is_finite())
            .unwrap_or(self.frameworks.transitions.fast_travel_seconds)
    }

    /// LOD Fixes' specular exponent, as a script may have changed it.
    pub fn framework_lod_shine(&self) -> Option<f32> {
        self.world.setting_f32(SPECULAR_SHINE_SETTING).or(self.frameworks.lod.specular_shine).filter(|v| v.is_finite())
    }

    /// The weather fade multiplier, as a script may have changed it.
    pub fn framework_weather_multiplier(&self) -> f32 {
        self.world
            .setting_f32(WEATHER_MULTIPLIER_SETTING)
            .filter(|v| v.is_finite())
            .unwrap_or(self.frameworks.climate.transition_multiplier)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(text: &[(&str, &str)]) -> FrameworkConfig {
        FrameworkConfig::read_with(|p| text.iter().find(|(n, _)| *n == p).map(|(_, t)| t.to_string()))
    }

    /// The two gamesettings Better Transitions documents, the switch its changelog names,
    /// `uiSpecularShine`, the weather multiplier and the TerrainManager distances are read;
    /// a key this build does not know is kept, not guessed at.
    #[test]
    fn the_documented_keys_are_read_and_unknown_ones_are_kept() {
        let c = config(&[
            (
                "NVSE\\Plugins\\BetterTransitions.ini",
                "\u{feff}[GameSettings]\nfDoorFadeToBlackFadeSeconds=0.35\nfFastTravelFadeToBlackFadeSeconds=0.5\n\
                 [General]\nbDisableDoorAnimations=1\nbMysteryFade=2\n",
            ),
            (
                "NVSE\\Plugins\\LODFixes.ini",
                "[LOD]\nuiSpecularShine=65\nbObjectLODAlwaysSpecular=1\n\
                 [TerrainManager]\nfBlockLoadDistance=130000\nfBlockLoadDistanceLow=30000\n\
                 fSplitDistanceMult=1.25\nfTreeLoadDistance=50000\n",
            ),
            ("NVSE\\Plugins\\LongerWeatherTransitions.ini", "[Weather]\nfTransitionMultiplier=20\n"),
        ]);
        assert_eq!(c.transitions.door_seconds, 0.35);
        assert_eq!(c.transitions.fast_travel_seconds, 0.5);
        assert!(!c.transitions.door_animations);
        assert_eq!(c.transitions.unknown, vec![("General".into(), "bMysteryFade".into(), "2".into())]);
        assert_eq!(c.lod.specular_shine, Some(65.0));
        assert_eq!(c.lod.block_load_distance, Some(130_000.0));
        assert_eq!(c.lod.block_load_distance_low, Some(30_000.0));
        assert_eq!(c.lod.split_distance_mult, Some(1.25));
        assert_eq!(c.lod.tree_load_distance, Some(50_000.0));
        assert_eq!(c.lod.unknown, vec![("LOD".into(), "bObjectLODAlwaysSpecular".into(), "1".into())]);
        assert_eq!(c.climate.transition_multiplier, 20.0);
        assert_eq!(c.sources, ["NVSE\\Plugins\\BetterTransitions.ini", "NVSE\\Plugins\\LODFixes.ini", "NVSE\\Plugins\\LongerWeatherTransitions.ini"]);
    }

    /// A missing or malformed value leaves the plugin's default; a number out of range is
    /// clamped; a leading BOM and comments are passed over.
    #[test]
    fn a_bad_value_keeps_the_default_and_ranges_are_clamped() {
        let c = config(&[(
            "Config\\BetterTransitions.ini",
            "[Fade]\nfDoorFadeToBlackFadeSeconds=nonsense\nfFastTravelFadeToBlackFadeSeconds=-4\n",
        )]);
        assert_eq!(c.transitions.door_seconds, DEFAULT_DOOR_FADE);
        assert_eq!(c.transitions.fast_travel_seconds, 0.0);
        let d = config(&[("Config\\LODFixes.ini", "uiSpecularShine=1e9 ; big\n")]);
        assert_eq!(d.lod.specular_shine, Some(1000.0));
        let e = config(&[("Config\\ClimateControl.ini", "fTransitionMultiplier=0\n")]);
        assert_eq!(e.climate.transition_multiplier, 0.01);
    }

    /// Of two copies of a framework's file, the one earlier in the candidate list wins;
    /// the second is not read at all.
    #[test]
    fn the_first_candidate_file_wins() {
        let c = config(&[
            ("NVSE\\Plugins\\LODFixes.ini", "uiSpecularShine=10\n"),
            ("Config\\LODFixes.ini", "uiSpecularShine=99\n"),
        ]);
        assert_eq!(c.lod.specular_shine, Some(10.0));
        assert_eq!(c.sources, ["NVSE\\Plugins\\LODFixes.ini"]);
    }

    #[test]
    fn a_fade_and_the_weather_scale_have_flat_ends_and_keep_their_bounds() {
        assert_eq!(fade_alpha(0.0, true), 0.0);
        assert_eq!(fade_alpha(0.5, true), 0.5);
        assert_eq!(fade_alpha(2.0, true), 1.0);
        assert_eq!(fade_alpha(0.0, false), 1.0);
        assert_eq!(fade_alpha(1.0, false), 0.0);
        assert_eq!(scaled_transition_seconds(30.0, 20.0), 600.0);
        assert!((scaled_transition_seconds(30.0, 0.0) - 0.3).abs() < 1e-6);
        assert_eq!(scaled_transition_seconds(30.0, f32::NAN), 30.0);
        let (r65, r10) = (perceptual_roughness(65.0), perceptual_roughness(10.0));
        assert!(r65 > 0.0 && r65 < 1.0 && r65 < r10, "{r65} {r10}");
        assert_eq!(perceptual_roughness(0.0), 1.0);
    }
}
