//! The window's mode: an ordinary window (`--window windowed`, the default) or borderless
//! full screen on the display chosen in the Display group's "Monitor" row (the first
//! display until one is chosen; `--window borderless`). The settings page's Display group
//! switches it while the game runs (`settings.rs`), kept in `NVForever.ini` like every
//! switch. Alt+Enter flips the same row from anywhere in the game (#2209,
//! `nvf_play::full_screen_key`). Each mode the primary window takes is logged.
//!
//! **Full screen renders 1:1 unless asked otherwise.** On the owner's 3024x1964 panel
//! `--window borderless` draws the display's size (no scaling, no letterboxing), and
//! `--window fullscreen` takes the monitor's own video mode exclusively; the line
//! `window: drawable 3024x1964, render 3024x1964 (native)` says what the drawable is.
//! `--fullscreen-size WxH`, or an explicit `--size WxH` with `--window borderless`, is the
//! opt-in smaller render: the window still fills the display, the camera's viewport is a
//! centered `WxH` rectangle, and the rest is black bars. The game (world, UI and menus)
//! draws at `WxH` 1:1 into that rectangle; screenshots are cropped to it. This is honest
//! native pixels at a smaller size, not upscaling.
//!
//! **The resolution** is the Display group's first row, a dropdown of the sizes the
//! window's monitor can show (its video modes, smallest first) [owner 2026-10-18: a
//! resolution dropdown at the top of Display, a 20 s countdown back to the one before].
//! In a window it is the window's size (`--size`); in full screen the monitor's own size
//! is borderless full screen as before, and a smaller one switches the monitor to it
//! (exclusive full screen at that video mode, its highest refresh rate) [design]. The two
//! are kept apart, so leaving full screen gives back the window's size: kept in the INI
//! as `resolution=<window>;<full screen>` (`desktop`: the monitor's own), e.g.
//! `resolution=1600x900;desktop`. A resolution chosen on the page goes back to the one
//! before unless it is kept within 20 seconds (`nvf_play::settings::PendingKeep`).
//!
//! [`apply_display`] makes the window what `Args` and [`FullScreenSize`] ask whenever they
//! change, so the settings only write those (a window resized by its frame is left as it
//! is until they change).

use crate::Args;
use bevy::camera::{ClearColorConfig, NormalizedRenderTarget, RenderTarget, Viewport};
use bevy::prelude::*;
use bevy::render::view::screenshot::ScreenshotCaptured;
use bevy::window::{Monitor, MonitorSelection, OnMonitor, PresentMode, PrimaryMonitor, PrimaryWindow, VideoMode, VideoModeSelection, WindowMode, WindowPosition};
use std::path::Path;

/// `--window`: how the game's window is shown.
#[derive(clap::ValueEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowChoice {
    /// A window of --size with a frame.
    #[default]
    Windowed,
    /// Borderless full screen on the display chosen in the Display group's "Monitor" row.
    /// The display's own size is drawn 1:1; --fullscreen-size (or an explicit --size) asks
    /// for a smaller, letterboxed render instead.
    Borderless,
    /// Exclusive full screen: the monitor's own video mode (its native 3024x1964 on the
    /// owner's panel), the display captured by the app.
    Fullscreen,
    /// A measuring window: undecorated, at (0,0), exactly the size given by --size in
    /// physical pixels (3024x1964 on the owner's panel), created unfocused and never key.
    /// No display-mode or Space change; for measurements only.
    Test,
}

impl WindowChoice {
    pub fn mode(self) -> WindowMode {
        match self {
            WindowChoice::Windowed | WindowChoice::Test => WindowMode::Windowed,
            // `Current` cannot be resolved while the window is being created (it has no
            // monitor yet) [documented: bevy_window MonitorSelection]; on Wayland there is no
            // "primary" monitor either [documented: winit Wayland backend], so the compositor
            // places the window [observed: #1641]. This is only the window's initial mode:
            // `apply_display` moves it to the chosen display (the first one until a choice is
            // kept) once the monitors are known.
            WindowChoice::Borderless => WindowMode::BorderlessFullscreen(MonitorSelection::Primary),
            WindowChoice::Fullscreen => WindowMode::Fullscreen(MonitorSelection::Primary, VideoModeSelection::Current),
        }
    }
}

/// Full screen's resolution: `None` the monitor's own (borderless), else that size
/// (exclusive full screen).
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FullScreenSize(pub Option<UVec2>);

/// The centered render rectangle a display-sized borderless window draws into (a letterbox
/// for `--fullscreen-size`/an explicit `--size`); `None` when the view fills the drawable
/// 1:1 (the default).
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RenderViewport(pub Option<ViewportRect>);

