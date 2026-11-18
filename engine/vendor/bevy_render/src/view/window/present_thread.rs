//! NVForever (2026-11-18): the normal path's presenter thread.
//!
//! A window with a [`PresentOnThread`] is drawn into a stand-in by `prepare_windows`
//! (`DeferredSwapchain`'s path, which frame generation built), and [`hand_to_presenter`] hands
//! each frame drawn to a thread of the window's own after `render_system` has submitted it.
//! That thread takes the next image from the surface (`SharedSurface::acquire`), copies the
//! stand-in into it and presents it (`SharedSurface::present`).
//!
//! Why: on macOS `prepare_windows` spends 3.9 ms of the render thread's 4.04 ms in
//! `-[CAMetalLayer nextDrawable]`, waiting for a drawable, and a present takes wgpu-core's
//! device-wide `command_indices` write lock, which excludes every submit in the process
//! [documented: `wgpu-core-30.0.1/src/present.rs` 344-353; observed: report 15 §1-§2]. Both
//! leave the render thread here without changing what is drawn or when it is shown: one image
//! is taken and one present issued per frame, in order, straight after the frame is submitted.
//!
//! The path is behaviour-preserving in the parts that matter:
//!
//! - The stand-in is a copy of the frame in the surface's own size and format, so the window
//!   shows exactly what Bevy would have drawn into the image (a 1:1, unfiltered full-screen
//!   copy; alpha is carried through unchanged).
//! - A frame's copy is submitted after the frame's own submit, so the GPU sees the frame before
//!   the copy; [`Presenter::send`] waits until the frame from [`STAND_INS`] - 1 frames back has
//!   had its copy submitted before handing over the next, so a stand-in is never drawn over
//!   while the thread may still read it.
//! - The surface is never configured here: like frame generation's presenter, an outdated or
//!   lost surface is marked (`SurfaceGuard::acquire`) and `create_surfaces` reconfigures it on
//!   the render thread under `SharedSurface::lock`. The lock also keeps a reconfigure from
//!   running while an image is held (wgpu allows one acquired image per surface).
//! - If the thread cannot start or ends (a panic), the window is handed back to Bevy's
//!   render-thread present for good and one line is logged, as frame generation does.
//!
//! `NVF_PRESENT_THREAD=0` keeps the render thread's present. Off on every platform but macOS
//! until the same path has been measured elsewhere.

use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use bevy_ecs::prelude::*;
use bevy_log::{debug, error};
use wgpu::TextureFormat;

use super::{
    DeferredSwapchain, ExtractedWindow, PresentOnThread, SharedSurface, SurfaceData, STAND_INS,
};
use crate::renderer::{RenderDevice, RenderQueue};
use crate::sync_world::RenderEntity;
use crate::Extract;

/// Whether windows are presented on a thread of their own (`NVF_PRESENT_THREAD=0` turns it off).
pub(super) fn enabled() -> bool {
    static ENABLED: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
        cfg!(target_os = "macos")
            && !std::env::var("NVF_PRESENT_THREAD").is_ok_and(|v| v.trim() == "0")
    });
    *ENABLED
}

/// Each window's presenter, by render-world window entity.
#[derive(Resource, Default)]
pub(super) struct SurfacePresenters {
    running: Vec<(Entity, Presenter)>,
    /// One line was logged for a thread that failed, however many follow.
    said_failed: bool,
}

impl Drop for SurfacePresenters {
    /// Each thread presents the frames it was handed, then ends, before the render world (and
    /// with it the device) is dropped.
    fn drop(&mut self) {
        self.running.clear();
    }
}

/// Marks the render world's windows that a thread of their own presents. Inserted once per
/// window on macOS when [`enabled`]; removed for good if the thread fails.
pub(super) fn extract_present_on_thread(
    mut commands: Commands,
    windows: Extract<Query<RenderEntity>>,
    present: Query<(), With<PresentOnThread>>,
) {
    if !enabled() {
        return;
    }
    for entity in &windows {
        if present.get(entity).is_err() {
            commands.entity(entity).insert(PresentOnThread::default());
        }
    }
}

