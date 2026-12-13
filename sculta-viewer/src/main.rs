//! Sculta Viewer: a small desktop playground for Sculta scripts.
//!
//! Edit a `.sculta` script, press Run (Ctrl/Cmd+Enter), look at the model in
//! smooth, flat or wireframe shading, and export it.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod gpu;
mod presets;
mod render;

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use iced::widget::{
    button, checkbox, column, container, mouse_area, pane_grid, pick_list, row, scrollable, text,
    text_editor, Space,
};
use iced::{
    event, keyboard, mouse, window, Element, Event, Font, Length, Point, Size, Subscription, Task,
    Theme,
};
use sculta_core::{Observation, Scene};

use render::{Camera, RenderBuffers, Shading, ViewMesh};

const SCROLL_SETTLE_DELAY: Duration = Duration::from_millis(160);
const DEFAULT_EDITOR_FONT_SIZE: f32 = 15.0;
const MIN_EDITOR_FONT_SIZE: f32 = 10.0;
const MAX_EDITOR_FONT_SIZE: f32 = 32.0;
const EDITOR_FONT_STEP: f32 = 1.0;
const DEFAULT_SPLIT_RATIO: f32 = 0.42;
const MIN_SPLIT_RATIO: f32 = 0.15;
const MAX_SPLIT_RATIO: f32 = 0.85;

fn main() -> iced::Result {
    iced::application(App::boot, App::update, App::view)
        .title(App::title)
        .subscription(App::subscription)
        .theme(App::theme)
        .scale_factor(App::scale_factor)
        .window_size(Size::new(1280.0, 800.0))
        .exit_on_close_request(false)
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
    const ALL: [Format; 5] = [
        Format::Step,
        Format::ThreeMf,
        Format::Stl,
        Format::Obj,
        Format::Glb,
    ];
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
#[derive(Clone)]
struct RunOutput {
    scene: Arc<Scene>,
    obs: Observation,
    mesh: Option<Arc<ViewMesh>>,
}

impl std::fmt::Debug for RunOutput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RunOutput")
    }
}

#[derive(Debug, Clone)]
enum PendingAction {
    Preset(presets::Preset),
    Open,
    Dropped(PathBuf),
    CloseWindow(window::Id),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pane {
    Editor,
    Viewport,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UiZoom {
    Z80,
    Z90,
    Z100,
    Z110,
    Z120,
    Z130,
    Z140,
    Z150,
    Z160,
    Z175,
    Z200,
}

impl UiZoom {
    const ALL: [UiZoom; 11] = [
        UiZoom::Z80,
        UiZoom::Z90,
        UiZoom::Z100,
        UiZoom::Z110,
        UiZoom::Z120,
        UiZoom::Z130,
        UiZoom::Z140,
        UiZoom::Z150,
        UiZoom::Z160,
        UiZoom::Z175,
        UiZoom::Z200,
    ];
    const DEFAULT: UiZoom = UiZoom::Z100;

    fn percent(self) -> u16 {
        match self {
            UiZoom::Z80 => 80,
            UiZoom::Z90 => 90,
            UiZoom::Z100 => 100,
            UiZoom::Z110 => 110,
            UiZoom::Z120 => 120,
            UiZoom::Z130 => 130,
            UiZoom::Z140 => 140,
            UiZoom::Z150 => 150,
            UiZoom::Z160 => 160,
            UiZoom::Z175 => 175,
            UiZoom::Z200 => 200,
        }
    }

    fn factor(self) -> f32 {
        f32::from(self.percent()) / 100.0
    }

    fn step_in(self) -> Self {
        let idx = Self::ALL.iter().position(|&z| z == self).unwrap_or(2);
        Self::ALL[(idx + 1).min(Self::ALL.len() - 1)]
    }

    fn step_out(self) -> Self {
        let idx = Self::ALL.iter().position(|&z| z == self).unwrap_or(2);
        Self::ALL[idx.saturating_sub(1)]
    }
}

impl std::fmt::Display for UiZoom {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}%", self.percent())
    }
}

/// Pick JetBrainsMono Nerd Font when installed on the host, otherwise fall back
/// to the system monospace font.
fn resolve_editor_font() -> Font {
    const CANDIDATES: [&str; 4] = [
        "JetBrainsMono Nerd Font",
        "JetBrainsMono Nerd Font Mono",
        "JetBrainsMono NF",
        "JetBrains Mono",
    ];
    if let Ok(mut fs) = iced::advanced::graphics::text::font_system().write() {
        let db = fs.raw().db();
        for candidate in CANDIDATES {
            let found = db.faces().any(|face| {
                face.families
                    .iter()
                    .any(|(family, _)| family.eq_ignore_ascii_case(candidate))
            });
            if found {
                return Font::with_name(candidate);
            }
        }
    }
    Font::MONOSPACE
}

fn default_panes() -> pane_grid::State<Pane> {
    pane_grid::State::with_configuration(pane_grid::Configuration::Split {
        axis: pane_grid::Axis::Vertical,
        ratio: DEFAULT_SPLIT_RATIO,
        a: Box::new(pane_grid::Configuration::Pane(Pane::Editor)),
        b: Box::new(pane_grid::Configuration::Pane(Pane::Viewport)),
    })
}

fn splitter_style(theme: &Theme) -> pane_grid::Style {
    let mut style = pane_grid::default(theme);
    style.hovered_split.width = 3.0;
    style.picked_split.width = 3.0;
    style
}

#[derive(Debug, Clone)]
enum Message {
    Edit(text_editor::Action),
    Run,
    Ran(u64, Result<RunOutput, String>),
    ToggleStrict(bool),
    Preset(presets::Preset),
    Shading(Shading),
    Open,
    Opened(Result<Option<(PathBuf, String)>, String>),
    Dropped(PathBuf),
    Save,
    SaveAs,
    Saved(u64, u64, Result<Option<PathBuf>, String>),
    Export(Format),
    Exported(Result<Option<String>, String>),
    DragStart(mouse::Button),
    DragEnd(mouse::Button),
    CursorMoved(Point),
    Scrolled(mouse::ScrollDelta),
    ScrollCheck,
    ResetView,
    PaneResized(pane_grid::ResizeEvent),
    ToggleEditor,
    EditorFontSmaller,
    EditorFontLarger,
    EditorFontReset,
    UiZoom(UiZoom),
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Modifiers(keyboard::Modifiers),
    WindowUnfocused,
    CloseRequested(window::Id),
    ConfirmSave,
    ConfirmDiscard,
    ConfirmCancel,
}