/// A physical rectangle in a render target, top-left origin: what the camera's viewport is
/// and where the screenshot is cropped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewportRect {
    pub position: UVec2,
    pub size: UVec2,
}

/// The render size asked for in borderless full screen: `--fullscreen-size`, else an
/// explicit `--size`; `None` for the display's own 1:1 size (and in a window).
pub fn render_size(args: &Args) -> Option<UVec2> {
    if args.window != WindowChoice::Borderless {
        return None;
    }
    if let Some(s) = args.fullscreen_size.as_deref().and_then(parse_size) {
        return Some(s);
    }
    args.size_given.then(|| parse_size(&args.size)).flatten()
}

/// The centered `size` rectangle inside `drawable`, or `None` when they are the same (draw
/// 1:1) or `size` does not fit.
pub fn letterbox(size: UVec2, drawable: UVec2) -> Option<ViewportRect> {
    if size == drawable || drawable.x == 0 || drawable.y == 0 || size.x > drawable.x || size.y > drawable.y {
        return None;
    }
    Some(ViewportRect { position: (drawable - size) / 2, size })
}

/// What the window's monitor can show: its own size (as the desktop has it, noted while
/// not in exclusive full screen) and its video modes.
#[derive(Resource, Clone, Debug, Default)]
pub struct MonitorModes {
    pub desktop: Option<UVec2>,
    pub modes: Vec<VideoMode>,
    /// Every monitor, for the Display "Monitor" list and for selecting one (its entity)
    /// once it is known.
    pub monitors: Vec<MonitorInfo>,
    /// The monitor the window is on now (its entity), for comparing against a chosen one.
    pub current: Option<Entity>,
    /// The monitor's backing scale (2 on Retina panels): full screen draws physical pixels
    /// 1:1, so its scale factor override is this rather than the windowed mode's 1.
    pub scale_factor: f32,
}

/// A monitor: its connector name (stable — kept in the INI), its entity, its native size
/// (for the list's label), and its position in the desktop (for a stable left-to-right,
/// top-to-bottom order).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MonitorInfo {
    pub name: String,
    pub entity: Entity,
    pub size: UVec2,
    pub position: IVec2,
}

impl MonitorModes {
    /// The sizes of the video modes, smallest first, none under 640x480.
    pub fn sizes(&self) -> Vec<UVec2> {
        let mut s: Vec<UVec2> = self.modes.iter().map(|m| m.physical_size).filter(|s| s.x >= 640 && s.y >= 480).collect();
        s.extend(self.desktop);
        s.sort_by_key(|s| (u64::from(s.x) * u64::from(s.y), s.x));
        s.dedup();
        s
    }

    /// The video mode of size `size` with the highest refresh rate.
    fn mode_of(&self, size: UVec2) -> Option<VideoMode> {
        self.modes.iter().filter(|m| m.physical_size == size).max_by_key(|m| (m.refresh_rate_millihertz, m.bit_depth)).copied()
    }
}

/// The display borderless full screen opens on: the Display "Monitor" choice (kept in the
/// INI by connector name), or the first display until one is chosen (or if the chosen one
/// is not attached now).
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct MonitorChoice(pub Option<String>);

/// The "Monitor" list's label for a display: "Display N (WxH)".
fn monitor_label(i: usize, m: &MonitorInfo) -> String {
    format!("Display {} ({}x{})", i + 1, m.size.x, m.size.y)
}

/// A stable display order, independent of the discovery order: left-to-right, then
/// top-to-bottom (the discovery order can put the window's current display first).
fn ordered(mut monitors: Vec<MonitorInfo>) -> Vec<MonitorInfo> {
    monitors.sort_by_key(|m| (m.position.x, m.position.y));
    monitors
}

/// The monitor selection for [`MonitorChoice`]: the chosen monitor by its name, else the
/// first monitor (the default); no monitor known yet → `Primary`.
fn borderless_selection(modes: &MonitorModes, monitor: &MonitorChoice) -> MonitorSelection {
    let chosen = match &monitor.0 {
        Some(name) => modes.monitors.iter().find(|m| &m.name == name),
        None => None,
    };
    chosen.or_else(|| modes.monitors.first()).map_or(MonitorSelection::Primary, |m| MonitorSelection::Entity(m.entity))
}

pub struct WindowModePlugin;

/// Apply the chosen window settings before telemetry snapshots their physical size.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ApplyWindowMode;

impl Plugin for WindowModePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<FullScreenSize>()
            .init_resource::<MonitorModes>()
            .init_resource::<MonitorChoice>()
            .init_resource::<RenderViewport>()
            .add_systems(Update, (watch_monitor, apply_display, fit_fullscreen, apply_viewport, log_mode, log_drawable).chain().in_set(ApplyWindowMode))
            .add_systems(Update, present_mode_aid);
    }
}

