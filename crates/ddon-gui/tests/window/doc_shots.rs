//! Headless `wgpu` + `egui` screenshot generator for the user manual's 16 feature pages.
//!
//! Reads the real client folder from `DDON_CLIENT_DIR`, opens `Explorer` on a hardware graphics
//! adapter with an `Rgba8Unorm` offscreen render target, drives real GUI tabs and object picks,
//! and writes 1280×720 PNGs to `docs/images/features/`. Skips cleanly as `unavailable` when
//! `DDON_CLIENT_DIR` is not set.

use crate::common::{at_once, no_repaint};
use ddon_client::ClientBuild;
use ddon_client_fs::{ClientDirs, ClientFolder, FsSource};
use ddon_export::texture::encode_rgba_png;
use ddon_gui::client::Client;
use ddon_gui::objects::Kind;
use ddon_gui::state::{Opening, Translating};
use ddon_gui::ui::{Explorer, Pane};
use ddon_gui::ux::{Settings, ThemeMode};
use ddon_render::Shading;
use eframe::egui::accesskit::Role;
use eframe::egui::{self, RawInput, TexturesDelta, vec2};
use eframe::egui_wgpu::{
    RenderState, RendererOptions, ScreenDescriptor, WgpuConfiguration, WgpuSetup, wgpu,
};
use egui_kittest::kittest::Queryable;
use egui_kittest::{Harness, TestRenderer};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::{Arc, mpsc};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

const SHOT_WIDTH: u32 = 1280;
const SHOT_HEIGHT: u32 = 720;
const SHOT_SIZE: eframe::egui::Vec2 = vec2(1280.0, 720.0);

struct ThreadWaker(Thread);

impl Wake for ThreadWaker {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

fn block_on<F: Future>(future: F) -> F::Output {
    let waker = Waker::from(Arc::new(ThreadWaker(thread::current())));
    let mut context = Context::from_waker(&waker);
    let mut future = pin!(future);
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(output) => return output,
            Poll::Pending => thread::park(),
        }
    }
}

struct CaptureRenderer {
    state: RenderState,
}

impl TestRenderer for CaptureRenderer {
    fn handle_delta(&mut self, delta: &mut TexturesDelta) {
        let mut renderer = self.state.renderer.write();
        for (id, images) in delta.set.drain() {
            for image in images {
                renderer.update_texture(&self.state.device, &self.state.queue, id, &image);
            }
        }
        for id in delta.free.drain() {
            renderer.free_texture(&id);
        }
    }
}

fn build_render_state() -> Result<RenderState, String> {
    let mut setup = WgpuSetup::without_display_handle();
    if let WgpuSetup::CreateNew(create_new) = &mut setup {
        #[cfg(windows)]
        {
            create_new.instance_descriptor.backends = wgpu::Backends::DX12 | wgpu::Backends::VULKAN;
        }
        let base_descriptor = Arc::clone(&create_new.device_descriptor);
        create_new.device_descriptor = Arc::new(move |adapter| {
            let mut desc = base_descriptor(adapter);
            desc.required_features |= adapter.features() & wgpu::Features::TEXTURE_COMPRESSION_BC;
            desc.required_limits = adapter.limits();
            desc
        });
    }
    let config = WgpuConfiguration {
        wgpu_setup: setup,
        ..WgpuConfiguration::default()
    };
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    block_on(RenderState::create(
        &config,
        &instance,
        None,
        RendererOptions::PREDICTABLE,
    ))
    .map_err(|err| format!("create headless RenderState: {err}"))
}

fn build_client(dirs: &ClientDirs) -> Client {
    let version = dirs.version_list(|p| std::fs::read(p));
    let build = dirs
        .build(|p| std::fs::read(p), None)
        .unwrap_or(ClientBuild {
            platform: dirs.platform(),
            number: None,
        });
    Client {
        name: dirs.install().display().to_string(),
        source: Arc::new(FsSource::client(dirs)),
        build,
        version,
        cache: None,
        rom: Some(dirs.rom.display().to_string()),
    }
}

fn load_system_cjk_font(ctx: &egui::Context) {
    let candidates = [
        "C:\\Windows\\Fonts\\meiryo.ttc",
        "C:\\Windows\\Fonts\\YuGothM.ttc",
        "C:\\Windows\\Fonts\\msgothic.ttc",
    ];
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert(
                "cjk".to_owned(),
                Arc::new(egui::FontData::from_owned(bytes)),
            );
            for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                if let Some(list) = fonts.families.get_mut(&family) {
                    list.push("cjk".to_owned());
                }
            }
            ctx.set_fonts(fonts);
            break;
        }
    }
}