struct App {
    editor: text_editor::Content,
    path: Option<PathBuf>,
    doc_id: u64,
    edit_rev: u64,
    saved_rev: u64,
    opening: bool,
    saving: bool,
    running: bool,
    run_id: u64,
    rerun_pending: bool,
    last_run_failed: bool,
    strict: bool,
    exporting: bool,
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
    frame: RefCell<Option<(gpu::FrameKey, iced::widget::image::Handle)>>,
    buffers: RefCell<RenderBuffers>,
    using_gpu: Cell<Option<bool>>,
    preset: Option<presets::Preset>,
    pending_action: Option<PendingAction>,
    save_then_continue: bool,
    startup_error: Option<String>,
    scroll_deadline: Option<Instant>,
    scroll_timer_active: bool,
    panes: pane_grid::State<Pane>,
    editor_open: bool,
    editor_font: Font,
    editor_font_size: f32,
    ui_zoom: UiZoom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CommandShortcut {
    Open,
    Save,
    SaveAs,
    Run,
    ToggleEditor,
    ZoomIn,
    ZoomOut,
    ZoomReset,
}

fn match_command_shortcut(
    key: &keyboard::Key,
    physical_key: keyboard::key::Physical,
    modifiers: keyboard::Modifiers,
) -> Option<CommandShortcut> {
    if !modifiers.command() || modifiers.alt() {
        return None;
    }
    if matches!(key.as_ref(), keyboard::Key::Named(keyboard::key::Named::Enter)) {
        return Some(CommandShortcut::Run);
    }
    let ch = key
        .to_latin(physical_key)
        .or_else(|| match key.as_ref() {
            keyboard::Key::Character(s) => s.chars().next(),
            _ => None,
        })
        .map(|c| c.to_ascii_lowercase());
    if let Some(c) = ch {
        match c {
            'o' => return Some(CommandShortcut::Open),
            's' => {
                return Some(if modifiers.shift() {
                    CommandShortcut::SaveAs
                } else {
                    CommandShortcut::Save
                });
            }
            'b' => return Some(CommandShortcut::ToggleEditor),
            '=' | '+' => return Some(CommandShortcut::ZoomIn),
            '-' => return Some(CommandShortcut::ZoomOut),
            '0' => return Some(CommandShortcut::ZoomReset),
            _ => {}
        }
    }
    match physical_key {
        keyboard::key::Physical::Code(
            keyboard::key::Code::Equal | keyboard::key::Code::NumpadAdd,
        ) => Some(CommandShortcut::ZoomIn),
        keyboard::key::Physical::Code(
            keyboard::key::Code::Minus | keyboard::key::Code::NumpadSubtract,
        ) => Some(CommandShortcut::ZoomOut),
        keyboard::key::Physical::Code(
            keyboard::key::Code::Digit0 | keyboard::key::Code::Numpad0,
        ) => Some(CommandShortcut::ZoomReset),
        _ => None,
    }
}

fn editor_key_binding(key_press: text_editor::KeyPress) -> Option<text_editor::Binding<Message>> {
    if match_command_shortcut(&key_press.key, key_press.physical_key, key_press.modifiers).is_some()
        || (key_press.modifiers.command()
            && !key_press.modifiers.alt()
            && matches!(
                key_press.modified_key.as_ref(),
                keyboard::Key::Named(keyboard::key::Named::Enter)
            ))
    {
        return None;
    }
    text_editor::Binding::from_key_press(key_press)
}

fn global_events(event: Event, _status: event::Status, id: window::Id) -> Option<Message> {
    match event {
        Event::Keyboard(keyboard::Event::ModifiersChanged(m)) => Some(Message::Modifiers(m)),
        Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            physical_key,
            modifiers,
            repeat: false,
            ..
        }) => match match_command_shortcut(&key, physical_key, modifiers)? {
            CommandShortcut::Open => Some(Message::Open),
            CommandShortcut::Save => Some(Message::Save),
            CommandShortcut::SaveAs => Some(Message::SaveAs),
            CommandShortcut::Run => Some(Message::Run),
            CommandShortcut::ToggleEditor => Some(Message::ToggleEditor),
            CommandShortcut::ZoomIn => Some(Message::ZoomIn),
            CommandShortcut::ZoomOut => Some(Message::ZoomOut),
            CommandShortcut::ZoomReset => Some(Message::ZoomReset),
        },
        Event::Window(window::Event::FileDropped(path)) => Some(Message::Dropped(path)),
        Event::Window(window::Event::Unfocused) => Some(Message::WindowUnfocused),
        Event::Window(window::Event::CloseRequested) => Some(Message::CloseRequested(id)),
        _ => None,
    }
}

fn drag_events(event: Event, _status: event::Status, _id: window::Id) -> Option<Message> {
    match event {
        Event::Mouse(mouse::Event::CursorMoved { position }) => {
            Some(Message::CursorMoved(position))
        }
        Event::Mouse(mouse::Event::ButtonReleased(btn)) => Some(Message::DragEnd(btn)),
        _ => None,
    }
}