/// `NVF_PRESENT_MODE=auto_vsync|auto_no_vsync|mailbox|immediate|fifo|fifo_relaxed`: a
/// measuring aid that asks the window for one present mode (after the display-sync row's
/// own choice, when it changes). Unsupported modes are left to wgpu, whose configuration
/// error fails the run; the log names what was asked. A run without the variable is
/// unchanged.
fn present_mode_aid(mut windows: Query<&mut Window, With<PrimaryWindow>>, mut said: Local<bool>) {
    let Ok(value) = std::env::var("NVF_PRESENT_MODE") else { return };
    let mode = match value.trim().to_ascii_lowercase().as_str() {
        "auto_vsync" | "autovsync" => PresentMode::AutoVsync,
        "auto_no_vsync" | "autonovsync" => PresentMode::AutoNoVsync,
        "mailbox" => PresentMode::Mailbox,
        "immediate" => PresentMode::Immediate,
        "fifo" => PresentMode::Fifo,
        "fifo_relaxed" | "fiforelaxed" => PresentMode::FifoRelaxed,
        other => {
            if !*said {
                *said = true;
                warn!("test aid NVF_PRESENT_MODE: {other:?} is none of auto_vsync, auto_no_vsync, mailbox, immediate, fifo, fifo_relaxed");
            }
            return;
        }
    };
    let Ok(mut w) = windows.single_mut() else { return };
    if w.present_mode != mode {
        w.present_mode = mode;
        if !*said {
            *said = true;
            info!("test aid NVF_PRESENT_MODE: asking for {mode:?}");
        }
    }
}

/// The settings page's switch: full screen on or off (`apply_display` does it).
pub fn set_borderless(world: &mut World, on: bool) {
    world.resource_mut::<Args>().window = if on { WindowChoice::Borderless } else { WindowChoice::Windowed };
}

/// "WxH".
pub fn size_text(s: UVec2) -> String {
    format!("{}x{}", s.x, s.y)
}

/// A size from "WxH" (at least 320x240, at most 16384 a side).
pub fn parse_size(t: &str) -> Option<UVec2> {
    let (w, h) = t.trim().split_once(['x', 'X'])?;
    let s = UVec2::new(w.trim().parse().ok()?, h.trim().parse().ok()?);
    (s.x >= 320 && s.y >= 240 && s.x <= 16384 && s.y <= 16384).then_some(s)
}

/// The resolution row's choices: the monitor's sizes (in a window none larger than the
/// monitor), the chosen one among them.
pub fn resolution_names(world: &World) -> Vec<String> {
    let m = world.resource::<MonitorModes>();
    let windowed = world.resource::<Args>().window == WindowChoice::Windowed;
    let mut sizes: Vec<UVec2> = m.sizes().into_iter().filter(|s| !windowed || m.desktop.is_none_or(|d| s.x <= d.x && s.y <= d.y)).collect();
    if let Some(c) = parse_size(&resolution_chosen(world)) {
        if !sizes.contains(&c) {
            sizes.push(c);
            sizes.sort_by_key(|s| (u64::from(s.x) * u64::from(s.y), s.x));
        }
    }
    sizes.into_iter().map(size_text).collect()
}

/// The resolution in use: the window's, or full screen's (the monitor's own when it is
/// borderless).
pub fn resolution_chosen(world: &World) -> String {
    let args = world.resource::<Args>();
    let full = world.resource::<FullScreenSize>().0;
    let desktop = world.resource::<MonitorModes>().desktop;
    match args.window {
        WindowChoice::Windowed => parse_size(&args.size).map_or(args.size.clone(), size_text),
        WindowChoice::Test => parse_size(&args.size).map_or(args.size.clone(), size_text),
        WindowChoice::Borderless => match render_size(args) {
            Some(s) => size_text(s),
            None => match (full, desktop) {
                (Some(s), _) | (None, Some(s)) => size_text(s),
                (None, None) => "desktop".to_string(),
            },
        },
        WindowChoice::Fullscreen => match (full, desktop) {
            (Some(s), _) | (None, Some(s)) => size_text(s),
            (None, None) => "desktop".to_string(),
        },
    }
}

