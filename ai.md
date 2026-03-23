# AI Agent Guide — Player

This file provides a detailed technical reference for AI agents exploring, understanding, modifying, or extending this codebase.

---

## Project Summary

**Player** is a minimal, portable video player for Windows written in Rust (edition 2024). It uses:

- **FLTK** (`fltk-rs` 1.5) for the GUI — a borderless, dark-themed window with custom title bar and SVG icons.
- **GStreamer** (`gstreamer-rs` 0.23) for all multimedia work — decoding, audio output, seeking, and thumbnail extraction.
- **Win32 API** (called directly via `unsafe extern "system"`) for native Windows behaviors: taskbar icon, maximize/restore detection, minimize/maximize/show window commands.
- **`std::sync::mpsc`** channels for communication between the FLTK UI thread and GStreamer worker threads.

Target platform: Windows (primary). Code compiles on other platforms but `window_win.rs` stubs out all Win32 calls via `#[cfg(not(target_os = "windows"))]`.

---

## Repository Layout

```
Player/
├── Cargo.toml              ← [package] + [dependencies]
├── package.bat             ← Packaging script: builds dist/ with exe + DLLs
├── .cargo/
│   └── config.toml         ← Env vars: LIBCLANG_PATH, GStreamer paths, PKG_CONFIG
├── assets/
│   ├── icons/              ← SVG button icons (play, pause, min, max, close, restore + hover variants)
│   └── img/                ← README screenshots
└── src/
    ├── main.rs             ← Entry point
    ├── ui.rs               ← All FLTK UI logic
    ├── video.rs            ← GStreamer workers
    ├── types.rs            ← Message enums for inter-thread communication
    └── window_win.rs       ← Win32 unsafe bindings
```

---

## Module-by-Module Reference

### `src/main.rs`

- Sets `GST_PLUGIN_PATH` to `<exe_dir>/lib/gstreamer-1.0` and clears `GST_PLUGIN_SYSTEM_PATH` so the distributed portable build uses only the bundled plugins.
- Calls `ui::run_app()`.
- `#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]` suppresses the console window in release builds.

---

### `src/types.rs`

Two enums used for mpsc channel messages:

```rust
pub enum ToUi {
    Frame(Vec<u8>, i32, i32),    // RGB bytes, width, height — main video frame
    Preview(Vec<u8>, i32, i32),  // RGB bytes, width, height — timeline hover preview
    Progress(f64, f64),          // current_sec, total_sec
    Status(String),              // status bar text
    Ended,                       // stream ended naturally
    Error(String),               // GStreamer error
}

pub enum ToWorker {
    PlayPause,      // toggle play/pause state
    Volume(f64),    // set volume (0.0–1.5)
    Seek(f64),      // seek to position in seconds
    Stop,           // shut down the pipeline
}
```

---

### `src/video.rs`

Two public functions, each meant to run in its own spawned thread.

#### `gst_worker(path, ui_tx, cmd_rx)`

Sets up the main GStreamer pipeline for playback:

1. `gst::init()` — initializes GStreamer.
2. Creates a `playbin` element.
3. Creates an `AppSink` with `video/x-raw, format=RGB` caps, max 2 buffers, drop=true.
4. Sets `AppSink` as `video-sink` and `autoaudiosink` as `audio-sink`.
5. Converts `path` to a `file://` URI via the `url` crate.
6. Enters a loop:
   - Drains `cmd_rx` for `ToWorker` commands.
   - Pops GStreamer bus messages (EOS → sends `ToUi::Ended`; Error → sends `ToUi::Error`).
   - Queries position/duration → sends `ToUi::Progress`.
   - Tries to pull a sample from AppSink → calls `extract_rgb_frame` → sends `ToUi::Frame` + `app::awake()`.
   - Sleeps 5 ms.
7. On exit: sets pipeline to `Null`.

#### `preview_worker(path, ui_tx, rx)`

Sets up a second GStreamer pipeline for timeline hover thumbnails:

1. Same structure as `gst_worker` but uses `fakesink` for audio (silent).
2. Pipeline stays in `Paused` state (no audio output, minimal CPU).
3. On each `f64` received from `rx` (seconds to seek to):
   - Drains `rx` to get the latest value.
   - Seeks to that position.
   - Tries up to 8 attempts using `try_pull_preroll` (80 ms) or `try_pull_sample` (35 ms).
   - Sends `ToUi::Preview` on success + `app::awake()`.

#### `extract_rgb_frame(sample) -> Result<(Vec<u8>, i32, i32), String>`

