//! The Stewie Tweaks INI reader (tweaks_ini.rs): the reference list's keys become the
//! Tweaks tab's starting values, and nothing a key does not say changes.

use super::*;

/// Every switch of the reference INI, each on but `bArmorPreventsBloodDecals` off, with
/// the four options' numbers and the two volumes.
fn reference_ini() -> String {
    let mut s = String::from("[Tweaks]\n");
    for (key, _) in SWITCHES {
        let on = if *key == "barmorpreventsblooddecals" { 0 } else { 1 };
        s.push_str(&format!("{key} = {on}\n"));
    }
    s.push_str(
        "bScaleMusicVolumeDuringDialogue = 1\n\
         fDialogueMusicVolumeMult = 0.4\n\
         bScaleRadioSongVolumeDuringDialogue = 1\n\
         fDialogueSongVolumeMult = 0.6\n\
         bSkipDeathcamHotkey = 1\n\
         fAttackDebounceTime = 2.5\n\
         bHeatbeatSoundsFade = 1\n\
         fDuration = 7\n\
         bImprovedWeather = 1\n\
         fFastTravelWeatherChangeDistanceThreshold = 1234\n\
         bMorePreciseRadMeter = 1\n\
         sFormat = %.3f\n",
    );
    s
}

#[test]
fn the_reference_keys_become_the_rows() {
    let ini = Ini::parse(&reference_ini());
    let mut t = TweakSettings::default();
    let applied = apply(&ini, &mut t);
    assert_eq!(applied.keys, 61);
    assert_eq!(applied.wired, 61);
    // One of each kind.
    assert!(t.stack_figures);
    assert!(t.game.faster_hacking_transition);
    assert!(t.keys_with_pad);
    assert!(t.remember_item_places);
    assert!(t.vats_stop_following_dead);
    assert!(!t.game.armor_blocks_blood, "an off switch is off, not left at its default");
    assert_eq!(t.dialogue_music_volume, 0.4);
    assert_eq!(t.dialogue_radio_volume, 0.6);
    assert_eq!(t.skip_death_cam_attack, 2.5);
    assert_eq!(t.heartbeat_fade_seconds, 7.0);
    assert_eq!(t.weather_trip_distance, 1234.0);
    assert_eq!(t.rad_decimals, 3);
}

/// Keys outside the reference list that name the task's behaviours (jump/fall, reload,
/// fights, V.A.T.S., sights, HUD, time-scaled minigames) are read too.
#[test]
fn named_examples_outside_the_reference_list_are_read() {
    let ini = Ini::parse(
        "[Tweaks]\n\
         bSpeedMultScalesJumpHeight = 1\n\
         bKeepFallHeightOnLoad = 1\n\
         bDisableReloadingNonEmptyClip = 1\n\
         bReloadJamsAffectedByAgility = 1\n\
         bHostilesPrioritizePlayer = 1\n\
         bKeepCrosshairWhenAiming = 1\n\
         bFirstPersonVATS = 1\n\
         bDisableWeaponFOV = 1\n\
         bTimescaleAffectsMinigames = 1\n\
         bHUDMarkerNameIndicator = 1\n",
    );
    let mut t = TweakSettings::default();
    assert_eq!(apply(&ini, &mut t).wired, 10);
    assert!(t.game.speed_scales_jump);
    assert!(t.keep_fall_height_on_load);
    assert!(t.game.reload_only_when_empty);
    assert!(t.game.jam_at_reload_pace);
    assert!(t.game.hostiles_prefer_player);
    assert!(t.crosshair_when_aiming);
    assert!(t.first_person_vats);
    assert!(t.no_sight_zoom);
    assert!(t.game.minigames_timescale);
    assert!(t.hud_marker_name);
}

#[test]
fn a_missing_key_changes_nothing() {
    let ini = Ini::parse("[Tweaks]\nbVatsExitKey = 1\n");
    let mut t = TweakSettings::default();
    let before = t.clone();
    let applied = apply(&ini, &mut t);
    assert_eq!(applied.keys, 1);
    assert_eq!(applied.wired, 1);
    assert!(t.kill_cam_exit_key);
    let mut after = t.clone();
    // Everything else is the default.
    after.kill_cam_exit_key = before.kill_cam_exit_key;
    assert_eq!(after, before);
}

#[test]
fn keys_not_of_the_reference_list_are_left_out() {
    // The plugin's own switches and an n/a tweak (the original's screenshot popup).
    let ini = Ini::parse("[INI]\nbSortAlphabetically = 1\nbMultiINISupport = 1\n[Tweaks]\nbNoScreenshotPopup = 1\n");
    let mut t = TweakSettings::default();
    let applied = apply(&ini, &mut t);
    assert_eq!(applied.keys, 3);
    assert_eq!(applied.wired, 0);
    assert_eq!(t, TweakSettings::default());
}

#[test]
fn comments_quotes_and_case_read_as_on_and_off() {
    let ini = Ini::parse(
        "; a comment\n\
         [Tweaks]\n\
         BCOMPRESSDUPLICATECONSOLEMESSAGES = 1 ; on\n\
         bVatsExitKey = \"0\"\n\
         bConsoleTextShadow = true\n\
         bWeaponImpactEffects = off\n",
    );
    let mut t = TweakSettings::default();
    assert_eq!(apply(&ini, &mut t).wired, 4);
    assert!(t.console_compress_repeats);
    assert!(!t.kill_cam_exit_key);
    assert!(t.console_text_shadow);
    assert!(!t.game.weapon_impacts);
}

#[test]
fn an_option_does_not_override_its_switched_off_row() {
    let ini = Ini::parse("[Tweaks]\nbScaleMusicVolumeDuringDialogue = 0\nfDialogueMusicVolumeMult = 0.2\n");
    let mut t = TweakSettings::default();
    assert_eq!(apply(&ini, &mut t).wired, 1);
    assert_eq!(t.dialogue_music_volume, 1.0);

    let ini = Ini::parse("[Tweaks]\nbHeatbeatSoundsFade = 0\nfDuration = 20\n");
    let mut t = TweakSettings::default();
    assert_eq!(apply(&ini, &mut t).wired, 1);
    assert_eq!(t.heartbeat_fade_seconds, 5.0);
}

#[test]
fn a_later_file_wins_when_the_strings_are_merged() {
    let main = "[Tweaks]\nbVatsExitKey = 0\nbCompressDuplicateConsoleMessages = 0\n";
    let sub = "[Tweaks]\nbVatsExitKey = 1\n";
    let ini = Ini::parse(&format!("{main}\r\n{sub}"));
    let mut t = TweakSettings::default();
    assert_eq!(apply(&ini, &mut t).wired, 2);
    assert!(t.kill_cam_exit_key);
    assert!(!t.console_compress_repeats);
}

#[test]
fn format_decimals_reads_the_readme_forms() {
    assert_eq!(format_decimals("%.3f"), Some(3));
    assert_eq!(format_decimals("RAD %.2f"), Some(2));
    assert_eq!(format_decimals("%g"), None);
    assert_eq!(format_decimals("%.10f"), None);
    assert_eq!(format_decimals(""), None);
}
