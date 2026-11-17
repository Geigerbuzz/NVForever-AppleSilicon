//! Stewie's Tweaks' own INI as the Tweaks tab's starting values
//! (docs/design/tweaks.md, "Next"): the keys the reference modlist sets are read from
//! `Data\NVSE\Plugins\nvse_stewie_tweaks.ini` once at start-up, before NVForever's own
//! `NVForever.ini` is applied, so a player's stored row still wins.
//!
//! Only the keys whose behaviour NVForever already has as a Tweaks row are read; the
//! catalogue's "VNV on" column is the reference modlist's generated INI. A key whose
//! feature the engine already behaves as, that needs the plugin's own menu files, or
//! that fixes a bug of the original, is not a setting here and stays out. No value is
//! invented: a key absent from the INI changes nothing, and an unreadable or missing
//! file leaves every row at its own default.
//!
//! The original's `bMultiINISupport` reads `Data\NVSE\Plugins\Tweaks\INIs\*.ini` over
//! the main file [documented: the plugin's readme, "Allow INIs in the
//! Data\NVSE\Plugins\Tweaks\INIs folder to overwrite the main INI"]. NVForever applies
//! the files in name order, a later one winning, unless the main file says 0
//! [hypothesis: the readme does not name the order; the mods layer's later-wins rule is
//! used].

use crate::tweaks::TweakSettings;
use std::collections::HashMap;

/// The plugin's settings file, under `Data` [documented: the readme].
pub const FILE: &str = "NVSE\\Plugins\\nvse_stewie_tweaks.ini";

/// The folder of the per-mod INIs the plugin reads over it [documented: the readme].
const INIS: &str = "nvse\\plugins\\tweaks\\inis\\";

/// A whole INI's keys, lower-cased, by their last value (a later line or a later file
/// wins).
#[derive(Debug, Default)]
pub struct Ini {
    values: HashMap<String, String>,
}

impl Ini {
    /// Read `text` (one file's or several merged by concatenation): `[section]` lines
    /// and `key=value` lines, `;` and `#` comments, a quoted value whole.
    pub fn parse(text: &str) -> Ini {
        let mut values = HashMap::new();
        for line in text.trim_start_matches('\u{feff}').lines() {
            let l = line.trim();
            if l.is_empty() || l.starts_with(';') || l.starts_with('#') {
                continue;
            }
            // The readme puts every tweak in [Tweaks] and the plugin's own switches in
            // [INI]; a key is looked up by its name alone, so a value under any section
            // counts (the files generated for the reference list keep them in [Tweaks]).
            if l.starts_with('[') {
                continue;
            }
            let Some((k, v)) = l.split_once('=') else { continue };
            let k = k.trim().to_ascii_lowercase();
            if k.is_empty() {
                continue;
            }
            values.insert(k, value(v));
        }
        Ini { values }
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.values.get(&key.to_ascii_lowercase()).map(String::as_str)
    }

    /// A switch's value: `0`, `false`, `off`, `no` are off; `1`, `true`, `on`, `yes` on
    /// (any other number on, as an INI switch is an integer) [documented: the readme's
    /// setting guide, "b... a boolean value (0 or 1)"].
    pub fn switch(&self, key: &str) -> Option<bool> {
        let v = self.get(key)?.trim().to_ascii_lowercase();
        Some(match v.as_str() {
            "0" | "false" | "off" | "no" => false,
            "1" | "true" | "on" | "yes" => true,
            _ => v.parse::<f64>().ok()? != 0.0,
        })
    }

    pub fn number(&self, key: &str) -> Option<f32> {
        self.get(key)?.trim().trim_matches('"').parse().ok()
    }

    /// How many keys the INI has (every one, not only the ones read here).
    pub fn len(&self) -> usize {
        self.values.len()
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }
}

/// A value without its inline comment, one surrounding quote pair taken off.
fn value(v: &str) -> String {
    let v = v.trim();
    if let Some(rest) = v.strip_prefix('"') {
        if let Some((inside, _)) = rest.split_once('"') {
            return inside.to_string();
        }
    }
    v.split([';', '#']).next().unwrap_or("").trim().to_string()
}

/// The text of the main INI and, under `bMultiINISupport`, the per-mod ones over it,
/// from the game's Data and NVForever's mods layer. `None` when the main file is not
/// there (the plugin is not installed, or its INI was never generated).
pub fn read(data: &nvf_assets::GameData) -> Option<(String, usize)> {
    let text = data.vfs.read(FILE)?.ok().map(|b| String::from_utf8_lossy(&b).into_owned())?;
    let mut merged = text;
    let multi = Ini::parse(&merged).switch("bMultiINISupport").unwrap_or(true);
    let mut files = 1;
    if multi {
        for path in data.vfs.paths(|p| p.starts_with(INIS) && p.ends_with(".ini")) {
            let Some(bytes) = data.vfs.read(&path).and_then(Result::ok) else { continue };
            merged.push_str("\r\n");
            merged.push_str(&String::from_utf8_lossy(&bytes));
            files += 1;
        }
    }
    Some((merged, files))
}