/// Take a resolution from the row: the window's size, the borderless render size (the
/// letterbox), or exclusive full screen's video mode.
pub fn resolution_pick(world: &mut World, name: &str) -> bool {
    let Some(s) = parse_size(name) else { return false };
    let desktop = world.resource::<MonitorModes>().desktop;
    match world.resource::<Args>().window {
        WindowChoice::Windowed => world.resource_mut::<Args>().size = size_text(s),
        WindowChoice::Test => world.resource_mut::<Args>().size = size_text(s),
        WindowChoice::Borderless => {
            // A borderless full screen smaller than the display is a letterboxed render,
            // not a monitor mode switch (no scaling, no display mode change).
            world.resource_mut::<Args>().fullscreen_size = (desktop != Some(s)).then(|| size_text(s));
            world.resource_mut::<FullScreenSize>().0 = None;
        }
        WindowChoice::Fullscreen => world.resource_mut::<FullScreenSize>().0 = (desktop != Some(s)).then_some(s),
    }
    true
}

/// Both resolutions as the INI keeps them: `<window>;<full screen>`.
pub fn resolution_save(world: &World) -> String {
    let full = world.resource::<FullScreenSize>().0.map_or("desktop".to_string(), size_text);
    format!("{};{full}", world.resource::<Args>().size)
}

/// Both resolutions from the INI's text (a window's size alone also does).
pub fn resolution_load(world: &mut World, text: &str) -> bool {
    let (window, full) = text.split_once(';').unwrap_or((text, ""));
    let Some(window) = parse_size(window) else { return false };
    let full = match full.trim() {
        "" => world.resource::<FullScreenSize>().0,
        f if f.eq_ignore_ascii_case("desktop") => None,
        f => match parse_size(f) {
            Some(s) => Some(s),
            None => return false,
        },
    };
    world.resource_mut::<Args>().size = size_text(window);
    world.resource_mut::<FullScreenSize>().0 = full;
    true
}

/// The Display "Monitor" list's choices: each display as "Display N (WxH)".
pub fn monitor_names(world: &World) -> Vec<String> {
    world.resource::<MonitorModes>().monitors.iter().enumerate().map(|(i, m)| monitor_label(i, m)).collect()
}

/// The chosen display: the saved choice while it is still attached, else the first display.
pub fn monitor_chosen(world: &World) -> String {
    let m = world.resource::<MonitorModes>();
    let c = world.resource::<MonitorChoice>();
    let idx = match &c.0 {
        Some(name) => m.monitors.iter().position(|m| &m.name == name).unwrap_or(0),
        None => 0,
    };
    m.monitors.get(idx).map(|m| monitor_label(idx, m)).unwrap_or_default()
}

/// Choose a display by its label; false when it is not attached now.
pub fn monitor_pick(world: &mut World, label: &str) -> bool {
    let found = world.resource::<MonitorModes>().monitors.iter().enumerate().find(|(i, m)| monitor_label(*i, m) == label).map(|(_, m)| m.name.clone());
    let Some(name) = found else { return false };
    world.resource_mut::<MonitorChoice>().0 = Some(name);
    true
}

/// The monitor choice as the INI keeps it: its connector name, or "" for none (the first
/// display).
pub fn monitor_save(world: &World) -> String {
    world.resource::<MonitorChoice>().0.clone().unwrap_or_default()
}

/// The monitor choice from its INI text; "" is none (the first display).
pub fn monitor_load(world: &mut World, text: &str) -> bool {
    let name = text.trim();
    world.resource_mut::<MonitorChoice>().0 = (!name.is_empty()).then(|| name.to_string());
    true
}

/// Note the window's monitor for the resolution list (its video modes and, while not in
/// exclusive full screen, its size), and the window's actual monitor (from `OnMonitor`, for
/// comparing against a chosen display).
fn watch_monitor(windows: Query<(&Window, Option<&OnMonitor>), With<PrimaryWindow>>, monitors: Query<(Entity, &Monitor, Has<PrimaryMonitor>)>, mut modes: ResMut<MonitorModes>) {
    let Ok((w, on)) = windows.single() else { return };
    let monitor = on.and_then(|o| monitors.get(o.0).ok()).or_else(|| monitors.iter().find(|m| m.2)).or_else(|| monitors.iter().next());
    let Some((_, m, _)) = monitor else { return };
    let desktop = if matches!(w.mode, WindowMode::Fullscreen(..)) { modes.desktop } else { Some(m.physical_size()) };
    let all = ordered(monitors.iter().map(|(e, m, _)| MonitorInfo { name: m.name.clone().unwrap_or_default(), entity: e, size: m.physical_size(), position: m.physical_position }).collect());
    let current = on.map(|o| o.0);
    let scale_factor = m.scale_factor as f32;
    if modes.desktop != desktop || modes.modes != m.video_modes || modes.monitors != all || modes.current != current || modes.scale_factor != scale_factor {
        info!("window: monitor {} {}, {} video modes", m.name.as_deref().unwrap_or("?"), desktop.map_or("?".to_string(), size_text), m.video_modes.len());
        modes.desktop = desktop;
        modes.modes = m.video_modes.clone();
        modes.monitors = all;
        modes.current = current;
        modes.scale_factor = scale_factor;
    }
}

