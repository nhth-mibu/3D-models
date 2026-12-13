//! Sculta Viewer: a small desktop playground for Sculta scripts.
//!
//! Edit a `.sculta` script, press Run (Ctrl/Cmd+Enter), look at the model in
//! smooth, flat or wireframe shading, and export it.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod presets;
mod render;

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::sync::Arc;

use iced::widget::{
    button, column, container, image, mouse_area, pick_list, responsive, row, scrollable, text,
    text_editor, Space,
};
use iced::{event, keyboard, mouse, Element, Event, Font, Length, Point, Size, Subscription, Task, Theme};
use sculta_core::{Observation, Scene};

use render::{Camera, Shading, ViewMesh};

fn main() -> iced::Result {
    iced::application(App::boot, App::update, App::view)
        .title(App::title)
        .subscription(App::subscription)
        .theme(App::theme)
        .window_size(Size::new(1280.0, 800.0))
        .run()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    Step,
    ThreeMf,
    Stl,
    Obj,
    Glb,
}

impl Format {
    const ALL: [Format; 5] = [Format::Step, Format::ThreeMf, Format::Stl, Format::Obj, Format::Glb];
    fn ext(self) -> &'static str {
        match self {
            Format::Step => "step",
            Format::ThreeMf => "3mf",
            Format::Stl => "stl",
            Format::Obj => "obj",
            Format::Glb => "glb",
        }
    }
}

impl std::fmt::Display for Format {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Export .{}", self.ext())
    }
}

/// Result of one Run, produced off the UI thread.
struct RunOutput {
    scene: Arc<Scene>,
    obs: Observation,
    mesh: Option<ViewMesh>,
}

#[derive(Debug, Clone)]
enum Message {
    Edit(text_editor::Action),
    Run,
    Ran(Result<Arc<RunOutput>, String>),
    Preset(presets::Preset),
    Shading(Shading),
    Open,
    Opened(Option<(PathBuf, String)>),
    Dropped(PathBuf),
    Save,
    SaveAs,
    Saved(Result<Option<PathBuf>, String>),
    Export(Format),
    Exported(Result<Option<String>, String>),
    DragStart(mouse::Button),
    DragEnd,
    CursorMoved(Point),
    Scrolled(mouse::ScrollDelta),
    ResetView,
    Modifiers(keyboard::Modifiers),
}

impl std::fmt::Debug for RunOutput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RunOutput")
    }
}

#[derive(PartialEq, Clone, Copy)]
struct FrameKey {
    w: u32,
    h: u32,
    cam: Camera,
    shading: Shading,
    generation: u64,
}

struct App {
    editor: text_editor::Content,
    path: Option<PathBuf>,
    dirty: bool,
    running: bool,
    scene: Option<Arc<Scene>>,
    mesh: Option<Arc<ViewMesh>>,
    generation: u64,
    log: Vec<(bool, String)>, // (is_error, line)
    parts: Vec<String>,
    shading: Shading,
    camera: Camera,
    drag: Option<(mouse::Button, Option<Point>)>,
    modifiers: keyboard::Modifiers,
    view_size: Cell<Size>,
    frame: RefCell<Option<(FrameKey, image::Handle)>>,
    preset: Option<presets::Preset>,
}

impl App {
    fn boot() -> (Self, Task<Message>) {
        let (path, src, preset) = match std::env::args_os().nth(1).map(PathBuf::from) {
            Some(p) => match std::fs::read_to_string(&p) {
                Ok(s) => (Some(p), s, None),
                Err(_) => (None, presets::ALL[0].source.to_string(), Some(presets::ALL[0])),
            },
            None => (None, presets::ALL[0].source.to_string(), Some(presets::ALL[0])),
        };
        let app = Self {
            editor: text_editor::Content::with_text(&src),
            path,
            dirty: false,
            running: false,
            scene: None,
            mesh: None,
            generation: 0,
            log: vec![],
            parts: vec![],
            shading: Shading::Smooth,
            camera: Camera {
                yaw: 0.0,
                pitch: 0.4,
                distance: 1.0,
                target: [0.0; 3],
            },
            drag: None,
            modifiers: keyboard::Modifiers::default(),
            view_size: Cell::new(Size::new(800.0, 600.0)),
            frame: RefCell::new(None),
            preset,
        };
        (app, Task::done(Message::Run))
    }

    fn title(&self) -> String {
        let name = match (&self.path, self.preset) {
            (Some(p), _) => p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            (None, Some(p)) => format!("{} (preset)", p.name),
            _ => "untitled".into(),
        };
        format!("{}{} · Sculta Viewer", if self.dirty { "• " } else { "" }, name)
    }

    fn theme(&self) -> Theme {
        Theme::TokyoNight
    }