Private helper. Reads `VideoInfo` from sample caps, maps plane 0 of the frame, copies rows respecting stride, returns a packed RGB `Vec<u8>` plus width/height.

---

### `src/ui.rs`

All FLTK UI code lives here. Entry point: `pub fn run_app()`.

#### Window structure

| Widget | Type | Role |
|--------|------|------|
| `win` | `Window` | Root borderless window, 960×720 |
| `title_bar` | `Frame` | Custom draggable title bar (32 px tall) |
| `btn_min/max/close` | `Button` | Window control buttons with SVG icons + hover state |
| `video_frame` | `Frame` | Displays decoded RGB frames as `RgbImage` |
| `controls_bg` | `Frame` | Dark background for controls area (128 px tall) |
| `timeline` | `HorNiceSlider` | Seek bar (0.0–1.0, triggers on release) |
| `time_lbl` / `total_lbl` | `Frame` | Current / total time labels |
| `btn_open` | `Button` | Opens file dialog |
| `btn_play` | `Button` | Play/pause toggle with SVG icons |
| `vol_slider` | `HorNiceSlider` | Volume (0.0–1.5) |
| `status` | `Frame` | Status bar text (filename, errors) |
| `preview_frame` | `Frame` | 240×135 floating thumbnail on timeline hover |

#### Layout system

`relayout()` is called on every resize event and on a 50 ms timer. It recalculates all widget positions/sizes and redraws. The layout divides the window as:

- Top 32 px: title bar + window buttons.
- Middle: video frame (fills remaining space between title and controls).
- Bottom 128 px: controls area.

#### Thread management

When a file is opened:

1. If a worker is running, sends `ToWorker::Stop` via `cmd_tx`, joins the thread, sends a disconnect to the preview channel.
2. Spawns `gst_worker` thread with a new `(ui_tx, cmd_rx)` pair.
3. Spawns `preview_worker` thread with a new `(ui_tx_preview, preview_rx)` pair.
4. Registers a 20 ms repeating FLTK timer that drains `ui_rx`:
   - `ToUi::Frame` → calls `render_rgb_to_frame(&mut video_frame, ...)`.
   - `ToUi::Preview` → calls `render_rgb_to_frame(&mut preview_frame, ...)`.
   - `ToUi::Progress` → updates timeline value, time labels.
   - `ToUi::Status` → updates status label.
   - `ToUi::Ended` → resets UI to stopped state.
   - `ToUi::Error` → shows error in status label.

#### Timeline hover preview

`timeline.handle()` listens for `Event::Move`. On move:
- Calculates the hovered position in seconds.
- Positions `preview_frame` horizontally above the cursor.
- Sends the seconds value to `preview_tx`.
- Shows `preview_frame`.

On `Event::Leave`: hides `preview_frame`.

#### Window controls (Win32)

Drag on `title_bar` uses `app::event_x_root()` / `app::event_y_root()` to move the window. If maximized when drag starts, the window is restored first and the drag origin is recalculated proportionally to the window width.

`btn_min` → `ShowWindow(HWND, SW_MINIMIZE)`.  
`btn_max` → `ShowWindow(HWND, SW_MAXIMIZE)` or `SW_RESTORE` depending on `IsZoomed`.  
`btn_close` → `app::quit()`.

---

### `src/window_win.rs`

Three public functions, each with a Windows and a no-op stub:

| Function | Win32 API used | Purpose |
|----------|---------------|---------|
| `force_taskbar_button(win)` | `GetWindowLongPtrW`, `SetWindowLongPtrW`, `SetWindowPos` | Sets `WS_EX_APPWINDOW`, clears `WS_EX_TOOLWINDOW` so the borderless window appears in the taskbar |
| `show_window_native(win, cmd)` | `ShowWindow` | Maximize / minimize / restore |
| `is_maximized_native(win)` | `IsZoomed` | Returns true if the window is currently maximized |

All Win32 calls are `unsafe extern "system"` declared inline (no `windows-sys` crate dependency).

---

## Data Flow Diagram

```
User action (button, slider, keyboard)
         │
         ▼
   FLTK event handler (ui.rs)
         │
         ├─── cmd_tx.send(ToWorker::*)  ──────────────────────►  gst_worker thread
         │                                                               │
         ├─── preview_tx.send(f64)  ──────────────────────────►  preview_worker thread
         │                                                               │
         ◄─── ui_rx.recv() [20 ms timer]  ◄────── ui_tx.send(ToUi::*)  ◄┘
         │
         ▼
   Update FLTK widgets (video_frame, timeline, labels)
```