/// What [`apply_display`] last made the window: the mode, the window size, the full-screen
/// size and the chosen monitor.
type DisplayWant = (WindowChoice, String, Option<UVec2>, Option<String>);

/// [`apply_display`]'s frame-to-frame state.
#[derive(Default)]
struct DisplayState {
    /// The frame after a monitor move bounced through windowed: the target mode to enter.
    bounce: Option<WindowMode>,
}

/// Make the window what `Args` (`window`, `size`) and [`FullScreenSize`] ask, when they
/// change (and again once the monitor's modes are known, for exclusive full screen).
fn apply_display(args: Res<Args>, full: Res<FullScreenSize>, modes: Res<MonitorModes>, monitor: Res<MonitorChoice>, mut windows: Query<&mut Window, With<PrimaryWindow>>, mut last: Local<Option<DisplayWant>>, mut state: Local<DisplayState>) {
    // The frame after a monitor move bounced through windowed: enter the target mode.
    if let Some(mode) = state.bounce {
        if let Ok(mut w) = windows.single_mut() {
            if w.mode != mode {
                w.mode = mode;
            }
            state.bounce = None;
        }
        return;
    }
    let want = (args.window, args.size.clone(), full.0, monitor.0.clone());
    // Re-applied when the choice or the monitors change: a chosen monitor's entity is only
    // known after the monitors are discovered, a frame or so after the start.
    if last.as_ref() == Some(&want) && !modes.is_changed() {
        return;
    }
    *last = Some(want);
    let Ok(mut w) = windows.single_mut() else { return };
    let selection = borderless_selection(&modes, &monitor);
    let mode = match (args.window, full.0) {
        (WindowChoice::Windowed | WindowChoice::Test, _) => WindowMode::Windowed,
        (WindowChoice::Borderless, None) => WindowMode::BorderlessFullscreen(selection),
        (WindowChoice::Borderless, Some(s)) => match modes.mode_of(s) {
            Some(m) => WindowMode::Fullscreen(selection, VideoModeSelection::Specific(m)),
            None => {
                // Not known yet (or not the monitor's): borderless until it is.
                if !modes.modes.is_empty() {
                    warn!("window: the monitor has no video mode {}; borderless full screen instead", size_text(s));
                }
                WindowMode::BorderlessFullscreen(selection)
            }
        },
        // Exclusive full screen: the display's own video mode unless the resolution row
        // chose one. This is the path that gives the panel's full 3024x1964 when macOS's
        // borderless window is held to the desktop's visible frame.
        (WindowChoice::Fullscreen, None) => WindowMode::Fullscreen(selection, VideoModeSelection::Current),
        (WindowChoice::Fullscreen, Some(s)) => match modes.mode_of(s) {
            Some(m) => WindowMode::Fullscreen(selection, VideoModeSelection::Specific(m)),
            None => {
                if !modes.modes.is_empty() {
                    warn!("window: the monitor has no video mode {}; its own mode in exclusive full screen", size_text(s));
                }
                WindowMode::Fullscreen(selection, VideoModeSelection::Current)
            }
        },
    };
    if w.mode != mode {
        // Moving full screen to a different display: the compositor ignores a full-screen
        // request to another output while already full screen [observed: #1641], so bounce
        // through windowed (one frame) and re-enter on the next. Only when the chosen
        // display is a specific monitor other than the one the window is already on.
        let target = match selection {
            MonitorSelection::Entity(e) => Some(e),
            _ => None,
        };
        let moving = target.is_some() && modes.current != target
            && matches!(w.mode, WindowMode::BorderlessFullscreen(_) | WindowMode::Fullscreen(..))
            && matches!(mode, WindowMode::BorderlessFullscreen(_) | WindowMode::Fullscreen(..));
        if moving {
            w.mode = WindowMode::Windowed;
            state.bounce = Some(mode);
        } else {
            w.mode = mode;
        }
    }
    // The measuring window: undecorated at (0,0), never key, so it can hold an exact
    // 3024x1964 content surface without a display-mode change or a Space switch.
    if args.window == WindowChoice::Test {
        if w.decorations {
            w.decorations = false;
        }
        if w.resizable {
            w.resizable = false;
        }
        if w.position != WindowPosition::At(IVec2::ZERO) {
            w.position = WindowPosition::At(IVec2::ZERO);
        }
    }
    // A window of --size (leaving full screen keeps no size of its own [observed:
    // 800x600]). main checked --size at the start.
    if let (WindowMode::Windowed, Some(s)) = (mode, parse_size(&args.size)) {
        if w.resolution.physical_size() != s {
            w.resolution.set_physical_resolution(s.x, s.y);
        }
    }
}