/// Hands each window's frame to its presenter after `render_system` has submitted it (and any
/// screenshot's copy into the stand-in), and drops the presenters of windows that lost their
/// surface.
pub(super) fn hand_to_presenter(
    mut commands: Commands,
    mut presenters: ResMut<SurfacePresenters>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    windows: Query<(Entity, &PresentOnThread, Option<&DeferredSwapchain>, Option<&SurfaceData>), With<ExtractedWindow>>,
) {
    // A new device (render recovery): the presenters hold the old one, and the surfaces with it.
    if device.is_changed() {
        presenters.running.clear();
    }

    // A window that lost its surface (closed) ends its presenter, and with it the presenter's
    // hold on the surface and the window (`SharedSurface` keeps both alive).
    presenters.running.retain(|(window, _)| {
        windows.get(*window).is_ok_and(|(_, _, _, surface)| surface.is_some())
    });

    for (entity, present, deferred, surface) in &windows {
        if deferred.is_some() {
            continue;
        }
        let Some(surface) = surface else {
            continue;
        };
        // Only a stand-in drawn this frame: a window `prepare_windows` passed over (no camera
        // draws to it) has last frame's, which the presenter already has.
        let Some((_, stand_in)) = present.take_stand_in() else {
            continue;
        };
        let at = match presenters.running.iter().position(|(e, _)| *e == entity) {
            Some(at) => at,
            None => match Presenter::start(surface.shared(), device.wgpu_device().clone(), (**queue).clone()) {
                Ok(presenter) => {
                    presenters.running.push((entity, presenter));
                    presenters.running.len() - 1
                }
                Err(e) => {
                    presenter_failed(&mut commands, &mut presenters, entity, &format!("could not be started ({e})"));
                    continue;
                }
            },
        };
        let presenter = &mut presenters.running[at].1;
        if !presenter.running() {
            presenter_failed(&mut commands, &mut presenters, entity, "has stopped");
            continue;
        }
        match presenter.send((**stand_in).clone()) {
            Handed::Over => {}
            // The thread is held in the driver: the frame is not shown, as frame generation's
            // presenter leaves a frame out while it catches up.
            Handed::Behind => {}
            Handed::Ended => presenter_failed(&mut commands, &mut presenters, entity, "has stopped"),
        }
    }
}

/// A window's presenter thread could not start or has ended: its presenter is dropped (its
/// thread joined, at once as an ended one has finished) and the window is presented from the
/// render thread again from the next frame; one line says so, however many threads fail.
fn presenter_failed(commands: &mut Commands, presenters: &mut SurfacePresenters, window: Entity, why: &str) {
    presenters.running.retain(|(e, _)| *e != window);
    commands.entity(window).remove::<PresentOnThread>();
    if !std::mem::replace(&mut presenters.said_failed, true) {
        error!("present-on-a-thread: the presenter thread {why}; that window is presented from the render thread from now on, as with NVF_PRESENT_THREAD=0");
    }
}

/// What became of a frame given to [`Presenter::send`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Handed {
    /// The presenter has it.
    Over,
    /// The thread did not catch up within the wait (held in the driver); the frame is not shown.
    Behind,
    /// The thread has ended; the frame is not shown.
    Ended,
}

/// One frame's stand-in for the presenter to copy into the window's next image.
struct Job {
    index: u64,
    frame: wgpu::TextureView,
}

/// How long the render thread waits for the presenter to catch up before leaving a frame out.
/// Only reached when the presenter is more than [`STAND_INS`] - 1 frames behind; short, so a
/// thread stuck in the driver costs one frame, not the render thread's.
const CATCH_UP_WAIT: Duration = Duration::from_millis(10);

/// The copies submitted so far, by frame number: the stand-in of frame `n` may be drawn over
/// once frame `n`'s copy is queued (the copy was submitted before the draw that follows it).
#[derive(Default)]
struct Copied {
    index: Mutex<u64>,
    changed: Condvar,
}

impl Copied {
    fn set(&self, index: u64) {
        let mut copied = self.index.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if *copied < index {
            *copied = index;
        }
        self.changed.notify_all();
    }
}

/// One window's presenter thread.
struct Presenter {
    jobs: Option<mpsc::Sender<Job>>,
    thread: Option<JoinHandle<()>>,
    copied: Arc<Copied>,
    /// The number of the last frame handed over.
    sent: u64,
}

impl Presenter {
    /// The window's presenter, its thread started; the error when the thread could not be.
    fn start(surface: SharedSurface, device: wgpu::Device, queue: wgpu::Queue) -> std::io::Result<Self> {
        let copied = Arc::new(Copied::default());
        let (jobs, received) = mpsc::channel();
        let thread_copied = copied.clone();
        let thread = std::thread::Builder::new()
            .name("nvf-present".into())
            .spawn(move || run(&received, &surface, &device, &queue, &thread_copied))?;
        debug!("present-on-a-thread: presenting the window on a thread of its own");
        Ok(Self { jobs: Some(jobs), thread: Some(thread), copied, sent: 0 })
    }

    /// Whether its thread is still there to present: it has not ended (a panic, as nothing else
    /// ends it while it is handed frames).
    fn running(&self) -> bool {
        self.thread.as_ref().is_some_and(|t| !t.is_finished())
    }