fn find_gmd_csv(dirs: &ClientDirs) -> Option<PathBuf> {
    let mut here = Some(dirs.install().clone());
    while let Some(dir) = here {
        let candidate = dir.join("gmd.csv");
        if candidate.is_file() {
            return Some(candidate);
        }
        here = dir.parent().map(Path::to_path_buf);
    }
    None
}

fn focus_pane(explorer: &mut Explorer, pane: Pane) {
    let dock = explorer.dock_mut();
    if let Some(loc) = dock.find_tab(&pane) {
        let _ = dock.set_active_tab(loc);
    }
}

fn find_entry_contains(explorer: &Explorer, needle: &str) -> Option<usize> {
    let lower = needle.to_ascii_lowercase();
    explorer
        .state
        .tree
        .entries
        .iter()
        .position(|entry| entry.slashed().to_ascii_lowercase().contains(&lower))
}

fn select_record(
    harness: &mut Harness<'static, Explorer>,
    needle: &str,
    pane: Pane,
) -> Result<(), String> {
    let idx = find_entry_contains(harness.state(), needle)
        .ok_or_else(|| format!("entry matching {needle:?} not found in tree"))?;
    harness.state_mut().state.reveal(idx);
    harness.state_mut().state.select(idx);
    harness.run_steps(6);
    focus_pane(harness.state_mut(), pane);
    harness.run_steps(6);
    Ok(())
}

fn choose_object(
    harness: &mut Harness<'static, Explorer>,
    kind: Kind,
    id: &str,
) -> Result<(), String> {
    harness.state_mut().state.jump_to(kind, id);
    harness.run_steps(6);
    if harness.state().state.game.chosen.is_none() {
        return Err(format!("object {kind:?} id={id:?} not resolved"));
    }
    Ok(())
}

fn advance_steps(
    harness: &mut Harness<'static, Explorer>,
    render_state: &RenderState,
    steps: usize,
    dt_secs: f32,
) {
    let ctx = harness.ctx.clone();
    for _ in 0..steps {
        let raw_input = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SHOT_SIZE)),
            predicted_dt: dt_secs,
            ..RawInput::default()
        };
        let mut output = ctx.run_ui(raw_input, |ui| {
            harness.state_mut().ui(ui);
        });
        let mut renderer = render_state.renderer.write();
        for (id, images) in output.textures_delta.set.drain() {
            for image in images {
                renderer.update_texture(&render_state.device, &render_state.queue, id, &image);
            }
        }
        for id in output.textures_delta.free.drain() {
            renderer.free_texture(&id);
        }
    }
}

fn create_offscreen_target(render_state: &RenderState) -> wgpu::Texture {
    render_state
        .device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("doc_shots_target"),
            size: wgpu::Extent3d {
                width: SHOT_WIDTH,
                height: SHOT_HEIGHT,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        })
}

fn readback_target_pixels(
    render_state: &RenderState,
    target: &wgpu::Texture,
    mut encoder: wgpu::CommandEncoder,
    user_buffers: Vec<wgpu::CommandBuffer>,
) -> Result<Vec<u8>, String> {
    let unpadded_bytes = SHOT_WIDTH * 4;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let bytes_per_row = unpadded_bytes.div_ceil(align) * align;
    let staging = render_state.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("doc_shots_readback"),
        size: u64::from(bytes_per_row) * u64::from(SHOT_HEIGHT),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: target,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &staging,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(bytes_per_row),
                rows_per_image: Some(SHOT_HEIGHT),
            },
        },
        wgpu::Extent3d {
            width: SHOT_WIDTH,
            height: SHOT_HEIGHT,
            depth_or_array_layers: 1,
        },
    );
    render_state.queue.submit(
        user_buffers
            .into_iter()
            .chain(std::iter::once(encoder.finish())),
    );
    let (tx, rx) = mpsc::channel();
    staging.map_async(wgpu::MapMode::Read, .., move |res| {
        let _ = tx.send(res);
    });
    render_state
        .device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|err| format!("poll failed: {err}"))?;
    rx.recv()
        .map_err(|err| format!("map recv failed: {err}"))?
        .map_err(|err| format!("map failed: {err}"))?;
    let mapped = staging
        .get_mapped_range(..)
        .map_err(|err| format!("get_mapped_range failed: {err}"))?;
    let mut pixels = Vec::with_capacity(usize::try_from(unpadded_bytes * SHOT_HEIGHT).unwrap_or(0));
    let row_stride = usize::try_from(bytes_per_row).unwrap_or(0);
    let row_len = usize::try_from(unpadded_bytes).unwrap_or(0);
    for row in 0..usize::try_from(SHOT_HEIGHT).unwrap_or(0) {
        let start = row * row_stride;
        pixels.extend_from_slice(&mapped[start..start + row_len]);
    }
    drop(mapped);
    staging.unmap();
    Ok(pixels)
}