/// Full screen draws the monitor's physical pixels 1:1: the window's scale factor is the
/// monitor's backing scale (not the windowed mode's 1, which keeps --size exact) and its
/// physical size the monitor's. Without this, macOS's full-screen window is its *logical*
/// (point) size and the game draws half the panel's pixels (1512x917 on a 3024x1964 panel).
fn fit_fullscreen(args: Res<Args>, modes: Res<MonitorModes>, mut windows: Query<&mut Window, With<PrimaryWindow>>) {
    let Ok(mut w) = windows.single_mut() else { return };
    let want_scale = if args.window == WindowChoice::Windowed { 1.0 } else { modes.scale_factor.max(1.0) };
    if w.resolution.scale_factor_override() != Some(want_scale) {
        w.resolution.set_scale_factor_override(Some(want_scale));
    }
    if args.window != WindowChoice::Windowed {
        if let Some(desktop) = modes.desktop {
            if w.resolution.physical_size() != desktop {
                w.resolution.set_physical_resolution(desktop.x, desktop.y);
            }
        }
    }
}

/// Put every camera that draws to the primary window into the letterbox rectangle (or back
/// to the whole drawable), and make the bars black. Runs after [`apply_display`], so a mode
/// change and its viewport land on the same frame; a window's physical size settling a
/// frame later is caught by the next run.
fn apply_viewport(args: Res<Args>, windows: Query<(Entity, &Window), With<PrimaryWindow>>, mut cameras: Query<(&RenderTarget, &mut Camera)>, mut viewport: ResMut<RenderViewport>, mut warned: Local<Option<UVec2>>) {
    let Ok((primary, window)) = windows.single() else { return };
    let drawable = window.resolution.physical_size();
    let rect = render_size(&args).and_then(|s| {
        if s.x > drawable.x || s.y > drawable.y {
            if *warned != Some(s) {
                warn!("window: render size {} does not fit the {} drawable; full screen renders it 1:1", size_text(s), size_text(drawable));
                *warned = Some(s);
            }
            None
        } else {
            letterbox(s, drawable)
        }
    });
    if viewport.0 != rect {
        viewport.0 = rect;
    }
    for (target, mut camera) in &mut cameras {
        let Some(NormalizedRenderTarget::Window(window_ref)) = target.normalize(Some(primary)) else { continue };
        if window_ref.entity() != primary {
            continue;
        }
        let now = camera.viewport.as_ref().map(|v| ViewportRect { position: v.physical_position, size: v.physical_size });
        if now != rect {
            camera.viewport = rect.map(|r| Viewport { physical_position: r.position, physical_size: r.size, depth: 0.0..1.0 });
        }
        // The bars are the swapchain clear, which covers the whole drawable even though the
        // camera's viewport does not: black for the letterbox (the windowed view is fully
        // covered, so Default is invisible there).
        let black = matches!(camera.clear_color, ClearColorConfig::Custom(color) if color == Color::BLACK);
        if rect.is_some() && !black {
            camera.clear_color = ClearColorConfig::Custom(Color::BLACK);
        } else if rect.is_none() && black {
            camera.clear_color = ClearColorConfig::Default;
        }
    }
}

/// One line per drawable/render size: what full screen really draws. The mode's own line
/// (`window: borderless full screen`) stays as it was for the logs that read it.
fn log_drawable(args: Res<Args>, windows: Query<&Window, With<PrimaryWindow>>, viewport: Res<RenderViewport>, mut last: Local<Option<(WindowMode, UVec2, UVec2)>>) {
    let Ok(w) = windows.single() else { return };
    let drawable = w.resolution.physical_size();
    let render = viewport.0.map_or(drawable, |r| r.size);
    let now = (w.mode, drawable, render);
    if *last == Some(now) {
        return;
    }
    *last = Some(now);
    if args.window == WindowChoice::Test {
        info!("window: test window drawable {}, render {} (native), focused {}", size_text(drawable), size_text(render), w.focused);
    } else if let WindowMode::BorderlessFullscreen(_) | WindowMode::Fullscreen(..) = w.mode {
        let how = viewport.0.map_or_else(|| "native".to_string(), |r| format!("letterboxed at {},{}", r.position.x, r.position.y));
        info!("window: drawable {}, render {} ({how})", size_text(drawable), size_text(render));
    }
}

/// A screenshot saved at the render size: the camera's viewport rectangle (the letterbox)
/// when full screen renders smaller than the display, the whole window otherwise. Format:
/// 8-bit PNG, RGB.
pub fn save_to_disk_rendered(path: impl AsRef<Path>) -> impl FnMut(On<ScreenshotCaptured>, Res<RenderViewport>) {
    let path = path.as_ref().to_owned();
    move |ev: On<ScreenshotCaptured>, viewport: Res<RenderViewport>| save_rendered(&path, &ev.image, viewport.0)
}