    /// Hand over this frame's stand-in. Waits (at most [`CATCH_UP_WAIT`]) while the presenter
    /// is [`STAND_INS`] - 1 frames behind, so the stand-in it is handed is not the one whose
    /// copy is still outstanding.
    fn send(&mut self, frame: wgpu::TextureView) -> Handed {
        let index = self.sent + 1;
        let needed = index.saturating_sub(STAND_INS as u64 - 1);
        let started = Instant::now();
        let deadline = started + CATCH_UP_WAIT;
        let mut copied = self.copied.index.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        while *copied < needed {
            if !self.running() {
                return Handed::Ended;
            }
            let Some(left) = deadline.checked_duration_since(Instant::now()) else {
                return Handed::Behind;
            };
            copied = self
                .copied
                .changed
                .wait_timeout(copied, left.min(Duration::from_millis(2)))
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .0;
        }
        drop(copied);
        let Some(jobs) = &self.jobs else {
            return Handed::Ended;
        };
        if jobs.send(Job { index, frame }).is_err() {
            return Handed::Ended;
        }
        self.sent = index;
        Handed::Over
    }
}

impl Drop for Presenter {
    /// The frames handed over are presented, then the thread ends, before the window is Bevy's
    /// again.
    fn drop(&mut self) {
        self.jobs.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run(received: &mpsc::Receiver<Job>, surface: &SharedSurface, device: &wgpu::Device, queue: &wgpu::Queue, copied: &Copied) {
    let mut blit = Blit::default();
    while let Ok(job) = received.recv() {
        // The thread's own work, for a trace: the acquire wait that used to be in
        // `prepare_windows` is here now.
        #[cfg(feature = "trace")]
        let _span = bevy_log::info_span!("present_on_thread").entered();
        // One image at a time: the lock is what keeps `create_surfaces` from reconfiguring the
        // surface while an image is held (wgpu allows one per surface).
        let guard = surface.lock();
        let (_, view_format) = guard.formats();
        if let Some(image) = guard.acquire() {
            let target = image.texture.create_view(&wgpu::TextureViewDescriptor {
                format: Some(view_format),
                ..Default::default()
            });
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("present_on_thread_copy"),
            });
            blit.draw(device, &mut encoder, &job.frame, &target, view_format, "present_on_thread_copy");
            queue.submit([encoder.finish()]);
            // Queued before the present, which may hold in the driver: the stand-in can be drawn
            // over as soon as its copy is ahead of that draw in the queue.
            copied.set(job.index);
            guard.present(queue, image);
        } else {
            // Occluded, a timeout, lost or outdated (`SurfaceGuard::acquire` marks the surface
            // for `create_surfaces`): the frame is not shown.
            copied.set(job.index);
        }
    }
}

/// A full-screen, unfiltered copy of a texture into a window's image, per window format.
#[derive(Default)]
struct Blit {
    pipelines: Vec<(TextureFormat, wgpu::RenderPipeline)>,
    layout: Option<wgpu::BindGroupLayout>,
    sampler: Option<wgpu::Sampler>,
}

const BLIT: &str = "
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var nearest: sampler;
struct Out { @builtin(position) position: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vertex(@builtin(vertex_index) i: u32) -> Out {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return Out(vec4<f32>(uv * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), 0.0, 1.0), uv);
}
@fragment fn fragment(in: Out) -> @location(0) vec4<f32> {
    // All four channels: a window with alpha is shown as drawn.
    return textureSample(source, nearest, in.uv);
}
";

impl Blit {
    /// Draw `source` over the whole of `target` (a view in `format`).
    fn draw(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, source: &wgpu::TextureView, target: &wgpu::TextureView, format: TextureFormat, label: &str) {
        let layout = self
            .layout
            .get_or_insert_with(|| {
                let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty, count: None };
                device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("present_on_thread_copy"),
                    entries: &[
                        // Unfiltered and sampling type `Float` without filtering: valid for every
                        // surface format, filterable or not.
                        entry(0, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }),
                        entry(1, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering)),
                    ],
                })
            })
            .clone();
        if !self.pipelines.iter().any(|(f, _)| *f == format) {
            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("present_on_thread_copy"), source: wgpu::ShaderSource::Wgsl(BLIT.into()) });
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("present_on_thread_copy"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
            let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("present_on_thread_copy"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState { module: &shader, entry_point: Some("vertex"), compilation_options: Default::default(), buffers: &[] },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fragment"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            });
            self.pipelines.push((format, pipeline));
        }
        let sampler = self.sampler.get_or_insert_with(|| device.create_sampler(&wgpu::SamplerDescriptor { label: Some("present_on_thread_copy"), ..Default::default() })).clone();
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("present_on_thread_copy"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(source) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        });
        let pipeline = &self.pipelines.iter().find(|(f, _)| *f == format).unwrap().1;
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(label),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}