fn capture_frame(
    harness: &mut Harness<'static, Explorer>,
    render_state: &RenderState,
    dest: &Path,
) -> Result<(), String> {
    harness.run_steps(6);
    let raw_input = RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SHOT_SIZE)),
        ..RawInput::default()
    };
    let ctx = harness.ctx.clone();
    let mut output = ctx.run_ui(raw_input, |ui| {
        harness.state_mut().ui(ui);
    });
    let mut renderer = render_state.renderer.write();
    for (id, images) in output.textures_delta.set.drain() {
        for image in images {
            renderer.update_texture(&render_state.device, &render_state.queue, id, &image);
        }
    }
    for id in output.textures_delta.free.drain() {
        renderer.free_texture(&id);
    }

    let screen = ScreenDescriptor {
        size_in_pixels: [SHOT_WIDTH, SHOT_HEIGHT],
        pixels_per_point: 1.0,
    };
    let primitives = harness.ctx.tessellate(output.shapes, 1.0);
    let mut encoder = render_state
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("doc_shots_encoder"),
        });
    let user_buffers = renderer.update_buffers(
        &render_state.device,
        &render_state.queue,
        &mut encoder,
        &primitives,
        &screen,
    );
    let target = create_offscreen_target(render_state);
    let target_view = target.create_view(&wgpu::TextureViewDescriptor::default());
    {
        let mut pass = encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("doc_shots_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                ..wgpu::RenderPassDescriptor::default()
            })
            .forget_lifetime();
        renderer.render(&mut pass, &primitives, &screen);
    }
    drop(renderer);

    let pixels = readback_target_pixels(render_state, &target, encoder, user_buffers)?;
    let png = encode_rgba_png(SHOT_WIDTH, SHOT_HEIGHT, pixels).map_err(|e| e.to_string())?;
    std::fs::write(dest, png).map_err(|err| format!("write {}: {err}", dest.display()))?;
    eprintln!("captured {}", dest.display());
    Ok(())
}

fn click_if_present(harness: &mut Harness<'static, Explorer>, label: &str) -> bool {
    if harness.query_by_label(label).is_some() {
        harness.get_by_label(label).click();
        harness.run_steps(6);
        true
    } else {
        false
    }
}

fn append_first_message(val: &mut serde_json::Value, suffix: &str) -> bool {
    match val {
        serde_json::Value::Object(map) => {
            if let Some(serde_json::Value::Array(items)) = map.get_mut("messages")
                && let Some(serde_json::Value::String(first)) = items.first_mut()
            {
                first.push_str(suffix);
                return true;
            }
            map.values_mut()
                .any(|child| append_first_message(child, suffix))
        }
        serde_json::Value::Array(items) => items
            .iter_mut()
            .any(|child| append_first_message(child, suffix)),
        _ => false,
    }
}

fn prepare_motion_shot(
    harness: &mut Harness<'static, Explorer>,
    render_state: &RenderState,
) -> Result<(), String> {
    focus_pane(harness.state_mut(), Pane::Tree);
    select_record(harness, "em010100_at.lmt", Pane::Model)?;
    if click_if_present(harness, "Bind .mod skeleton") {
        if let Some(input) = harness.query_all_by_role(Role::TextInput).last() {
            input.focus();
        }
        harness.run();
        if let Some(input) = harness.query_all_by_role(Role::TextInput).last() {
            input.type_text("em010100.mod");
        }
        harness.run_steps(4);
        let clicked = if let Some(node) = harness
            .query_all_by_label_contains("obj/em/em010100/model/em010100.mod")
            .next()
        {
            node.click();
            true
        } else {
            false
        };
        if clicked {
            harness.run_steps(8);
            let _ = click_if_present(harness, "Bind .mod skeleton");
        }
    }
    let _ = click_if_present(harness, "In-Place");
    let _ = click_if_present(harness, "Frame all");
    let _ = click_if_present(harness, "Play");
    advance_steps(harness, render_state, 10, 0.05);
    let _ = click_if_present(harness, "Pause");
    let _ = click_if_present(harness, "Frame all");
    Ok(())
}