impl App {
    fn boot() -> (Self, Task<Message>) {
        let (path, src, preset, startup_error) = match std::env::args_os().nth(1).map(PathBuf::from)
        {
            Some(p) => match std::fs::read_to_string(&p) {
                Ok(s) => (Some(p), s, None, None),
                Err(e) => (
                    None,
                    presets::ALL[0].source.to_string(),
                    Some(presets::ALL[0]),
                    Some(format!("Could not open {}: {e}", p.display())),
                ),
            },
            None => (
                None,
                presets::ALL[0].source.to_string(),
                Some(presets::ALL[0]),
                None,
            ),
        };
        let app = Self {
            editor: text_editor::Content::with_text(&src),
            path,
            doc_id: 0,
            edit_rev: 0,
            saved_rev: 0,
            opening: false,
            saving: false,
            running: false,
            run_id: 0,
            rerun_pending: false,
            last_run_failed: false,
            strict: true,
            exporting: false,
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
            buffers: RefCell::new(RenderBuffers::default()),
            using_gpu: Cell::new(None),
            preset,
            pending_action: None,
            save_then_continue: false,
            startup_error,
            scroll_deadline: None,
            scroll_timer_active: false,
            panes: default_panes(),
            editor_open: true,
            editor_font: resolve_editor_font(),
            editor_font_size: DEFAULT_EDITOR_FONT_SIZE,
            ui_zoom: UiZoom::DEFAULT,
        };
        (app, Task::done(Message::Run))
    }

    fn scale_factor(&self) -> f32 {
        self.ui_zoom.factor()
    }

    fn bump_scroll_timer(&mut self) -> Task<Message> {
        self.scroll_deadline = Some(Instant::now() + SCROLL_SETTLE_DELAY);
        if !self.scroll_timer_active {
            self.scroll_timer_active = true;
            return Task::perform(
                async {
                    std::thread::sleep(SCROLL_SETTLE_DELAY);
                },
                |_| Message::ScrollCheck,
            );
        }
        Task::none()
    }

    fn is_dirty(&self) -> bool {
        self.edit_rev != self.saved_rev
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
        format!(
            "{}{} · Sculta Viewer",
            if self.is_dirty() { "• " } else { "" },
            name
        )
    }

    fn theme(&self) -> Theme {
        Theme::TokyoNight
    }

    fn subscription(&self) -> Subscription<Message> {
        let global = event::listen_with(global_events);
        if self.drag.is_some() {
            Subscription::batch([global, event::listen_with(drag_events)])
        } else {
            global
        }
    }

    fn log_info(&mut self, s: impl Into<String>) {
        self.log.push((false, s.into()));
    }
    fn log_err(&mut self, s: impl Into<String>) {
        self.log.push((true, s.into()));
    }

    fn guard_unsaved(&mut self, action: PendingAction) -> Option<Task<Message>> {
        if self.is_dirty() {
            self.pending_action = Some(action);
            Some(Task::none())
        } else {
            None
        }
    }

    fn reset_document_view(&mut self) {
        self.doc_id += 1;
        self.edit_rev = 0;
        self.saved_rev = 0;
        self.scene = None;
        self.mesh = None; // refit camera on next run
        self.parts.clear();
        self.last_run_failed = false;
        self.pending_action = None;
        self.save_then_continue = false;
        self.generation += 1;
        *self.frame.borrow_mut() = None;
        self.run_id += 1;
    }

    fn apply_preset(&mut self, p: presets::Preset) -> Task<Message> {
        self.editor = text_editor::Content::with_text(p.source);
        self.path = None;
        self.preset = Some(p);
        self.reset_document_view();
        Task::done(Message::Run)
    }

    fn apply_opened_file(&mut self, path: PathBuf, text: String) -> Task<Message> {
        self.editor = text_editor::Content::with_text(&text);
        self.path = Some(path);
        self.preset = None;
        self.reset_document_view();
        Task::done(Message::Run)
    }

    fn open_file_dialog(&mut self) -> Task<Message> {
        if self.opening {
            return Task::none();
        }
        self.opening = true;
        Task::perform(
            async {
                let Some(f) = rfd::AsyncFileDialog::new()
                    .add_filter("Sculta script", &["sculta", "txt"])
                    .add_filter("All files", &["*"])
                    .pick_file()
                    .await
                else {
                    return Ok(None);
                };
                let path = f.path().to_path_buf();
                let text = std::fs::read_to_string(&path)
                    .map_err(|e| format!("{}: {e}", path.display()))?;
                Ok(Some((path, text)))
            },
            Message::Opened,
        )
    }

    fn load_file_path(&mut self, path: PathBuf) -> Task<Message> {
        match std::fs::read_to_string(&path) {
            Ok(text) => self.apply_opened_file(path, text),
            Err(e) => {
                self.log_err(format!("Could not open {}: {e}", path.display()));
                Task::none()
            }
        }
    }