    fn subscription(&self) -> Subscription<Message> {
        event::listen_with(|event, _status, _window| match event {
            Event::Keyboard(keyboard::Event::ModifiersChanged(m)) => Some(Message::Modifiers(m)),
            Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. })
                if modifiers.command() =>
            {
                match key.as_ref() {
                    keyboard::Key::Character("o") => Some(Message::Open),
                    keyboard::Key::Character("s") if modifiers.shift() => Some(Message::SaveAs),
                    keyboard::Key::Character("s") => Some(Message::Save),
                    keyboard::Key::Named(keyboard::key::Named::Enter) => Some(Message::Run),
                    _ => None,
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(_)) => Some(Message::DragEnd),
            Event::Window(iced::window::Event::FileDropped(path)) => Some(Message::Dropped(path)),
            _ => None,
        })
    }

    fn log_info(&mut self, s: impl Into<String>) {
        self.log.push((false, s.into()));
    }
    fn log_err(&mut self, s: impl Into<String>) {
        self.log.push((true, s.into()));
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Edit(action) => {
                if action.is_edit() {
                    self.dirty = true;
                }
                self.editor.perform(action);
            }
            Message::Run => {
                if self.running {
                    return Task::none();
                }
                self.running = true;
                let src = self.editor.text();
                let root = self.path.as_ref().and_then(|p| p.parent().map(PathBuf::from));
                return Task::perform(async move { run_script(src, root) }, Message::Ran);
            }
            Message::Ran(res) => {
                self.running = false;
                self.log.clear();
                match res {
                    Ok(out) => {
                        let out = Arc::try_unwrap(out).unwrap_or_else(|a| RunOutput {
                            scene: Arc::clone(&a.scene),
                            obs: a.obs.clone(),
                            mesh: None,
                        });
                        let obs = out.obs;
                        self.log_info(format!("Ran in {:.0} ms", obs.elapsed_ms));
                        if !obs.text.trim().is_empty() {
                            for l in obs.text.lines() {
                                self.log.push((!obs.ok, l.to_string()));
                            }
                        }
                        for wmsg in &obs.warnings {
                            self.log_err(format!("warning: {wmsg}"));
                        }
                        self.parts = obs
                            .parts
                            .iter()
                            .map(|(name, inv)| {
                                format!(
                                    "{name}: {} × {} × {}, {} tris{}",
                                    num(inv.size[0]),
                                    num(inv.size[1]),
                                    num(inv.size[2]),
                                    inv.tris,
                                    if inv.watertight { ", watertight" } else { ", NOT watertight" }
                                )
                            })
                            .collect();
                        let first = self.mesh.is_none();
                        self.mesh = out.mesh.map(Arc::new);
                        self.scene = Some(out.scene);
                        self.generation += 1;
                        if let Some(m) = &self.mesh {
                            if first || self.camera.distance <= 0.0 {
                                self.camera = Camera::fit(m);
                            }
                        }
                    }
                    Err(e) => {
                        for l in e.lines() {
                            self.log_err(l.to_string());
                        }
                    }
                }
            }
            Message::Preset(p) => {
                self.editor = text_editor::Content::with_text(p.source);
                self.path = None;
                self.preset = Some(p);
                self.dirty = false;
                self.mesh = None; // refit camera on next run
                return Task::done(Message::Run);
            }
            Message::Shading(s) => self.shading = s,
            Message::Open => {
                return Task::perform(
                    async {
                        let f = rfd::AsyncFileDialog::new()
                            .add_filter("Sculta script", &["sculta", "txt"])
                            .add_filter("All files", &["*"])
                            .pick_file()
                            .await?;
                        let path = f.path().to_path_buf();
                        let text = std::fs::read_to_string(&path).ok()?;
                        Some((path, text))
                    },
                    Message::Opened,
                );
            }
            Message::Opened(Some((path, text))) => {
                self.editor = text_editor::Content::with_text(&text);
                self.path = Some(path);
                self.preset = None;
                self.dirty = false;
                self.mesh = None;
                return Task::done(Message::Run);
            }
            Message::Opened(None) => {}
            Message::Dropped(path) => match std::fs::read_to_string(&path) {
                Ok(text) => return Task::done(Message::Opened(Some((path, text)))),
                Err(e) => self.log_err(format!("Could not open {}: {e}", path.display())),
            },
            Message::Save => match self.path.clone() {
                Some(path) => {
                    let text = self.editor.text();
                    return Task::perform(
                        async move {
                            std::fs::write(&path, text)
                                .map(|_| Some(path))
                                .map_err(|e| e.to_string())
                        },
                        Message::Saved,
                    );
                }
                None => return Task::done(Message::SaveAs),
            },
            Message::SaveAs => {
                let text = self.editor.text();
                let name = self
                    .preset
                    .map(|p| format!("{}.sculta", p.file_stem))
                    .unwrap_or_else(|| "model.sculta".into());
                return Task::perform(
                    async move {
                        let Some(f) = rfd::AsyncFileDialog::new()
                            .add_filter("Sculta script", &["sculta"])
                            .set_file_name(name)
                            .save_file()
                            .await
                        else {
                            return Ok(None);
                        };
                        let path = f.path().to_path_buf();
                        std::fs::write(&path, text).map_err(|e| e.to_string())?;
                        Ok(Some(path))
                    },
                    Message::Saved,
                );
            }
            Message::Saved(Ok(Some(path))) => {
                self.log_info(format!("Saved {}", path.display()));
                self.path = Some(path);
                self.preset = None;
                self.dirty = false;
            }
            Message::Saved(Ok(None)) => {}
            Message::Saved(Err(e)) => self.log_err(format!("Save failed: {e}")),
            Message::Export(fmt) => {
                let Some(scene) = self.scene.clone() else {
                    self.log_err("Run the script before exporting.");
                    return Task::none();
                };
                let stem = self
                    .path
                    .as_ref()
                    .and_then(|p| p.file_stem())
                    .map(|s| s.to_string_lossy().into_owned())
                    .or_else(|| self.preset.map(|p| p.file_stem.to_string()))
                    .unwrap_or_else(|| "model".into());
                let dir = self.path.as_ref().and_then(|p| p.parent().map(PathBuf::from));
                return Task::perform(
                    async move {
                        let bytes = scene.export_scene_bytes(fmt.ext()).map_err(|e| e.to_string())?;
                        let mut dlg = rfd::AsyncFileDialog::new()
                            .add_filter(fmt.ext().to_uppercase(), &[fmt.ext()])
                            .set_file_name(format!("{stem}.{}", fmt.ext()));
                        if let Some(d) = dir {
                            dlg = dlg.set_directory(d);
                        }
                        let Some(f) = dlg.save_file().await else {
                            return Ok(None);
                        };
                        std::fs::write(f.path(), &bytes).map_err(|e| e.to_string())?;
                        Ok(Some(format!("Exported {} ({} KB)", f.path().display(), bytes.len() / 1024)))
                    },
                    Message::Exported,
                );
            }
            Message::Exported(Ok(Some(m))) => self.log_info(m),
            Message::Exported(Ok(None)) => {}
            Message::Exported(Err(e)) => self.log_err(format!("Export failed: {e}")),
            Message::DragStart(b) => self.drag = Some((b, None)),
            Message::DragEnd => self.drag = None,
            Message::CursorMoved(p) => {
                if let Some((button, last)) = &mut self.drag {
                    if let Some(l) = *last {
                        let (dx, dy) = (p.x - l.x, p.y - l.y);
                        let pan = *button != mouse::Button::Left || self.modifiers.shift();
                        if pan {
                            self.camera.pan(dx, dy, self.view_size.get().height);
                        } else {
                            self.camera.orbit(dx, dy);
                        }
                    }
                    *last = Some(p);
                }
            }
            Message::Scrolled(delta) => {
                let steps = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => y,
                    mouse::ScrollDelta::Pixels { y, .. } => y / 40.0,
                };
                self.camera.zoom(steps);
            }
            Message::ResetView => {
                if let Some(m) = &self.mesh {
                    self.camera = Camera::fit(m);
                }
            }
            Message::Modifiers(m) => self.modifiers = m,
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let toolbar = row![
            button("Open").on_press(Message::Open),
            button("Save").on_press(Message::Save),
            button("Save as").on_press(Message::SaveAs),
            pick_list(&presets::ALL[..], self.preset, Message::Preset).placeholder("Presets"),
            Space::new().width(Length::Fill),
            pick_list(&Shading::ALL[..], Some(self.shading), Message::Shading),
            pick_list(&Format::ALL[..], None::<Format>, Message::Export).placeholder("Export"),
            button(if self.running { "Running…" } else { "▶ Run" })
                .on_press_maybe((!self.running).then_some(Message::Run))
                .style(button::success),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center);

        let editor = text_editor(&self.editor)
            .on_action(Message::Edit)
            .font(Font::MONOSPACE)
            .size(13)
            .height(Length::Fill)
            .highlight("py", iced::highlighter::Theme::Base16Ocean);

        let log = scrollable(
            column(self.log.iter().map(|(err, l)| {
                let t = text(l.clone()).size(12).font(Font::MONOSPACE);
                if *err {
                    t.style(text::danger).into()
                } else {
                    t.into()
                }
            }))
            .spacing(2),
        )
        .height(Length::Fixed(140.0))
        .width(Length::Fill);

        let left = column![editor, container(log).padding(6).style(container::bordered_box)]
            .spacing(8)
            .width(Length::FillPortion(2));

        let viewport = responsive(move |size| self.viewport(size));
        let viewport = mouse_area(viewport)
            .on_press(Message::DragStart(mouse::Button::Left))
            .on_right_press(Message::DragStart(mouse::Button::Right))
            .on_middle_press(Message::DragStart(mouse::Button::Middle))
            .on_move(Message::CursorMoved)
            .on_scroll(Message::Scrolled)
            .on_double_click(Message::ResetView)
            .interaction(if self.drag.is_some() {
                mouse::Interaction::Grabbing
            } else {
                mouse::Interaction::Grab
            });

        let stats = column(self.parts.iter().map(|p| text(p.clone()).size(12).into()))
            .push(
                text("Drag: orbit · Shift/right-drag: pan · Scroll: zoom · Double-click: reset")
                    .size(11)
                    .style(text::secondary),
            )
            .spacing(2);

        let right = column![
            container(viewport)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(container::bordered_box),
            stats
        ]
        .spacing(6)
        .width(Length::FillPortion(3));

        column![toolbar, row![left, right].spacing(10).height(Length::Fill)]
            .spacing(10)
            .padding(10)
            .into()
    }

    fn viewport(&self, size: Size) -> Element<'_, Message> {
        self.view_size.set(size);
        // Supersample when still for crisp edges (and native Retina pixels);
        // drop to 1x while dragging to stay responsive.
        let ss = if self.drag.is_some() { 1.0 } else { 2.0 };
        let key = FrameKey {
            w: (size.width * ss).max(1.0) as u32,
            h: (size.height * ss).max(1.0) as u32,
            cam: self.camera,
            shading: self.shading,
            generation: self.generation,
        };
        let mut frame = self.frame.borrow_mut();
        let handle = match &*frame {
            Some((k, h)) if *k == key => h.clone(),
            _ => {
                let px = render::render(self.mesh.as_deref(), &self.camera, self.shading, key.w, key.h);
                let h = image::Handle::from_rgba(key.w, key.h, px);
                *frame = Some((key, h.clone()));
                h
            }
        };
        image(handle)
            .width(Length::Fill)
            .height(Length::Fill)
            .content_fit(iced::ContentFit::Fill)
            .filter_method(image::FilterMethod::Linear)
            .into()
    }
}