fn prepare_modding_shot(harness: &mut Harness<'static, Explorer>) -> Result<(), String> {
    focus_pane(harness.state_mut(), Pane::Tree);
    select_record(harness, "item_info.gmd", Pane::Text)?;
    let state = &mut harness.state_mut().state;
    state.start_text_edit()?;
    if let Some(draft) = state.edits.draft.as_mut() {
        let mut value: serde_json::Value =
            serde_json::from_str(&draft.text).map_err(|err| format!("parse draft JSON: {err}"))?;
        if !append_first_message(&mut value, " [Edited]") {
            return Err("item_info.gmd missing messages[0]".to_owned());
        }
        draft.text = serde_json::to_string_pretty(&value)
            .map_err(|err| format!("serialize draft JSON: {err}"))?;
    }
    let _ = state
        .validate_draft()
        .ok_or_else(|| "draft did not validate".to_owned())?;
    state
        .apply_draft()
        .map_err(|err| format!("apply draft failed: {err:?}"))?;
    state.activity.open = true;
    focus_pane(harness.state_mut(), Pane::Changes);
    Ok(())
}

fn prepare_simple_shot(harness: &mut Harness<'static, Explorer>, slug: &str) -> Result<(), String> {
    focus_pane(harness.state_mut(), Pane::Tree);
    match slug {
        "archives-and-containers" => {
            harness.state_mut().state.open_folders.clear();
            select_record(
                harness,
                "obj/wp/wp300/wp300014/model/wp300014.mod",
                Pane::Hex,
            )?;
        }
        "documents-tables-and-text" => select_record(harness, "item_info.gmd", Pane::Table)?,
        "models-and-materials" => select_record(
            harness,
            "obj/wp/wp300/wp300014/model/wp300014.mod",
            Pane::Model,
        )?,
        "textures-and-icons" => select_record(
            harness,
            "obj/bd/bd110014/model/bd110014_bm.tex",
            Pane::Picture,
        )?,
        "fonts" => {
            harness.state_mut().state.view.glyph_boxes = true;
            select_record(harness, "ddo_font_jpn.gfd", Pane::Picture)?;
        }
        "collisions-and-navmeshes" => select_record(harness, "lb000_00_e00.sbc", Pane::Model)?,
        "sound-and-music" => select_record(harness, "bgm_lobby.stqr", Pane::Sound)?,
        "shaders" => {
            select_record(harness, "sc/dx9/launcher.spkg", Pane::Inspector)?;
            let _ = click_if_present(harness, "HLSL");
        }
        other => return Err(format!("unknown simple shot {other}")),
    }
    Ok(())
}

fn prepare_shot(
    harness: &mut Harness<'static, Explorer>,
    render_state: &RenderState,
    slug: &str,
) -> Result<(), String> {
    let state = &mut harness.state_mut().state;
    state.activity.open = false;
    state.edits.clear_all_untracked();
    state.look.shading = Shading::Shaded;

    match slug {
        "archives-and-containers"
        | "documents-tables-and-text"
        | "models-and-materials"
        | "textures-and-icons"
        | "fonts"
        | "collisions-and-navmeshes"
        | "sound-and-music"
        | "shaders" => prepare_simple_shot(harness, slug),
        "motions-and-cameras" => prepare_motion_shot(harness, render_state),
        "modding-and-editing" => prepare_modding_shot(harness),
        "stages-and-layouts" => {
            focus_pane(harness.state_mut(), Pane::Objects);
            choose_object(harness, Kind::Stage, "202")?;
            let _ = click_if_present(harness, "Show the stage in 3D");
            if let Some(node) = harness.query_by_label_contains("Load object layouts") {
                node.click();
                harness.run_steps(10);
            }
            focus_pane(harness.state_mut(), Pane::Model);
            Ok(())
        }
        "maps-and-markers" => {
            focus_pane(harness.state_mut(), Pane::Objects);
            choose_object(harness, Kind::Map, "lb000_m00")?;
            let _ = click_if_present(harness, "Show the map in 2D");
            focus_pane(harness.state_mut(), Pane::Picture);
            Ok(())
        }
        "npcs-enemies-and-items" => {
            focus_pane(harness.state_mut(), Pane::Objects);
            choose_object(harness, Kind::Npc, "7")?;
            let _ = click_if_present(harness, "Show NPC in 3D");
            focus_pane(harness.state_mut(), Pane::Model);
            Ok(())
        }
        "gui-screens" => {
            focus_pane(harness.state_mut(), Pane::Tree);
            select_record(harness, "ui/02_gpshop/gpshop02.gui", Pane::Picture)?;
            let _ = click_if_present(harness, "Fit");
            if harness
                .query_by_role_and_label(Role::CheckBox, "Widget boxes")
                .is_some()
            {
                harness
                    .get_by_role_and_label(Role::CheckBox, "Widget boxes")
                    .click();
                harness.run_steps(4);
            }
            Ok(())
        }
        "visual-effects" => {
            focus_pane(harness.state_mut(), Pane::Tree);
            select_record(harness, "l_cm001_70.efl", Pane::Model)?;
            let _ = click_if_present(harness, "Frame all");
            if let Some(orbit) = harness.state_mut().state.orbit.as_mut() {
                orbit.distance *= 0.35;
                orbit.pitch = 0.35;
            }
            let _ = click_if_present(harness, "Play");
            advance_steps(harness, render_state, 6, 0.05);
            let _ = click_if_present(harness, "Pause");
            Ok(())
        }
        "events-cutscenes-and-dialogue" => {
            focus_pane(harness.state_mut(), Pane::Tree);
            select_record(
                harness,
                "event/st0201/ev010/st0201ev010.sdl",
                Pane::Inspector,
            )?;
            let _ = click_if_present(harness, "Play");
            advance_steps(harness, render_state, 15, 0.1);
            let _ = click_if_present(harness, "Pause");
            Ok(())
        }
        other => Err(format!("unknown shot {other}")),
    }
}