    fn execute_pending(&mut self, action: PendingAction) -> Task<Message> {
        match action {
            PendingAction::Preset(p) => self.apply_preset(p),
            PendingAction::Open => self.open_file_dialog(),
            PendingAction::Dropped(path) => self.load_file_path(path),
            PendingAction::CloseWindow(id) => window::close(id),
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Edit(action) => {
                if action.is_edit() {
                    self.edit_rev += 1;
                }
                self.editor.perform(action);
            }
            Message::Run => {
                if self.running {
                    self.rerun_pending = true;
                    return Task::none();
                }
                self.running = true;
                self.rerun_pending = false;
                self.run_id += 1;
                let id = self.run_id;
                let src = self.editor.text();
                let root = script_root(self.path.as_deref());
                let strict = self.strict;
                return Task::perform(
                    async move { run_script(src, root, strict) },
                    move |res| Message::Ran(id, res),
                );
            }
            Message::Ran(id, res) => {
                self.running = false;
                if id != self.run_id {
                    if self.rerun_pending {
                        return Task::done(Message::Run);
                    }
                    return Task::none();
                }
                self.log.clear();
                if let Some(err) = self.startup_error.take() {
                    self.log_err(err);
                }
                match res {
                    Ok(out) => {
                        let obs = out.obs;
                        self.last_run_failed = !obs.ok;
                        if !obs.text.trim().is_empty() {
                            for l in obs.text.lines() {
                                let is_err =
                                    !obs.ok || l.starts_with("WARN:") || l.starts_with("ERR");
                                self.log.push((is_err, l.to_string()));
                            }
                        } else {
                            self.log_info(format!("Ran in {:.0} ms", obs.elapsed_ms));
                        }
                        for wmsg in &obs.warnings {
                            if !obs.text.contains(wmsg.as_str()) {
                                self.log_err(format!("warning: {wmsg}"));
                            }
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
                                    if inv.watertight {
                                        ", watertight"
                                    } else {
                                        ", NOT watertight"
                                    }
                                )
                            })
                            .collect();
                        let insts = out.scene.total_instance_count();
                        if insts > 0 {
                            self.parts.push(format!("instances: {insts} total"));
                        }
                        let first = self.mesh.is_none();
                        self.mesh = out.mesh;
                        self.scene = Some(out.scene);
                        self.generation += 1;
                        if let Some(m) = &self.mesh {
                            if first || self.camera.distance <= 0.0 {
                                self.camera = Camera::fit(m);
                            }
                        }
                    }
                    Err(e) => {
                        self.last_run_failed = true;
                        for l in e.lines() {
                            self.log_err(l.to_string());
                        }
                    }
                }
                if self.rerun_pending {
                    return Task::done(Message::Run);
                }
            }
            Message::ToggleStrict(strict) => {
                self.strict = strict;
                self.run_id += 1;
                return Task::done(Message::Run);
            }
            Message::Preset(p) => {
                if let Some(t) = self.guard_unsaved(PendingAction::Preset(p)) {
                    return t;
                }
                return self.apply_preset(p);
            }
            Message::Shading(s) => self.shading = s,
            Message::Open => {
                if self.opening {
                    return Task::none();
                }
                if let Some(t) = self.guard_unsaved(PendingAction::Open) {
                    return t;
                }
                return self.open_file_dialog();
            }
            Message::Opened(res) => {
                self.opening = false;
                match res {
                    Ok(Some((path, text))) => {
                        if let Some(t) = self.guard_unsaved(PendingAction::Dropped(path.clone())) {
                            return t;
                        }
                        return self.apply_opened_file(path, text);
                    }
                    Ok(None) => {}
                    Err(e) => self.log_err(format!("Open failed: {e}")),
                }
            }
            Message::Dropped(path) => {
                if let Some(t) = self.guard_unsaved(PendingAction::Dropped(path.clone())) {
                    return t;
                }
                return self.load_file_path(path);
            }
            Message::Save => {
                if self.saving {
                    return Task::none();
                }
                match self.path.clone() {
                    Some(path) => {
                        self.saving = true;
                        let text = self.editor.text();
                        let doc_id = self.doc_id;
                        let rev = self.edit_rev;
                        return Task::perform(
                            async move {
                                std::fs::write(&path, text)
                                    .map(|_| Some(path))
                                    .map_err(|e| e.to_string())
                            },
                            move |res| Message::Saved(doc_id, rev, res),
                        );
                    }
                    None => return Task::done(Message::SaveAs),
                }
            }
            Message::SaveAs => {
                if self.saving {
                    return Task::none();
                }
                self.saving = true;
                let text = self.editor.text();
                let doc_id = self.doc_id;
                let rev = self.edit_rev;
                let name = self
                    .path
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .map(|n| n.to_string_lossy().into_owned())
                    .or_else(|| self.preset.map(|p| format!("{}.sculta", p.file_stem)))
                    .unwrap_or_else(|| "model.sculta".into());
                let dir = self
                    .path
                    .as_ref()
                    .and_then(|p| p.parent())
                    .filter(|d| !d.as_os_str().is_empty())
                    .map(PathBuf::from);
                return Task::perform(
                    async move {
                        let mut dlg = rfd::AsyncFileDialog::new()
                            .add_filter("Sculta script", &["sculta"])
                            .set_file_name(name);
                        if let Some(d) = dir {
                            dlg = dlg.set_directory(d);
                        }
                        let Some(f) = dlg.save_file().await else {
                            return Ok(None);
                        };
                        let path = f.path().to_path_buf();
                        std::fs::write(&path, text).map_err(|e| e.to_string())?;
                        Ok(Some(path))
                    },
                    move |res| Message::Saved(doc_id, rev, res),
                );
            }
            Message::Saved(doc_id, rev, res) => {
                self.saving = false;
                if doc_id != self.doc_id {
                    match res {
                        Ok(Some(path)) => self.log_info(format!("Saved {}", path.display())),
                        Ok(None) => {}
                        Err(e) => self.log_err(format!("Save failed: {e}")),
                    }
                    return Task::none();
                }
                match res {
                    Ok(Some(path)) => {
                        self.log_info(format!("Saved {}", path.display()));
                        self.path = Some(path);
                        self.preset = None;
                        if rev >= self.saved_rev {
                            self.saved_rev = rev;
                        }
                        if !self.is_dirty() {
                            if self.save_then_continue {
                                self.save_then_continue = false;
                                if let Some(action) = self.pending_action.take() {
                                    return self.execute_pending(action);
                                }
                            } else {
                                self.pending_action = None;
                            }
                        } else {
                            self.save_then_continue = false;
                        }
                    }
                    Ok(None) => {
                        self.save_then_continue = false;
                    }
                    Err(e) => {
                        self.save_then_continue = false;
                        self.log_err(format!("Save failed: {e}"));
                    }
                }
            }
            Message::Export(fmt) => {
                if self.exporting {
                    return Task::none();
                }
                let Some(scene) = self.scene.clone() else {
                    self.log_err("Run the script before exporting.");
                    return Task::none();
                };
                if self.is_dirty() {
                    self.log_err("Warning: script has unsaved edits; exporting last completed run.");
                } else if self.last_run_failed {
                    self.log_err("Warning: latest run had errors; exporting last valid scene.");
                }
                self.exporting = true;
                let stem = self
                    .path
                    .as_ref()
                    .and_then(|p| p.file_stem())
                    .map(|s| s.to_string_lossy().into_owned())
                    .or_else(|| self.preset.map(|p| p.file_stem.to_string()))
                    .unwrap_or_else(|| "model".into());
                let dir = self
                    .path
                    .as_ref()
                    .and_then(|p| p.parent())
                    .filter(|d| !d.as_os_str().is_empty())
                    .map(PathBuf::from);
                return Task::perform(
                    async move {
                        let mut dlg = rfd::AsyncFileDialog::new()
                            .add_filter(fmt.ext().to_uppercase(), &[fmt.ext()])
                            .set_file_name(format!("{stem}.{}", fmt.ext()));
                        if let Some(d) = dir {
                            dlg = dlg.set_directory(d);
                        }
                        let Some(f) = dlg.save_file().await else {
                            return Ok(None);
                        };
                        let bytes = scene
                            .export_scene_bytes(fmt.ext())
                            .map_err(|e| e.to_string())?;
                        std::fs::write(f.path(), &bytes).map_err(|e| e.to_string())?;
                        let size_str = if bytes.len() < 1024 {
                            format!("{} B", bytes.len())
                        } else {
                            format!("{:.1} KB", bytes.len() as f64 / 1024.0)
                        };
                        Ok(Some(format!("Exported {} ({size_str})", f.path().display())))
                    },
                    Message::Exported,
                );
            }
            Message::Exported(res) => {
                self.exporting = false;
                match res {
                    Ok(Some(m)) => self.log_info(m),
                    Ok(None) => {}
                    Err(e) => self.log_err(format!("Export failed: {e}")),
                }
            }
            Message::DragStart(b) => self.drag = Some((b, None)),
            Message::DragEnd(b) => {
                if self.drag.is_some_and(|(active, _)| active == b) {
                    self.drag = None;
                }
            }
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
                return self.bump_scroll_timer();
            }
            Message::ScrollCheck => {
                if let Some(deadline) = self.scroll_deadline {
                    let now = Instant::now();
                    if now < deadline {
                        let rem = deadline.saturating_duration_since(now);
                        return Task::perform(
                            async move {
                                std::thread::sleep(rem);
                            },
                            |_| Message::ScrollCheck,
                        );
                    }
                }
                self.scroll_deadline = None;
                self.scroll_timer_active = false;
            }
            Message::ResetView => {
                if let Some(m) = &self.mesh {
                    self.camera = Camera::fit(m);
                }
            }
            Message::PaneResized(pane_grid::ResizeEvent { split, ratio }) => {
                self.panes
                    .resize(split, ratio.clamp(MIN_SPLIT_RATIO, MAX_SPLIT_RATIO));
                return self.bump_scroll_timer();
            }
            Message::ToggleEditor => {
                self.editor_open = !self.editor_open;
            }
            Message::EditorFontSmaller => {
                self.editor_font_size = (self.editor_font_size - EDITOR_FONT_STEP)
                    .clamp(MIN_EDITOR_FONT_SIZE, MAX_EDITOR_FONT_SIZE);
            }
            Message::EditorFontLarger => {
                self.editor_font_size = (self.editor_font_size + EDITOR_FONT_STEP)
                    .clamp(MIN_EDITOR_FONT_SIZE, MAX_EDITOR_FONT_SIZE);
            }
            Message::EditorFontReset => {
                self.editor_font_size = DEFAULT_EDITOR_FONT_SIZE;
            }
            Message::UiZoom(z) => {
                self.ui_zoom = z;
            }
            Message::ZoomIn => {
                self.ui_zoom = self.ui_zoom.step_in();
            }
            Message::ZoomOut => {
                self.ui_zoom = self.ui_zoom.step_out();
            }
            Message::ZoomReset => {
                self.ui_zoom = UiZoom::DEFAULT;
            }
            Message::Modifiers(m) => self.modifiers = m,
            Message::WindowUnfocused => {
                self.modifiers = keyboard::Modifiers::default();
                self.drag = None;
            }
            Message::CloseRequested(id) => {
                if let Some(t) = self.guard_unsaved(PendingAction::CloseWindow(id)) {
                    return t;
                }
                return window::close(id);
            }
            Message::ConfirmSave => {
                self.save_then_continue = true;
                return Task::done(Message::Save);
            }
            Message::ConfirmDiscard => {
                self.save_then_continue = false;
                if let Some(action) = self.pending_action.take() {
                    return self.execute_pending(action);
                }
            }
            Message::ConfirmCancel => {
                self.pending_action = None;
                self.save_then_continue = false;
            }
        }
        Task::none()
    }

    fn view_editor_pane(&self) -> Element<'_, Message> {
        let editor_header = row![
            text("Editor").size(12).style(text::secondary),
            Space::new().width(Length::Fill),
            button("A−")
                .padding([2, 6])
                .on_press(Message::EditorFontSmaller),
            button(text(format!("{}px", self.editor_font_size.round() as u32)))
                .padding([2, 6])
                .style(button::secondary)
                .on_press(Message::EditorFontReset),
            button("A+")
                .padding([2, 6])
                .on_press(Message::EditorFontLarger),
        ]
        .spacing(4)
        .align_y(iced::Alignment::Center);

        let editor = text_editor(&self.editor)
            .on_action(Message::Edit)
            .key_binding(editor_key_binding)
            .font(self.editor_font)
            .size(self.editor_font_size)
            .height(Length::Fill)
            .highlight("py", iced::highlighter::Theme::Base16Ocean);

        let log_size = (self.editor_font_size - 2.0).clamp(11.0, 24.0);
        let log = scrollable(
            column(self.log.iter().map(|(err, l)| {
                let t = text(l.clone()).size(log_size).font(self.editor_font);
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

        column![
            editor_header,
            editor,
            container(log).padding(6).style(container::bordered_box),
        ]
        .spacing(6)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn view_viewport_pane(&self) -> Element<'_, Message> {
        let interactive = self.drag.is_some() || self.scroll_deadline.is_some();
        let viewport = gpu::ViewportWidget::element(
            self.mesh.clone(),
            self.camera,
            self.shading,
            self.generation,
            interactive,
            &self.view_size,
            &self.frame,
            &self.buffers,
            &self.using_gpu,
        );
        let viewport = mouse_area(viewport)
            .on_press(Message::DragStart(mouse::Button::Left))
            .on_right_press(Message::DragStart(mouse::Button::Right))
            .on_middle_press(Message::DragStart(mouse::Button::Middle))
            .on_scroll(Message::Scrolled)
            .on_double_click(Message::ResetView)
            .interaction(if self.drag.is_some() {
                mouse::Interaction::Grabbing
            } else {
                mouse::Interaction::Grab
            });

        let backend_tag = match self.using_gpu.get() {
            Some(true) => " · GPU",
            Some(false) => " · CPU",
            None => "",
        };
        let parts_list = container(
            scrollable(column(self.parts.iter().map(|p| text(p.clone()).size(12).into())).spacing(2))
                .width(Length::Fill),
        )
        .max_height(100.0);

        let stats = column![
            parts_list,
            text(format!(
                "Drag: orbit · Shift/right-drag: pan · Scroll: zoom · Double-click: reset{backend_tag}"
            ))
            .size(11)
            .style(text::secondary),
        ]
        .spacing(2);

        column![
            container(viewport)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(container::bordered_box),
            stats
        ]
        .spacing(6)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn view(&self) -> Element<'_, Message> {
        let export_widget: Element<'_, Message> = if self.exporting {
            container(text("Exporting…").size(13))
                .padding([4, 8])
                .into()
        } else {
            pick_list(&Format::ALL[..], None::<Format>, Message::Export)
                .placeholder("Export")
                .into()
        };

        let toolbar = row![
            button(if self.editor_open { "◀" } else { "▶ Editor" })
                .on_press(Message::ToggleEditor),
            button("Open").on_press(Message::Open),
            button("Save").on_press(Message::Save),
            button("Save as").on_press(Message::SaveAs),
            pick_list(&presets::ALL[..], self.preset, Message::Preset).placeholder("Presets"),
            checkbox(self.strict)
                .label("Strict")
                .on_toggle(Message::ToggleStrict),
            pick_list(&Shading::ALL[..], Some(self.shading), Message::Shading),
            pick_list(&UiZoom::ALL[..], Some(self.ui_zoom), Message::UiZoom),
            export_widget,
            button(if self.running { "Running…" } else { "▶ Run" })
                .on_press_maybe((!self.running).then_some(Message::Run))
                .style(button::success),
        ]
        .spacing(6)
        .align_y(iced::Alignment::Center)
        .width(Length::Fill)
        .wrap()
        .vertical_spacing(6);

        let mut root_col = column![toolbar].spacing(10).padding(10);
        if let Some(action) = &self.pending_action {
            let prompt = match action {
                PendingAction::Preset(_) => "You have unsaved changes before switching preset.",
                PendingAction::Open | PendingAction::Dropped(_) => {
                    "You have unsaved changes before opening another file."
                }
                PendingAction::CloseWindow(_) => "You have unsaved changes before closing.",
            };
            let banner = container(
                row![
                    text(prompt).size(13).style(text::warning),
                    Space::new().width(Length::Fill),
                    button("Save & continue")
                        .on_press(Message::ConfirmSave)
                        .style(button::primary),
                    button("Discard")
                        .on_press(Message::ConfirmDiscard)
                        .style(button::danger),
                    button("Cancel").on_press(Message::ConfirmCancel),
                ]
                .spacing(8)
                .align_y(iced::Alignment::Center),
            )
            .padding(8)
            .width(Length::Fill)
            .style(container::bordered_box);
            root_col = root_col.push(banner);
        }

        let body: Element<'_, Message> = if self.editor_open {
            pane_grid(&self.panes, |_id, pane, _is_maximized| {
                let content = match pane {
                    Pane::Editor => self.view_editor_pane(),
                    Pane::Viewport => self.view_viewport_pane(),
                };
                pane_grid::Content::new(content)
            })
            .spacing(10)
            .min_size(120.0)
            .on_resize(0, Message::PaneResized)
            .style(splitter_style)
            .height(Length::Fill)
            .into()
        } else {
            self.view_viewport_pane()
        };

        root_col.push(body).into()
    }
}