/// What reading the INI changed.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Applied {
    /// Keys the file has.
    pub keys: usize,
    /// Keys NVForever has a Tweaks row for and read.
    pub wired: usize,
}

/// Put the INI's values into `t`, the keys whose feature is a row of NVForever's Tweaks
/// tab. Every other key is left alone: its feature is already the engine's behaviour, is
/// not on this platform, or needs the plugin's own files (docs/design/tweaks.md).
pub fn apply(ini: &Ini, t: &mut TweakSettings) -> Applied {
    // The switches first: 53 of the reference INI's 103 keys, each the same as a row of
    // the Tweaks tab (docs/design/tweaks.md's "VNV on" rows), and the ten named extras
    // outside that list (EXTRA_SWITCHES).
    let mut wired = 0;
    for (key, apply) in SWITCHES.iter().chain(EXTRA_SWITCHES) {
        if let Some(on) = ini.switch(key) {
            apply(t, on);
            wired += 1;
        }
    }
    // The two volumes: the switch turns the row off, the multiplier sets it; NVForever's
    // row is a part of the original volume, 1 changing nothing.
    if ini.switch("bscalemusicvolumeduringdialogue").is_some() {
        t.dialogue_music_volume = 1.0;
        wired += 1;
    }
    if ini.switch("bscalemusicvolumeduringdialogue") != Some(false) {
        if let Some(v) = ini.number("fdialoguemusicvolumemult") {
            t.dialogue_music_volume = v.clamp(0.0, 2.0);
            wired += 1;
        }
    }
    if ini.switch("bscaleradiosongvolumeduringdialogue").is_some() {
        t.dialogue_radio_volume = 1.0;
        wired += 1;
    }
    if ini.switch("bscaleradiosongvolumeduringdialogue") != Some(false) {
        if let Some(v) = ini.number("fdialoguesongvolumemult") {
            t.dialogue_radio_volume = v.clamp(0.0, 2.0);
            wired += 1;
        }
    }
    // The numbers a row takes from an option (the catalogue's rows give each its range).
    if ini.switch("bskipdeathcamhotkey") != Some(false) {
        if let Some(v) = ini.number("fattackdebouncetime") {
            t.skip_death_cam_attack = v.clamp(0.0, 10.0);
            wired += 1;
        }
    }
    if ini.switch("bheatbeatsoundsfade") != Some(false) {
        if let Some(v) = ini.number("fduration") {
            t.heartbeat_fade_seconds = v.clamp(0.0, 30.0);
            wired += 1;
        }
    }
    if ini.switch("bimprovedweather") != Some(false) {
        if let Some(v) = ini.number("ffasttravelweatherchangedistancethreshold") {
            t.weather_trip_distance = v.clamp(0.0, 100_000.0);
            wired += 1;
        }
    }
    if ini.switch("bmorepreciseradmeter") != Some(false) {
        if let Some(n) = ini.get("sformat").and_then(format_decimals) {
            t.rad_decimals = n;
            wired += 1;
        }
    }
    // `bSeparateHorizontalSensitivity` and `bDoubleTapReloadToChangeAmmoType` have rows
    // whose options NVForever does not build (a second slider, the swap window): the
    // switches themselves are read above.
    Applied { keys: ini.len(), wired }
}

/// The number of decimals in an INI format string (`%.2f` -> 2, `%g` -> none)
/// [documented: the readme, "supports 0-9 decimal places with %.1f, %.2f etc."].
fn format_decimals(s: &str) -> Option<u8> {
    let at = s.find("%.")?;
    let digits: String = s[at + 2..].chars().take_while(char::is_ascii_digit).collect();
    digits.parse::<u8>().ok().filter(|n| *n <= 9)
}