fn save_rendered(path: &Path, img: &Image, viewport: Option<ViewportRect>) {
    use bevy::render::render_resource::TextureFormat;
    let bgra = match img.texture_descriptor.format {
        TextureFormat::Bgra8Unorm | TextureFormat::Bgra8UnormSrgb => true,
        TextureFormat::Rgba8Unorm | TextureFormat::Rgba8UnormSrgb => false,
        f => {
            error!("Screenshot not saved: the window's picture is {f:?}, not an 8-bit colour format");
            return;
        }
    };
    let Some(data) = img.data.as_deref() else {
        error!("Screenshot not saved: the window's picture has no pixels");
        return;
    };
    let (w, h) = (img.width(), img.height());
    let full = ViewportRect { position: UVec2::ZERO, size: UVec2::new(w, h) };
    let rect = viewport.filter(|r| r.position.x + r.size.x <= w && r.position.y + r.size.y <= h).unwrap_or(full);
    let (rw, rh) = (rect.size.x as usize, rect.size.y as usize);
    let (x0, y0) = (rect.position.x as usize, rect.position.y as usize);
    if data.len() < w as usize * h as usize * 4 {
        error!("Screenshot not saved: the window's picture is shorter than {w}x{h}");
        return;
    }
    let mut rgb = Vec::with_capacity(rw * rh * 3);
    for y in 0..rh {
        let row = (y0 + y) * w as usize;
        for x in 0..rw {
            let i = (row + x0 + x) * 4;
            let px = if bgra { [data[i + 2], data[i + 1], data[i]] } else { [data[i], data[i + 1], data[i + 2]] };
            rgb.extend_from_slice(&px);
        }
    }
    match write_png(path, rect.size.x, rect.size.y, &rgb) {
        Ok(()) => info!("Screenshot saved to {} ({}x{})", path.display(), rect.size.x, rect.size.y),
        Err(e) => error!("Screenshot not saved: {e}"),
    }
}

fn write_png(path: &Path, w: u32, h: u32, rgb: &[u8]) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(rgb).map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())
}

