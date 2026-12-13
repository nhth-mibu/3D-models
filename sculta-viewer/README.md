# Sculta Viewer

A small desktop playground for [Sculta](https://github.com/wrong-nebula/sculta) scripts, written in Rust with [iced](https://iced.rs).
It does what the browser playground does, offline:

- Edit a `.sculta` script (syntax-coloured, JetBrainsMono Nerd Font when installed with adjustable font size), open and save files, or drop a file on the window
- Resizable/collapsible editor drawer (`Ctrl/Cmd+B` or drag the divider) and UI zoom (`80%`–`200%`, `Ctrl/Cmd` + `+`/`-`/`0`)
- Presets: Sculta examples plus two of the Duo Tesla stands
- **Run** (`Ctrl/Cmd+Enter`) and see every part in 3D
- Smooth, flat and wireframe shading
- Orbit (drag), pan (Shift+drag or right-drag), zoom (scroll), reset (double-click)
- Run log with part sizes, triangle counts and watertight check
- Export the scene as STEP, 3MF, STL, OBJ or GLB

Shortcuts: `Ctrl/Cmd+O` open, `Ctrl/Cmd+S` save, `Ctrl/Cmd+Shift+S` save as.
You can also start it with a file: `sculta-viewer path/to/model.sculta`.
Saved scripts can import files inside the script's own folder (relative paths resolve from the current working directory; unsaved scripts and presets disallow filesystem imports).

## Download

GitHub builds it whenever something under `sculta-viewer/` changes on `main`
(pushing only 3D models never starts a build). Get the newest build from the
[Sculta Viewer (latest)](https://github.com/nhth-mibu/3D-models/releases/tag/sculta-viewer-latest) release:

| Platform | File |
| --- | --- |
| macOS, Apple silicon | `sculta-viewer-macos-arm64.zip` (contains `Sculta Viewer.app`) |
| Windows x64 | `sculta-viewer-windows-x64.zip` |
| Linux x64 | `sculta-viewer-linux-x64.tar.gz` |

The apps aren't signed by Apple or Microsoft, so the first launch needs one extra step:

- **macOS:** right-click the app, choose Open, then Open again. Or run `xattr -dr com.apple.quarantine "Sculta Viewer.app"`.
- **Windows:** in the SmartScreen box, click *More info*, then *Run anyway*.

## Build it yourself

Needs Rust 1.88 or newer.

```sh
cd sculta-viewer
cargo run --release -- ../duo-tesla-stand/1-ledge-spacer/ledge-spacer.sculta
```

On Linux you need the usual desktop libraries (`libxkbcommon-x11-0`, and Vulkan or OpenGL drivers;
without a GPU it falls back to software rendering).

## How it works

The Sculta engine (`sculta-core`, `sculta-lang`) is linked in directly, pinned to a commit
in `Cargo.toml`. Scripts run on a background thread (with strict manifold checking enabled
by default and toggleable in the toolbar). When a GPU is available, the 3D viewport renders
directly on the GPU via `wgpu` (`src/gpu.rs` + `src/shader.wgsl`); on software-only systems
(`tiny-skia`), it automatically falls back to the CPU rasterizer (`src/render.rs`).

## Licence

GPL-3.0-or-later, the same as Sculta, which it links to.