---

## Build Configuration

### `.cargo/config.toml`

```toml
[env]
LIBCLANG_PATH            = "C:\\Program Files\\LLVM\\bin"
GSTREAMER_1_0_ROOT_MSVC_X86_64 = "C:\\Program Files\\gstreamer\\1.0\\msvc_x86_64"
PKG_CONFIG_PATH          = "C:\\Program Files\\gstreamer\\1.0\\msvc_x86_64\\lib\\pkgconfig"
PKG_CONFIG_LIBDIR        = "C:\\Program Files\\gstreamer\\1.0\\msvc_x86_64\\lib\\pkgconfig"
```

These are required at compile time. `gstreamer-sys` uses `pkg-config` to locate GStreamer headers and `bindgen` (which needs `libclang`) to generate FFI bindings.

### Build commands

```bat
cargo build               :: debug
cargo build --release     :: optimized release
cargo build --release --target x86_64-win7-windows-msvc  :: Win7+ compatible
```

---

## Packaging

`package.bat` produces `dist\Player\` with:
- `Player.exe`
- `assets\` (icons + img)
- `lib\gstreamer-1.0\` with selected plugin DLLs (playback, app, matroska, isomp4, libav, wasapi, mediafoundation, d3d11, autodetect, etc.)
- GStreamer core DLLs + GLib/GObject/gio + FFmpeg DLLs in root
- MSVC CRT redist (`vcruntime140.dll`, `msvcp140.dll`)

At runtime, `main.rs::configure_gstreamer_plugin_path()` sets `GST_PLUGIN_PATH` to `<exe_dir>/lib/gstreamer-1.0` and blanks `GST_PLUGIN_SYSTEM_PATH` to prevent loading system-wide plugins.

---

## Key Design Decisions

| Decision | Rationale |
|----------|-----------|
| Borderless `Window` with custom title bar | Allows full dark theme styling; FLTK's native-bordered windows can't be styled consistently across Windows versions |
| `AppSink` with `video/x-raw, format=RGB` | Avoids any additional color conversion in Rust; FLTK's `RgbImage` accepts raw RGB8 directly |
| Separate `preview_worker` pipeline | Keeps the main pipeline's timing and buffering untouched; preview seeks happen in an isolated `Paused` pipeline |
| `app::awake()` after sending frames | FLTK's event loop is single-threaded; `awake()` wakes the main thread so it processes the new frame without polling |
| `mpsc` over `Arc<Mutex<>>` for state | Cleaner ownership model; the worker never needs to read back state it sent |
| SVG icons loaded at startup | SVGs scale cleanly at any DPI; loaded once, cloned per-button |
| `app::add_timeout3` at 50 ms | Detects maximize/restore state changes (Win32 `WM_SIZE` is consumed by FLTK before reaching Rust handlers) |

---

## Common Modification Points

### Add a new keyboard shortcut
Handle `Event::KeyDown` in `win.handle()` in `ui.rs`. Use `app::event_key()` to get the key.

### Add subtitle support
Add a `suburi` property to `playbin` or integrate a `textoverlay` element in a custom pipeline.

### Change the color theme
All colors are defined inline in `run_app()` via `Color::from_rgb(r, g, b)` calls. There is no theme struct; search for `from_rgb` in `ui.rs`.

### Add a playlist
Maintain a `Vec<PathBuf>` in UI state. On `ToUi::Ended`, advance the index and restart the workers with the next path.

### Change the preview thumbnail size
Modify the `preview_w` / `preview_h` constants in `relayout()` in `ui.rs`.

### Support drag-and-drop file opening
Handle `Event::DndDrop` / `Event::DndRelease` on `win` or `video_frame`. Use `app::event_text()` to get the dropped path.

---

## Dependencies

| Crate | Version | Used in |
|-------|---------|---------|
| `fltk` | 1.5.22 | `ui.rs` — all GUI widgets and events |
| `gstreamer` | 0.23 | `video.rs` — pipeline, bus, seek, state management |
| `gstreamer-app` | 0.23 | `video.rs` — `AppSink` for raw frame extraction |
| `gstreamer-video` | 0.23 | `video.rs` — `VideoInfo`, `VideoFrameRef`, plane data |
| `url` | 2.5 | `video.rs` — file path → `file://` URI conversion |

No async runtime is used. All concurrency is via `std::thread` and `std::sync::mpsc`.