/// One line each time the primary window's mode changes (the first: the start's), and
/// each time a window takes the size asked (not each size while its frame is dragged).
fn log_mode(args: Res<Args>, windows: Query<&Window, (With<PrimaryWindow>, Changed<Window>)>, mut last: Local<Option<(WindowMode, UVec2)>>) {
    let Ok(w) = windows.single() else { return };
    let size = w.resolution.physical_size();
    let now = (w.mode, size);
    if *last == Some(now) || (last.is_some_and(|l| l.0 == w.mode) && (w.mode != WindowMode::Windowed || parse_size(&args.size) != Some(size))) {
        return;
    }
    *last = Some(now);
    match w.mode {
        WindowMode::Windowed => info!("window: windowed, {}x{}", w.resolution.width(), w.resolution.height()),
        WindowMode::BorderlessFullscreen(_) => info!("window: borderless full screen"),
        WindowMode::Fullscreen(_, VideoModeSelection::Specific(m)) => info!("window: exclusive full screen, {} at {:.0} Hz", size_text(m.physical_size), m.refresh_rate_millihertz as f32 / 1000.0),
        WindowMode::Fullscreen(..) => info!("window: exclusive full screen"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_and_write_as_wxh() {
        assert_eq!(parse_size(" 1600x900 "), Some(UVec2::new(1600, 900)));
        assert_eq!(parse_size("1600X900"), Some(UVec2::new(1600, 900)));
        assert_eq!(parse_size("100x100"), None);
        assert_eq!(parse_size("wide"), None);
        assert_eq!(size_text(UVec2::new(1280, 800)), "1280x800");
    }

    #[test]
    fn the_monitor_sizes_are_listed_smallest_first_once_each() {
        let mode = |x, y, hz| VideoMode { physical_size: UVec2::new(x, y), bit_depth: 32, refresh_rate_millihertz: hz };
        let m = MonitorModes { desktop: Some(UVec2::new(1920, 1080)), modes: vec![mode(1280, 720, 60000), mode(1920, 1080, 60000), mode(1920, 1080, 144000), mode(640, 400, 60000), mode(1600, 900, 60000)], ..default() };
        assert_eq!(m.sizes(), [UVec2::new(1280, 720), UVec2::new(1600, 900), UVec2::new(1920, 1080)]);
        assert_eq!(m.mode_of(UVec2::new(1920, 1080)).map(|m| m.refresh_rate_millihertz), Some(144000), "the highest refresh rate");
        assert_eq!(m.mode_of(UVec2::new(1024, 768)), None);
    }

    #[test]
    fn borderless_opens_on_the_chosen_display_else_the_first() {
        let e1 = Entity::from_raw_u32(1).unwrap();
        let e2 = Entity::from_raw_u32(2).unwrap();
        let info = |name: &str, e| MonitorInfo { name: name.to_string(), entity: e, size: UVec2::new(1920, 1080), position: IVec2::ZERO };
        let modes = MonitorModes { monitors: vec![info("DP-1", e1), info("HDMI-A-1", e2)], ..default() };
        // No choice: the first display.
        assert_eq!(borderless_selection(&modes, &MonitorChoice(None)), MonitorSelection::Entity(e1));
        // A chosen display that is attached: its entity.
        assert_eq!(borderless_selection(&modes, &MonitorChoice(Some("HDMI-A-1".into()))), MonitorSelection::Entity(e2));
        // A chosen display that is not attached now (unplugged): the first display.
        assert_eq!(borderless_selection(&modes, &MonitorChoice(Some("DP-2".into()))), MonitorSelection::Entity(e1));
        // No monitors known yet: the initial (primary) selection.
        assert_eq!(borderless_selection(&MonitorModes::default(), &MonitorChoice(None)), MonitorSelection::Primary);
    }

    #[test]
    fn the_monitor_list_picks_a_display_by_label() {
        let mut world = World::new();
        world.init_resource::<MonitorModes>();
        world.init_resource::<MonitorChoice>();
        world.resource_mut::<MonitorModes>().monitors = vec![MonitorInfo { name: "HDMI-A-1".to_string(), entity: Entity::from_raw_u32(1).unwrap(), size: UVec2::new(1920, 1080), position: IVec2::ZERO }];
        // The list shows each display's label, and the default (nothing saved) is the first.
        assert_eq!(monitor_names(&world), vec!["Display 1 (1920x1080)".to_string()]);
        assert_eq!(monitor_chosen(&world), "Display 1 (1920x1080)");
        // Pick it by label; a label that is not attached is refused.
        assert!(monitor_pick(&mut world, "Display 1 (1920x1080)"));
        assert_eq!(monitor_chosen(&world), "Display 1 (1920x1080)");
        assert!(!monitor_pick(&mut world, "Display 2 (2560x1440)"));
        // A saved display that is then unplugged reads as the first (the effective selection).
        world.resource_mut::<MonitorModes>().monitors.clear();
        assert_eq!(monitor_chosen(&world), "");
    }

    #[test]
    fn displays_are_ordered_left_to_right_then_top_to_bottom() {
        let m = |x, y| MonitorInfo { name: format!("({x},{y})"), entity: Entity::PLACEHOLDER, size: UVec2::ZERO, position: IVec2::new(x, y) };
        let ordered = ordered(vec![m(0, 100), m(-200, 0), m(0, 0), m(200, 0)]);
        let pos: Vec<IVec2> = ordered.iter().map(|m| m.position).collect();
        assert_eq!(pos, vec![IVec2::new(-200, 0), IVec2::new(0, 0), IVec2::new(0, 100), IVec2::new(200, 0)]);
    }

    #[test]
    fn a_smaller_render_is_centered() {
        assert_eq!(letterbox(UVec2::new(1600, 1000), UVec2::new(3024, 1964)), Some(ViewportRect { position: UVec2::new(712, 482), size: UVec2::new(1600, 1000) }));
        // Native 1:1 is no viewport at all (full-screen renders the drawable's pixels).
        assert_eq!(letterbox(UVec2::new(3024, 1964), UVec2::new(3024, 1964)), None);
        // A size that does not fit is refused (the caller draws 1:1 instead).
        assert_eq!(letterbox(UVec2::new(3200, 2000), UVec2::new(3024, 1964)), None);
    }

    #[test]
    fn borderless_renders_native_unless_a_size_is_asked_for() {
        use clap::Parser;
        let mut args = Args::try_parse_from(["nvforever"]).unwrap();
        args.window = WindowChoice::Borderless;
        assert_eq!(render_size(&args), None, "no --size: the display's own 1:1 size");
        args.size_given = true;
        args.size = "1600x1000".to_string();
        assert_eq!(render_size(&args), Some(UVec2::new(1600, 1000)), "an explicit --size is the letterboxed render");
        args.fullscreen_size = Some("1280x720".to_string());
        assert_eq!(render_size(&args), Some(UVec2::new(1280, 720)), "--fullscreen-size wins without changing the window");
        args.window = WindowChoice::Windowed;
        assert_eq!(render_size(&args), None, "a window draws all of its own size");
    }
}