/// Every switch key the reference INI sets that is a row of the Tweaks tab, with the
/// field it sets. The order is the catalogue's.
type Switch = fn(&mut TweakSettings, bool);
const SWITCHES: &[(&str, Switch)] = &[
    ("bbetterpickupprompt", |t, on| t.stack_figures = on),
    ("bdeselecthotkeys", |t, on| t.deselect_hotkeys = on),
    ("bfastercontrollerpovrotate", |t, on| t.faster_pad_orbit = on),
    ("bfasterhackingtransition", |t, on| t.game.faster_hacking_transition = on),
    ("bgodmodepreventslegcripplesound", |t, on| t.god_mode_quiet_landing = on),
    ("bnonselectableplayerinconsole", |t, on| t.console_skips_player = on),
    ("bnoskillmessageifincreaseiszero", |t, on| t.game.no_book_message_without_gain = on),
    ("bpipboylightandholsteringignoretimescale", |t, on| t.holster_real_time = on),
    ("breloadingwithnoammoswapsammotypes", |t, on| t.game.empty_reload_swaps_ammo = on),
    ("bshiftignoresfriendlyvats", |t, on| t.game.vats_shift_ignores_friends = on),
    ("bshiftscreenshothidesmenus", |t, on| t.shift_screenshot_hides = on),
    ("bvatsexitkey", |t, on| t.kill_cam_exit_key = on),
    ("bdoubletapreloadtochangeammotype", |t, on| t.double_tap_ammo = on),
    ("bselectunavailableradios", |t, on| t.game.select_unavailable_radios = on),
    ("bskipdeathcamhotkey", |t, on| t.skip_death_cam = on),
    ("benemyhealthbarshowbuffedhp", |t, on| t.game.buffed_health_bars = on),
    ("bhideredcrosshairondistantinvisibletargets", |t, on| t.no_red_crosshair_on_cloaked = on),
    ("bdescriptivemarkeraddedmessage", |t, on| t.descriptive_marker_added = on),
    ("bhidegrenadeindicatorfornodamageexplosions", |t, on| t.grenade_indicator_skip_harmless = on),
    ("bmorepreciseradmeter", |t, on| t.precise_rad_meter = on),
    ("bbartershowcapschange", |t, on| t.barter_caps_change = on),
    ("bcapitalizerecipecategories", |t, on| t.game.capitalize_recipe_categories = on),
    ("bcolorrecentlyaddedmapmarkers", |t, on| t.game.recent_markers_red = on),
    ("bhidecursorindialog", |t, on| t.no_pointer_in_dialogue = on),
    ("blevelupscrollwheelsupport", |t, on| t.levelup_wheel = on),
    ("blivinganatomyshowdr", |t, on| t.living_anatomy_dr = on),
    ("bmapremembersposition", |t, on| t.game.remember_map_position = on),
    ("bnumberedcomputerhotkeys", |t, on| t.numbered_terminal_keys = on),
    ("brecurringchallengeindicator", |t, on| t.game.mark_recurring_challenges = on),
    ("bshowbookeffects", |t, on| t.game.show_book_effects = on),
    ("bshowweaponammouseinmenus", |t, on| t.game.show_weapon_ammo_use = on),
    ("bskipskillmenuifnopointstoassign", |t, on| t.game.skip_skill_page_without_points = on),
    ("bsortequipableammo", |t, on| t.usable_ammo_first = on),
    ("bsynchronizecontainercategories", |t, on| t.sync_categories = on),
    ("bmainmenucontinueicon", |t, on| t.continue_shows_save = on),
    ("brememberpipboyscrollpositions", |t, on| t.remember_item_places = on),
    ("bshowweaponpoisoneffects", |t, on| t.game.show_poison_effects = on),
    ("barmorsoundsplayin3d", |t, on| t.armor_sounds_3d = on),
    ("bbetterflycam", |t, on| t.better_flycam = on),
    ("bcompressduplicateconsolemessages", |t, on| t.console_compress_repeats = on),
    ("bconsoleprintsincludetimestamp", |t, on| t.console_timestamps = on),
    ("bconsoletextshadow", |t, on| t.console_text_shadow = on),
    ("bmodconsoleprintsincludename", |t, on| t.game.print_plugin_names = on),
    ("bmoreresponsivecontrolleraiming", |t, on| t.responsive_stick = on),
    ("bnoplayernamelimit", |t, on| t.game.no_name_limit = on),
    ("bpowerarmorpreventsscreenblood", |t, on| t.power_armor_no_screen_blood = on),
    ("brememberconsolehistory", |t, on| t.remember_console_history = on),
    ("ballowkeyboardandmousewithcontrollerconnected", |t, on| t.keys_with_pad = on),
    ("barmorpreventsblooddecals", |t, on| t.game.armor_blocks_blood = on),
    ("bheatbeatsoundsfade", |t, on| t.heartbeat_fade = on),
    ("bimprovedweather", |t, on| t.improved_weather = on),
    ("bvatsstopfollowingdeadtargets", |t, on| t.vats_stop_following_dead = on),
    ("bweaponimpacteffects", |t, on| t.game.weapon_impacts = on),
];

/// Switch keys outside the reference modlist's set that the same player's INI may carry,
/// and whose behaviour the engine already has as a row: the jump and fall rules, reload
/// and jam pace, fight targets, V.A.T.S.'s view, the iron-sight zoom and the HUD's place
/// name. Each is a real key in the plugin's readme/`AllTweaks.json` and a row in
/// `tweaks.rs` (docs/design/tweaks.md).
const EXTRA_SWITCHES: &[(&str, Switch)] = &[
    ("bspeedmultscalesjumpheight", |t, on| t.game.speed_scales_jump = on),
    ("bkeepfallheightonload", |t, on| t.keep_fall_height_on_load = on),
    ("bdisablereloadingnonemptyclip", |t, on| t.game.reload_only_when_empty = on),
    ("breloadjamsaffectedbyagility", |t, on| t.game.jam_at_reload_pace = on),
    ("bhostilesprioritizeplayer", |t, on| t.game.hostiles_prefer_player = on),
    ("bkeepcrosshairwhenaiming", |t, on| t.crosshair_when_aiming = on),
    ("bfirstpersonvats", |t, on| t.first_person_vats = on),
    ("bdisableweaponfov", |t, on| t.no_sight_zoom = on),
    ("btimescaleaffectsminigames", |t, on| t.game.minigames_timescale = on),
    ("bhudmarkernameindicator", |t, on| t.hud_marker_name = on),
];

#[cfg(test)]
#[path = "tweaks_ini_tests.rs"]
mod tests;