fn capture_all(dirs: &ClientDirs) -> Result<(), String> {
    let render_state = build_render_state()?;
    let shared_render_state = render_state.clone();
    let settings = Settings {
        theme: ThemeMode::Dark,
        ..Settings::default()
    };
    let mut explorer = Explorer::with_settings(at_once(), no_repaint(), settings)?;
    explorer.attach_device(Some(&render_state));
    explorer.state.open(build_client(dirs));
    if let Some(csv) = find_gmd_csv(dirs)
        && let Ok(bytes) = std::fs::read(&csv)
    {
        let label = csv.display().to_string();
        explorer
            .state
            .opener()
            .translate(Translating::read(&label, &bytes));
    }

    let mut harness = Harness::builder()
        .with_size(SHOT_SIZE)
        .with_accessibility_check(false)
        .renderer(CaptureRenderer {
            state: shared_render_state,
        })
        .build_ui_state(|ui, app: &mut Explorer| app.ui(ui), explorer);
    load_system_cjk_font(&harness.ctx);
    harness.ctx.set_visuals(egui::Visuals::dark());
    harness.run_steps(8);

    if !matches!(harness.state().state.opening, Opening::Open(_)) {
        return Err("client did not finish opening".to_owned());
    }

    let out_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("docs")
        .join("images")
        .join("features");
    std::fs::create_dir_all(&out_dir).map_err(|err| err.to_string())?;

    let slugs = [
        "archives-and-containers",
        "documents-tables-and-text",
        "models-and-materials",
        "textures-and-icons",
        "fonts",
        "motions-and-cameras",
        "collisions-and-navmeshes",
        "stages-and-layouts",
        "maps-and-markers",
        "npcs-enemies-and-items",
        "sound-and-music",
        "gui-screens",
        "visual-effects",
        "events-cutscenes-and-dialogue",
        "shaders",
        "modding-and-editing",
    ];
    let mut failures = Vec::new();
    advance_steps(&mut harness, &render_state, 6, 0.016);
    for slug in slugs {
        let dest = out_dir.join(format!("{slug}.png"));
        if let Err(err) = prepare_shot(&mut harness, &render_state, slug)
            .and_then(|()| capture_frame(&mut harness, &render_state, &dest))
        {
            failures.push(format!("{slug}: {err}"));
        }
    }
    if !failures.is_empty() {
        return Err(format!("shot failures:\n{}", failures.join("\n")));
    }
    Ok(())
}

#[test]
#[ignore = "docs: capture feature screenshots from DDON_CLIENT_DIR"]
fn doc_shots() {
    let dirs = match ClientFolder::from_env() {
        ClientFolder::Available(dirs) => dirs,
        ClientFolder::Unavailable(why) => {
            eprintln!("unavailable: set DDON_CLIENT_DIR to capture doc screenshots ({why})");
            return;
        }
    };
    assert_eq!(capture_all(&dirs), Ok(()));
}
