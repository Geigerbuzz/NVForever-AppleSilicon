//! The mod-facing settings of Better Transitions, LOD Fixes and Climate Control
//! (`fnv_game::ext_frameworks`) on a synthetic plugin: the settings the plugins register,
//! a script changing one, and Climate Control's one script function, GetOutgoingWeather.
//! No game data.

mod common;

use common::*;
use fnv_esm::{LoadOrder, Plugin, Schema};
use fnv_game::ext_frameworks::{self, DOOR_FADE_SETTING, FAST_TRAVEL_FADE_SETTING, SPECULAR_SHINE_SETTING, WEATHER_MULTIPLIER_SETTING};
use fnv_game::game::{Game, GameConfig};
use fnv_game::GameData;
use fnv_script::vm::XVal;
use fnv_script::FunctionTable;
use fnv_sim::{FormId, FormStore, RefTable, SimConfig, World};

const CLEAR: u32 = 0x801;
const RAIN: u32 = 0x802;

fn plugin_bytes() -> Vec<u8> {
    let wthr = |id: u32, edid: &str| record(b"WTHR", 0, id, &[sub(b"EDID", z(edid))]);
    [
        tes4(),
        top(b"WTHR", &wthr(CLEAR, "Clear")),
        top(b"WTHR", &wthr(RAIN, "Rain")),
        top(b"NPC_", &record(b"NPC_", 0, FormId::PLAYER_BASE.0, &[sub(b"EDID", z("Player"))])),
    ]
    .concat()
}

struct Fixture {
    data: GameData,
    forms: FormStore,
    refs: RefTable,
}

fn fixture() -> Fixture {
    let plugins = vec![Plugin::parse(&plugin_bytes(), "Frameworks.esm".into()).unwrap()];
    let lo = LoadOrder::new(&plugins).unwrap();
    let schema = Schema::load_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../schemas/fnv")).unwrap();
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas/script/functions.json");
    let json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
    let table = FunctionTable::load(&p).unwrap();
    let forms = FormStore::build(&lo, &schema);
    let refs = RefTable::build(&lo, &schema);
    let data = GameData::build(&lo, &schema, table, &json, &refs);
    Fixture { data, forms, refs }
}

fn game(f: &Fixture) -> Game<'_> {
    Game::new(&f.data, World::new(&f.forms, &f.refs, SimConfig::default()), GameConfig::default())
}

/// The settings the frameworks register are readable from a script, and a script's
/// `SetNumericGameSetting` is what the engine reads next (not the INI's older value).
#[test]
fn the_frameworks_settings_are_registered_and_scripts_can_change_them() {
    let f = fixture();
    let mut g = game(&f);
    let c = ext_frameworks::FrameworkConfig::read_with(|p| match p {
        "NVSE\\Plugins\\BetterTransitions.ini" => Some("fDoorFadeToBlackFadeSeconds=0.35\nfFastTravelFadeToBlackFadeSeconds=0.5\n".into()),
        "NVSE\\Plugins\\LODFixes.ini" => Some("uiSpecularShine=65\n".into()),
        "NVSE\\Plugins\\LongerWeatherTransitions.ini" => Some("fTransitionMultiplier=20\n".into()),
        _ => None,
    });
    c.register(&mut g.world);
    g.frameworks = c;
    let read = |g: &mut Game<'_>, name: &str| fnv_game::nvse::call(g, &Default::default(), "getnumericgamesetting", None, &[XVal::Str(name.into())]);
    assert_eq!(read(&mut g, DOOR_FADE_SETTING), Some(Ok(XVal::Num(f64::from(0.35f32)))));
    assert_eq!(read(&mut g, FAST_TRAVEL_FADE_SETTING), Some(Ok(XVal::Num(0.5))));
    assert_eq!(read(&mut g, SPECULAR_SHINE_SETTING), Some(Ok(XVal::Num(65.0))));
    assert_eq!(read(&mut g, WEATHER_MULTIPLIER_SETTING), Some(Ok(XVal::Num(20.0))));
    assert_eq!(g.framework_door_fade(), 0.35);
    // A script changes the fade after the INI was read. The setting is a plugin's, not a
    // record's: the engine still accepts it.
    let set = fnv_game::nvse::call(&mut g, &Default::default(), "setnumericgamesetting", None, &[XVal::Str(DOOR_FADE_SETTING.into()), XVal::Num(0.75)]);
    assert_eq!(set, Some(Ok(XVal::Num(1.0))));
    assert_eq!(g.framework_door_fade(), 0.75);
    assert_eq!(g.world.setting_f32(DOOR_FADE_SETTING), Some(0.75));
    // The INI's other values are unchanged.
    assert_eq!(g.framework_fast_travel_fade(), 0.5);
    assert_eq!(g.framework_lod_shine(), Some(65.0));
    assert_eq!(g.framework_weather_multiplier(), 20.0);
}

/// GetOutgoingWeather is the weather shown before the one shown now; 0 before any change,
/// and still the previous one when the same weather is reported again.
#[test]
fn the_outgoing_weather_is_the_one_before_the_change() {
    let f = fixture();
    let mut g = game(&f);
    let call = |g: &mut Game<'_>| fnv_game::nvse::call(g, &Default::default(), "getoutgoingweather", None, &[]);
    assert_eq!(call(&mut g), Some(Ok(XVal::Ref(0))));
    g.set_shown_weather(FormId(CLEAR), false);
    assert_eq!(call(&mut g), Some(Ok(XVal::Ref(0))));
    g.set_shown_weather(FormId(RAIN), false);
    assert_eq!(call(&mut g), Some(Ok(XVal::Ref(CLEAR))));
    g.set_shown_weather(FormId(RAIN), false);
    assert_eq!(call(&mut g), Some(Ok(XVal::Ref(CLEAR))));
}

/// A weather fade's length with Longer Weather Transitions' factor; the sky's own clock
/// scales it (`nvforever::sky::advance_fade`).
#[test]
fn the_weather_transition_multiplier_scales_the_fade() {
    assert_eq!(ext_frameworks::scaled_transition_seconds(30.0, 20.0), 600.0);
    assert_eq!(ext_frameworks::scaled_transition_seconds(0.0, 20.0), 0.0);
    assert_eq!(ext_frameworks::scaled_transition_seconds(30.0, 1.0), 30.0);
}