/// Resolve the script's parent directory for `fs_import_root` confinement.
fn script_root(path: Option<&Path>) -> Option<PathBuf> {
    let p = path?;
    let abs = if p.is_absolute() {
        p.to_path_buf()
    } else {
        std::env::current_dir().ok()?.join(p)
    };
    let parent = abs
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    Some(std::fs::canonicalize(parent).unwrap_or_else(|_| parent.to_path_buf()))
}

/// Short number for the stats line: 4 significant digits, no trailing zeros.
fn num(v: f64) -> String {
    if v == 0.0 {
        return "0".to_string();
    }
    if !v.is_finite() {
        return format!("{v}");
    }
    let abs = v.abs();
    if !(1e-4..1e9).contains(&abs) {
        return format!("{v:.3e}");
    }
    let digits = (3 - abs.log10().floor() as i32).clamp(0, 6) as usize;
    let s = format!("{v:.digits$}");
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    }
}

fn run_script(src: String, root: Option<PathBuf>, strict: bool) -> Result<RunOutput, String> {
    let mut scene = Scene::new();
    scene.strict_manifold = strict;
    scene.allow_fs_import = root.is_some();
    scene.fs_import_root = root;
    let obs = sculta_lang::eval_script(&mut scene, sculta_lang::Dialect::Pipe, &src)?;
    let mesh = scene
        .merged_scene_mesh()
        .ok()
        .and_then(|m| ViewMesh::from_mesh(&m).map(Arc::new));
    Ok(RunOutput {
        scene: Arc::new(scene),
        obs,
        mesh,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every preset must run and produce a drawable mesh under strict mode. Set
    /// `SCULTA_VIEWER_SNAPSHOTS=dir` to also write PPM previews.
    #[test]
    fn presets_run_and_render() {
        let out_dir = std::env::var("SCULTA_VIEWER_SNAPSHOTS").ok();
        for p in &presets::ALL {
            let out = run_script(p.source.to_string(), None, true)
                .unwrap_or_else(|e| panic!("preset {} failed: {e}", p.name));
            let mesh = out
                .mesh
                .as_ref()
                .unwrap_or_else(|| panic!("preset {} has no mesh", p.name));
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
                assert!(
                    bytes.is_ok(),
                    "preset {} export {} failed: {:?}",
                    p.name,
                    f.ext(),
                    bytes.err()
                );
            }
        }
    }

    #[test]
    fn script_root_confinement_cases() {
        assert_eq!(script_root(None), None);
        let bare = script_root(Some(Path::new("model.sculta")));
        assert!(
            bare.as_ref().is_some_and(|p| !p.as_os_str().is_empty() && p.is_dir()),
            "unexpected bare script_root: {bare:?}"
        );
    }

    #[test]
    fn num_formatting_edge_cases() {
        assert_eq!(num(0.0), "0");
        assert_eq!(num(-0.0), "0");
        assert_eq!(num(f64::NAN), "NaN");
        assert_eq!(num(12.3456), "12.35");
        assert_eq!(num(1000.0), "1000");
        assert_eq!(num(1e-300), "1.000e-300");
        assert_eq!(num(1e12), "1.000e12");
    }

    #[test]
    fn info_plist_is_well_formed() {
        let plist = include_str!("../packaging/Info.plist");
        assert!(plist.contains("__VERSION__"));
        assert!(!plist.contains("</array>"));
        assert_eq!(plist.matches("<dict>").count(), plist.matches("</dict>").count());
        assert_eq!(plist.matches("<plist ").count(), plist.matches("</plist>").count());
    }

    fn test_app(src: &str) -> App {
        App {
            editor: text_editor::Content::with_text(src),
            path: None,
            doc_id: 0,
            edit_rev: 0,
            saved_rev: 0,
            opening: false,
            saving: false,
            running: false,
            run_id: 0,
            rerun_pending: false,
            last_run_failed: false,
            strict: true,
            exporting: false,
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
            buffers: RefCell::new(RenderBuffers::default()),
            using_gpu: Cell::new(None),
            preset: None,
            pending_action: None,
            save_then_continue: false,
            startup_error: None,
            scroll_deadline: None,
            scroll_timer_active: false,
            panes: default_panes(),
            editor_open: true,
            editor_font: Font::MONOSPACE,
            editor_font_size: DEFAULT_EDITOR_FONT_SIZE,
            ui_zoom: UiZoom::DEFAULT,
        }
    }

    fn make_key_press(
        key: keyboard::Key,
        physical_key: keyboard::key::Physical,
        modifiers: keyboard::Modifiers,
        text: Option<&str>,
    ) -> text_editor::KeyPress {
        text_editor::KeyPress {
            key: key.clone(),
            modified_key: key,
            physical_key,
            modifiers,
            text: text.map(Into::into),
            status: text_editor::Status::Focused { is_hovered: false },
        }
    }

    #[test]
    fn editor_key_binding_defers_app_shortcuts() {
        let cmd = keyboard::Modifiers::COMMAND;
        let cmd_shift = cmd | keyboard::Modifiers::SHIFT;

        assert!(editor_key_binding(make_key_press(
            keyboard::Key::Named(keyboard::key::Named::Enter),
            keyboard::key::Physical::Code(keyboard::key::Code::Enter),
            cmd,
            None,
        ))
        .is_none());

        assert!(editor_key_binding(make_key_press(
            keyboard::Key::Character("s".into()),
            keyboard::key::Physical::Code(keyboard::key::Code::KeyS),
            cmd,
            Some("s"),
        ))
        .is_none());

        assert!(editor_key_binding(make_key_press(
            keyboard::Key::Character("S".into()),
            keyboard::key::Physical::Code(keyboard::key::Code::KeyS),
            cmd_shift,
            Some("S"),
        ))
        .is_none());

        assert!(editor_key_binding(make_key_press(
            keyboard::Key::Character("o".into()),
            keyboard::key::Physical::Code(keyboard::key::Code::KeyO),
            cmd,
            Some("o"),
        ))
        .is_none());

        assert!(matches!(
            editor_key_binding(make_key_press(
                keyboard::Key::Named(keyboard::key::Named::Enter),
                keyboard::key::Physical::Code(keyboard::key::Code::Enter),
                keyboard::Modifiers::default(),
                None,
            )),
            Some(text_editor::Binding::Enter)
        ));

        assert!(matches!(
            editor_key_binding(make_key_press(
                keyboard::Key::Character("c".into()),
                keyboard::key::Physical::Code(keyboard::key::Code::KeyC),
                cmd,
                None,
            )),
            Some(text_editor::Binding::Copy)
        ));

        assert!(matches!(
            editor_key_binding(make_key_press(
                keyboard::Key::Character("s".into()),
                keyboard::key::Physical::Code(keyboard::key::Code::KeyS),
                keyboard::Modifiers::default(),
                Some("s"),
            )),
            Some(text_editor::Binding::Insert('s'))
        ));

        for (key, code, ch) in [
            (keyboard::Key::Character("b".into()), keyboard::key::Code::KeyB, Some("b")),
            (keyboard::Key::Character("=".into()), keyboard::key::Code::Equal, Some("=")),
            (keyboard::Key::Character("+".into()), keyboard::key::Code::Equal, Some("+")),
            (keyboard::Key::Character("-".into()), keyboard::key::Code::Minus, Some("-")),
            (keyboard::Key::Character("0".into()), keyboard::key::Code::Digit0, Some("0")),
        ] {
            assert!(editor_key_binding(make_key_press(
                key,
                keyboard::key::Physical::Code(code),
                cmd,
                ch,
            ))
            .is_none());
        }

        assert!(matches!(
            editor_key_binding(make_key_press(
                keyboard::Key::Character("s".into()),
                keyboard::key::Physical::Code(keyboard::key::Code::KeyS),
                cmd | keyboard::Modifiers::ALT,
                Some("ß"),
            )),
            Some(text_editor::Binding::Insert('ß'))
        ));
    }

    #[test]
    fn ui_zoom_steps_and_formatting() {
        assert_eq!(UiZoom::DEFAULT, UiZoom::Z100);
        assert_eq!(UiZoom::DEFAULT.factor(), 1.0);
        assert_eq!(UiZoom::Z110.to_string(), "110%");
        assert_eq!(UiZoom::Z120.to_string(), "120%");
        assert_eq!(UiZoom::Z100.step_in(), UiZoom::Z110);
        assert_eq!(UiZoom::Z110.step_in(), UiZoom::Z120);
        assert_eq!(UiZoom::Z100.step_out(), UiZoom::Z90);
        assert_eq!(UiZoom::Z80.step_out(), UiZoom::Z80);
        assert_eq!(UiZoom::Z200.step_in(), UiZoom::Z200);
    }

    #[test]
    fn editor_font_size_clamps_and_resets() {
        let mut app = test_app("box(1)");
        assert_eq!(app.editor_font_size, DEFAULT_EDITOR_FONT_SIZE);

        for _ in 0..40 {
            let _ = app.update(Message::EditorFontLarger);
        }
        assert_eq!(app.editor_font_size, MAX_EDITOR_FONT_SIZE);

        for _ in 0..40 {
            let _ = app.update(Message::EditorFontSmaller);
        }
        assert_eq!(app.editor_font_size, MIN_EDITOR_FONT_SIZE);

        let _ = app.update(Message::EditorFontReset);
        assert_eq!(app.editor_font_size, DEFAULT_EDITOR_FONT_SIZE);
    }

    #[test]
    fn pane_resize_clamps_and_toggle_preserves_state() {
        let mut app = test_app("box(1)");
        assert!(app.editor_open);
        let split = match app.panes.layout() {
            pane_grid::Node::Split { id, .. } => *id,
            pane_grid::Node::Pane(_) => panic!("expected split layout"),
        };

        let _ = app.update(Message::PaneResized(pane_grid::ResizeEvent {
            split,
            ratio: 0.99,
        }));
        assert!(app.scroll_deadline.is_some());
        if let pane_grid::Node::Split { ratio, .. } = app.panes.layout() {
            assert!((*ratio - MAX_SPLIT_RATIO).abs() < 1e-6);
        } else {
            panic!("expected split layout");
        }

        let _ = app.update(Message::ToggleEditor);
        assert!(!app.editor_open);
        if let pane_grid::Node::Split { ratio, .. } = app.panes.layout() {
            assert!((*ratio - MAX_SPLIT_RATIO).abs() < 1e-6);
        }
        let _ = app.update(Message::ToggleEditor);
        assert!(app.editor_open);
    }

    #[test]
    fn resolve_editor_font_returns_valid_font() {
        let font = resolve_editor_font();
        assert!(matches!(
            font.family,
            iced::font::Family::Name(_) | iced::font::Family::Monospace
        ));
    }

    #[test]
    fn apply_preset_clears_stale_document_and_render_state() {
        let out = run_script(presets::ALL[0].source.to_string(), None, true).expect("run");
        let mut app = test_app("custom");
        app.path = Some(PathBuf::from("old.sculta"));
        app.doc_id = 3;
        app.edit_rev = 5;
        app.saved_rev = 2;
        app.scene = Some(out.scene);
        app.mesh = out.mesh;
        app.parts = vec!["old part".into()];
        app.last_run_failed = true;
        app.pending_action = Some(PendingAction::Open);
        app.save_then_continue = true;
        app.generation = 7;
        *app.frame.borrow_mut() = Some((
            gpu::FrameKey {
                w: 4,
                h: 4,
                cam_bits: [0; 6],
                shading: Shading::Smooth,
                generation: 7,
            },
            iced::widget::image::Handle::from_rgba(1, 1, vec![0, 0, 0, 255]),
        ));

        let _ = app.apply_preset(presets::ALL[0]);

        assert_eq!(app.doc_id, 4);
        assert_eq!(app.generation, 8);
        assert_eq!(app.run_id, 1);
        assert_eq!(app.edit_rev, 0);
        assert_eq!(app.saved_rev, 0);
        assert!(app.path.is_none());
        assert!(app.scene.is_none());
        assert!(app.mesh.is_none());
        assert!(app.parts.is_empty());
        assert!(!app.last_run_failed);
        assert!(app.pending_action.is_none());
        assert!(!app.save_then_continue);
        assert!(app.frame.borrow().is_none());
    }

    #[test]
    fn saved_ignores_stale_doc_and_manual_save_clears_banner() {
        let mut app = test_app("box(1)");
        app.doc_id = 2;
        app.edit_rev = 3;
        app.saved_rev = 1;
        app.saving = true;
        app.pending_action = Some(PendingAction::Open);
        app.save_then_continue = true;

        let _ = app.update(Message::Saved(
            1,
            5,
            Ok(Some(PathBuf::from("/tmp/stale.sculta"))),
        ));
        assert!(!app.saving);
        assert!(app.path.is_none());
        assert_eq!(app.saved_rev, 1);
        assert!(app.pending_action.is_some());
        assert!(app.save_then_continue);

        app.save_then_continue = false;
        let _ = app.update(Message::Saved(
            2,
            3,
            Ok(Some(PathBuf::from("/tmp/current.sculta"))),
        ));
        assert!(!app.is_dirty());
        assert_eq!(app.path.as_deref(), Some(Path::new("/tmp/current.sculta")));
        assert!(app.pending_action.is_none());
    }

    #[test]
    fn opened_while_dirty_preserves_unsaved_edits() {
        let mut app = test_app("edited text");
        app.opening = true;
        app.edit_rev = 1;
        app.saved_rev = 0;

        let _ = app.update(Message::Opened(Ok(Some((
            PathBuf::from("/tmp/other.sculta"),
            "other text".into(),
        )))));

        assert!(!app.opening);
        assert!(app.editor.text().starts_with("edited text"));
        assert!(matches!(app.pending_action, Some(PendingAction::Dropped(_))));
    }
}