/// Short number for the stats line: 4 significant digits, no trailing zeros.
fn num(v: f64) -> String {
    if v == 0.0 || !v.is_finite() {
        return format!("{v}");
    }
    let digits = (3 - v.abs().log10().floor() as i32).max(0) as usize;
    let s = format!("{v:.digits$}");
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    }
}

fn run_script(src: String, root: Option<PathBuf>) -> Result<Arc<RunOutput>, String> {
    let mut scene = Scene::new();
    scene.fs_import_root = root;
    let obs = sculta_lang::eval_script(&mut scene, sculta_lang::Dialect::Pipe, &src)?;
    let mesh = scene
        .merged_scene_mesh()
        .ok()
        .and_then(|m| ViewMesh::from_mesh(&m));
    Ok(Arc::new(RunOutput {
        scene: Arc::new(scene),
        obs,
        mesh,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every preset must run and produce a drawable mesh. Set
    /// `SCULTA_VIEWER_SNAPSHOTS=dir` to also write PPM previews.
    #[test]
    fn presets_run_and_render() {
        let out_dir = std::env::var("SCULTA_VIEWER_SNAPSHOTS").ok();
        for p in &presets::ALL {
            let out = run_script(p.source.to_string(), None)
                .unwrap_or_else(|e| panic!("preset {} failed: {e}", p.name));
            let mesh = out.mesh.as_ref().unwrap_or_else(|| panic!("preset {} has no mesh", p.name));
            let cam = Camera::fit(mesh);
            for s in Shading::ALL {
                let (w, h) = (480u32, 360u32);
                let px = render::render(Some(mesh), &cam, s, w, h);
                if let Some(dir) = &out_dir {
                    let mut ppm = format!("P6 {w} {h} 255\n").into_bytes();
                    for c in px.chunks(4) {
                        ppm.extend_from_slice(&c[..3]);
                    }
                    let path = format!("{dir}/{}-{s}.ppm", p.file_stem);
                    std::fs::write(path, ppm).expect("write snapshot");
                }
            }
            for f in Format::ALL {
                let bytes = out.scene.export_scene_bytes(f.ext());
                assert!(bytes.is_ok(), "preset {} export {} failed: {:?}", p.name, f.ext(), bytes.err());
            }
        }
    }
}
