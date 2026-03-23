use crate::types::{ToUi, ToWorker};
use crate::video::{gst_worker, preview_worker};
use crate::window_win;
use fltk::{
    app,
    button::Button,
    dialog,
    enums::{Align, CallbackTrigger, Color, ColorDepth, Event, FrameType},
    frame::Frame,
    image::{RgbImage, SvgImage},
    prelude::*,
    valuator::HorNiceSlider,
    window::Window,
};
use std::{
    cell::RefCell,
    rc::Rc,
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};

fn format_time(sec: f64) -> String {
    let sec = if sec.is_nan() || sec < 0.0 { 0.0 } else { sec };
    let mins = (sec / 60.0) as u32;
    let secs = (sec % 60.0) as u32;
    format!("{:02}:{:02}", mins, secs)
}

fn load_button_icon(path: &str, w: i32, h: i32) -> Option<SvgImage> {
    let mut img = SvgImage::load(path).ok()?;
    img.scale(w, h, true, true);
    Some(img)
}

fn apply_button_icon(btn: &mut Button, icon: &Option<SvgImage>, fallback: &str) {
    btn.set_label("");
    if let Some(img) = icon {
        btn.set_image_scaled(Some(img.clone()));
        btn.set_align(Align::Center | Align::Inside);
    } else {
        btn.set_label(fallback);
        btn.set_align(Align::Center | Align::Inside);
    }
}

fn apply_title_icon(btn: &mut Button, icon: &Option<SvgImage>, fallback: &str) {
    btn.set_label("");
    if let Some(img) = icon {
        btn.set_image_scaled(Some(img.clone()));
        btn.set_align(Align::Center | Align::Inside);
    } else {
        btn.set_label(fallback);
        btn.set_align(Align::Center | Align::Inside);
    }
}

fn apply_max_icon_for_state(
    btn: &mut Button,
    is_maximized: bool,
    is_hovered: bool,
    max_icon: &Option<SvgImage>,
    max_icon_hover: &Option<SvgImage>,
    restore_icon: &Option<SvgImage>,
    restore_icon_hover: &Option<SvgImage>,
) {
    if is_maximized {
        if is_hovered {
            apply_title_icon(btn, restore_icon_hover, "[]");
        } else {
            apply_title_icon(btn, restore_icon, "[]");
        }
    } else if is_hovered {
        apply_title_icon(btn, max_icon_hover, "[]");
    } else {
        apply_title_icon(btn, max_icon, "[]");
    }
}

fn render_rgb_to_frame(frame: &mut Frame, data: &[u8], w: i32, h: i32) {
    if let Ok(mut img) = RgbImage::new(data, w, h, ColorDepth::Rgb8) {
        let fw = frame.w() as f64;
        let fh = frame.h() as f64;
        if fw > 0.0 && fh > 0.0 && w > 0 && h > 0 {
            let scale = (fw / w as f64).min(fh / h as f64);
            let sw = (w as f64 * scale).round() as i32;
            let sh = (h as f64 * scale).round() as i32;
            img.scale(sw, sh, false, true);
        }
        frame.set_image(Some(img));
        frame.redraw();
    }
}

fn relayout(
    win: &Window,
    title_bar: &mut Frame,
    btn_min: &mut Button,
    btn_max: &mut Button,
    btn_close: &mut Button,
    video_frame: &mut Frame,
    controls_bg: &mut Frame,
    time_lbl: &mut Frame,
    timeline: &mut HorNiceSlider,
    total_lbl: &mut Frame,
    btn_open: &mut Button,
    btn_play: &mut Button,
    vol_label: &mut Frame,
    vol_slider: &mut HorNiceSlider,
    status: &mut Frame,
    preview_frame: &mut Frame,
) {
    let w = win.w().max(700);
    let h = win.h().max(460);

    let title_h = 32;
    let edge = 10;
    let controls_h = 128;

    title_bar.resize(0, 0, w, title_h);

    let btn_w = 46;
    let btn_h = 32;
    let btn_y = 0;
    btn_close.resize(w - btn_w, btn_y, btn_w, btn_h);
    btn_max.resize(w - btn_w * 2, btn_y, btn_w, btn_h);
    btn_min.resize(w - btn_w * 3, btn_y, btn_w, btn_h);

    let controls_y = (h - controls_h).max(title_h + 100);
    let video_y = title_h + 4;
    let video_h = (controls_y - video_y - 6).max(120);

    video_frame.resize(edge, video_y, (w - edge * 2).max(120), video_h);

    controls_bg.resize(0, controls_y, w, h - controls_y);

    let row1_y = controls_y + 6;
    time_lbl.resize(10, row1_y, 60, 24);
    timeline.resize(72, row1_y + 2, (w - 144).max(80), 20);
    total_lbl.resize(w - 70, row1_y, 60, 24);

    let row2_y = controls_y + 42;
    btn_open.resize(10, row2_y, 100, 36);
    btn_play.resize(120, row2_y + 1, 48, 36);
    vol_label.resize(178, row2_y, 38, 36);
    vol_slider.resize(218, row2_y + 12, 130, 14);
    status.resize(362, row2_y, (w - 372).max(100), 36);

    let preview_w = 240;
    let preview_h = 135;
    preview_frame.resize(
        preview_frame.x(),
        (timeline.y() - preview_h - 8).max(10),
        preview_w,
        preview_h,
    );
    let min_x = 10;
    let max_x = (w - preview_w - 10).max(min_x);
    let px = preview_frame.x().clamp(min_x, max_x);
    preview_frame.set_pos(px, preview_frame.y());

    // Explicit redraw to prevent disappearing elements on OS scale/resize actions
    title_bar.redraw();
    btn_min.redraw();
    btn_max.redraw();
    btn_close.redraw();
    controls_bg.redraw();
    video_frame.redraw();
}

pub fn run_app() {
    let app = app::App::default();

    let play_icon = load_button_icon("assets/icons/play.svg", 32, 32);
    let pause_icon = load_button_icon("assets/icons/pause.svg", 32, 32);
    let min_icon = load_button_icon("assets/icons/window-min.svg", 32, 32);
    let max_icon = load_button_icon("assets/icons/window-max.svg", 32, 32);
    let restore_icon = load_button_icon("assets/icons/window-restore.svg", 32, 32);
    let close_icon = load_button_icon("assets/icons/window-close.svg", 32, 32);
    let min_icon_hover = load_button_icon("assets/icons/window-min-hover.svg", 32, 32);
    let max_icon_hover = load_button_icon("assets/icons/window-max-hover.svg", 32, 32);
    let restore_icon_hover = load_button_icon("assets/icons/window-restore-hover.svg", 32, 32);
    let close_icon_hover = load_button_icon("assets/icons/window-close-hover.svg", 32, 32);

    app::set_background_color(18, 18, 24);
    app::set_background2_color(26, 26, 35);
    app::set_foreground_color(220, 220, 230);
    app::set_selection_color(80, 120, 220);

    let mut win = Window::default().with_size(960, 720).with_label("Player");
    win.set_border(false);
    win.make_resizable(true);
    win.set_color(Color::from_rgb(18, 18, 24));

    let mut title_bar = Frame::new(0, 0, 960, 32, "  Player");
    title_bar.set_frame(FrameType::FlatBox);
    title_bar.set_color(Color::from_rgb(28, 28, 38));
    title_bar.set_label_color(Color::from_rgb(210, 210, 230));
    title_bar.set_align(Align::Left | Align::Inside);

    let mut btn_min = Button::new(822, 0, 46, 32, "_");
    btn_min.set_frame(FrameType::FlatBox);
    btn_min.set_color(Color::from_rgb(42, 42, 56));
    btn_min.set_label_color(Color::from_rgb(220, 220, 230));
    apply_title_icon(&mut btn_min, &min_icon, "-");

    let mut btn_max = Button::new(868, 0, 46, 32, "[]");
    btn_max.set_frame(FrameType::FlatBox);
    btn_max.set_color(Color::from_rgb(42, 42, 56));
    btn_max.set_label_color(Color::from_rgb(220, 220, 230));
    apply_max_icon_for_state(
        &mut btn_max,
        false,
        false,
        &max_icon,
        &max_icon_hover,
        &restore_icon,
        &restore_icon_hover,
    );

    let mut btn_close = Button::new(914, 0, 46, 32, "X");
    btn_close.set_frame(FrameType::FlatBox);
    btn_close.set_color(Color::from_rgb(150, 50, 60));
    btn_close.set_label_color(Color::from_rgb(245, 245, 245));
    apply_title_icon(&mut btn_close, &close_icon, "X");

    btn_min.handle({
        let icon_normal = min_icon.clone();
        let icon_hover = min_icon_hover.clone();
        move |b, ev| match ev {
            Event::Enter => {
                b.set_color(Color::from_rgb(66, 66, 88));
                apply_title_icon(b, &icon_hover, "-");
                b.redraw();
                true
            }
            Event::Leave => {
                b.set_color(Color::from_rgb(42, 42, 56));
                apply_title_icon(b, &icon_normal, "-");
                b.redraw();
                true
            }
            _ => false,
        }
    });

    let max_btn_hover = Rc::new(RefCell::new(false));

    btn_max.handle({
        let w = win.clone();
        let icon_normal = max_icon.clone();
        let icon_hover = max_icon_hover.clone();
        let restore_normal = restore_icon.clone();
        let restore_hover = restore_icon_hover.clone();
        let hover_state = max_btn_hover.clone();
        move |b, ev| match ev {
            Event::Enter => {
                *hover_state.borrow_mut() = true;
                b.set_color(Color::from_rgb(66, 66, 88));
                let is_maximized = window_win::is_maximized_native(&w);
                apply_max_icon_for_state(
                    b,
                    is_maximized,
                    true,
                    &icon_normal,
                    &icon_hover,
                    &restore_normal,
                    &restore_hover,
                );
                b.redraw();
                true
            }
            Event::Leave => {
                *hover_state.borrow_mut() = false;
                b.set_color(Color::from_rgb(42, 42, 56));
                let is_maximized = window_win::is_maximized_native(&w);
                apply_max_icon_for_state(
                    b,
                    is_maximized,
                    false,
                    &icon_normal,
                    &icon_hover,
                    &restore_normal,
                    &restore_hover,
                );
                b.redraw();
                true
            }
            _ => false,
        }
    });

    btn_close.handle({
        let icon_normal = close_icon.clone();
        let icon_hover = close_icon_hover.clone();
        move |b, ev| match ev {
            Event::Enter => {
                b.set_color(Color::from_rgb(196, 66, 82));
                apply_title_icon(b, &icon_hover, "X");
                b.redraw();
                true
            }
            Event::Leave => {
                b.set_color(Color::from_rgb(150, 50, 60));
                apply_title_icon(b, &icon_normal, "X");
                b.redraw();
                true
            }
            _ => false,
        }
    });

    let mut video_frame = Frame::new(10, 36, 940, 554, "");
    video_frame.set_color(Color::from_rgb(0, 0, 0));
    video_frame.set_frame(FrameType::FlatBox);

    let mut controls_bg = Frame::new(0, 592, 960, 128, "");
    controls_bg.set_frame(FrameType::FlatBox);
    controls_bg.set_color(Color::from_rgb(22, 22, 30));

    let mut time_lbl = Frame::new(10, 598, 60, 24, "00:00");
    time_lbl.set_label_color(Color::from_rgb(180, 180, 200));
    time_lbl.set_frame(FrameType::NoBox);

    let mut timeline = HorNiceSlider::new(72, 600, 816, 20, "");
    timeline.set_bounds(0.0, 1.0);
    timeline.set_trigger(CallbackTrigger::Release);
    timeline.set_color(Color::from_rgb(50, 50, 65));
    timeline.set_selection_color(Color::from_rgb(80, 120, 220));

    let mut total_lbl = Frame::new(890, 598, 60, 24, "00:00");
    total_lbl.set_label_color(Color::from_rgb(180, 180, 200));
    total_lbl.set_frame(FrameType::NoBox);

    let mut btn_open = Button::new(10, 634, 100, 36, "@fileopen  Abrir");
    btn_open.set_color(Color::from_rgb(40, 100, 200));
    btn_open.set_selection_color(Color::from_rgb(60, 130, 240));
    btn_open.set_label_color(Color::from_rgb(240, 240, 255));
    btn_open.set_frame(FrameType::RFlatBox);

    let mut btn_play = Button::new(120, 634, 48, 36, "");
    btn_play.set_color(Color::from_rgb(35, 35, 50));
    btn_play.set_selection_color(Color::from_rgb(60, 130, 240));
    btn_play.set_label_color(Color::from_rgb(100, 180, 255));
    btn_play.set_frame(FrameType::RFlatBox);
    btn_play.set_align(Align::Center | Align::Inside);
    apply_button_icon(&mut btn_play, &pause_icon, "||");

    let mut vol_label = Frame::new(178, 634, 38, 36, "Vol:");
    vol_label.set_label_color(Color::from_rgb(140, 140, 170));
    vol_label.set_frame(FrameType::NoBox);
    vol_label.set_align(Align::Center);

    let mut vol_slider = HorNiceSlider::new(218, 646, 130, 14, "");
    vol_slider.set_bounds(0.0, 1.5);
    vol_slider.set_value(1.0);
    vol_slider.set_color(Color::from_rgb(50, 50, 65));
    vol_slider.set_selection_color(Color::from_rgb(80, 120, 220));

    let mut status = Frame::new(362, 634, 590, 36, "Esperando archivo...");
    status.set_label_color(Color::from_rgb(120, 120, 160));
    status.set_frame(FrameType::NoBox);
    status.set_align(Align::Left | Align::Inside);

    let mut preview_frame = Frame::new(72, 455, 240, 135, "");
    preview_frame.set_frame(FrameType::BorderBox);
    preview_frame.set_color(Color::from_rgb(6, 6, 12));
    preview_frame.hide();

    relayout(
        &win,
        &mut title_bar,
        &mut btn_min,
        &mut btn_max,
        &mut btn_close,
        &mut video_frame,
        &mut controls_bg,
        &mut time_lbl,
        &mut timeline,
        &mut total_lbl,
        &mut btn_open,
        &mut btn_play,
        &mut vol_label,
        &mut vol_slider,
        &mut status,
        &mut preview_frame,
    );

    win.make_resizable(true);
    win.end();
    win.show();
    window_win::force_taskbar_button(&win);

    app::add_timeout3(0.05, {
        let mut win_r = win.clone();
        let mut title_bar = title_bar.clone();
        let mut btn_min = btn_min.clone();
        let mut btn_max = btn_max.clone();
        let mut btn_close = btn_close.clone();
        let mut video_frame = video_frame.clone();
        let mut controls_bg = controls_bg.clone();
        let mut time_lbl = time_lbl.clone();
        let mut timeline = timeline.clone();
        let mut total_lbl = total_lbl.clone();
        let mut btn_open = btn_open.clone();
        let mut btn_play = btn_play.clone();
        let mut vol_label = vol_label.clone();
        let mut vol_slider = vol_slider.clone();
        let mut status = status.clone();
        let mut preview_frame = preview_frame.clone();
        let mut last_w = win_r.w();
        let mut last_h = win_r.h();
        let mut last_maximized = window_win::is_maximized_native(&win_r);
        let max_icon = max_icon.clone();
        let max_icon_hover = max_icon_hover.clone();
        let restore_icon = restore_icon.clone();
        let restore_icon_hover = restore_icon_hover.clone();
        let max_btn_hover = max_btn_hover.clone();

        move |handle| {
            let w = win_r.w();
            let h = win_r.h();
            let is_maximized = window_win::is_maximized_native(&win_r);
            if w != last_w || h != last_h || is_maximized != last_maximized {
                relayout(
                    &win_r,
                    &mut title_bar,
                    &mut btn_min,
                    &mut btn_max,
                    &mut btn_close,
                    &mut video_frame,
                    &mut controls_bg,
                    &mut time_lbl,
                    &mut timeline,
                    &mut total_lbl,
                    &mut btn_open,
                    &mut btn_play,
                    &mut vol_label,
                    &mut vol_slider,
                    &mut status,
                    &mut preview_frame,
                );
                btn_min.show();
                btn_max.show();
                btn_close.show();
                title_bar.show();
                apply_max_icon_for_state(
                    &mut btn_max,
                    is_maximized,
                    *max_btn_hover.borrow(),
                    &max_icon,
                    &max_icon_hover,
                    &restore_icon,
                    &restore_icon_hover,
                );
                win_r.redraw();
                last_w = w;
                last_h = h;
                last_maximized = is_maximized;
            }
            app::repeat_timeout3(0.05, handle);
        }
    });

    win.handle({
        let mut title_bar = title_bar.clone();
        let mut btn_min = btn_min.clone();
        let mut btn_max = btn_max.clone();
        let mut btn_close = btn_close.clone();
        let mut video_frame = video_frame.clone();
        let mut controls_bg = controls_bg.clone();
        let mut time_lbl = time_lbl.clone();
        let mut timeline = timeline.clone();
        let mut total_lbl = total_lbl.clone();
        let mut btn_open = btn_open.clone();
        let mut btn_play = btn_play.clone();
        let mut vol_label = vol_label.clone();
        let mut vol_slider = vol_slider.clone();
        let mut status = status.clone();
        let mut preview_frame = preview_frame.clone();

        move |w, ev| match ev {
            Event::Resize => {
                relayout(
                    w,
                    &mut title_bar,
                    &mut btn_min,
                    &mut btn_max,
                    &mut btn_close,
                    &mut video_frame,
                    &mut controls_bg,
                    &mut time_lbl,
                    &mut timeline,
                    &mut total_lbl,
                    &mut btn_open,
                    &mut btn_play,
                    &mut vol_label,
                    &mut vol_slider,
                    &mut status,
                    &mut preview_frame,
                );
                preview_frame.set_image(Option::<RgbImage>::None);
                preview_frame.hide();
                w.redraw();
                true
            }
            _ => false,
        }
    });

    btn_min.set_callback({
        let w = win.clone();
        move |_| {
            #[cfg(target_os = "windows")]
            {
                const SW_MINIMIZE: i32 = 6;
                window_win::show_window_native(&w, SW_MINIMIZE);
            }
            #[cfg(not(target_os = "windows"))]
            {
                let mut w = w.clone();
                w.iconize();
            }
        }
    });

    btn_max.set_callback({
        let w = win.clone();
        let mut btn = btn_max.clone();
        let max_icon = max_icon.clone();
        let max_icon_hover = max_icon_hover.clone();
        let restore_icon = restore_icon.clone();
        let restore_icon_hover = restore_icon_hover.clone();
        let max_btn_hover = max_btn_hover.clone();
        move |_| {
            #[cfg(target_os = "windows")]
            {
                const SW_MAXIMIZE: i32 = 3;
                const SW_RESTORE: i32 = 9;
                if window_win::is_maximized_native(&w) {
                    window_win::show_window_native(&w, SW_RESTORE);
                } else {
                    window_win::show_window_native(&w, SW_MAXIMIZE);
                }

                let is_maximized = window_win::is_maximized_native(&w);
                apply_max_icon_for_state(
                    &mut btn,
                    is_maximized,
                    *max_btn_hover.borrow(),
                    &max_icon,
                    &max_icon_hover,
                    &restore_icon,
                    &restore_icon_hover,
                );
                btn.redraw();
            }
            #[cfg(not(target_os = "windows"))]
            {
                let mut w = w.clone();
                if w.fullscreen_active() {
                    w.fullscreen_off(100, 100, 960, 720);
                } else {
                    w.fullscreen();
                }

                apply_max_icon_for_state(
                    &mut btn,
                    w.fullscreen_active(),
                    *max_btn_hover.borrow(),
                    &max_icon,
                    &max_icon_hover,
                    &restore_icon,
                    &restore_icon_hover,
                );
                btn.redraw();
            }
        }
    });

    btn_close.set_callback(move |_| {
        app::quit();
    });

    title_bar.handle({
        let mut w = win.clone();
        let mut start_x = 0;
        let mut start_y = 0;
        let mut win_x = 0;
        let mut win_y = 0;
        let mut start_local_x = 0;
        let mut drag_restored = false;
        move |_, ev| match ev {
            Event::Push => {
                start_x = app::event_x_root();
                start_y = app::event_y_root();
                win_x = w.x();
                win_y = w.y();
                start_local_x = app::event_x();
                drag_restored = false;
                true
            }
            Event::Released => {
                if app::event_clicks() {
                    #[cfg(target_os = "windows")]
                    {
                        const SW_MAXIMIZE: i32 = 3;
                        const SW_RESTORE: i32 = 9;
                        if window_win::is_maximized_native(&w) {
                            window_win::show_window_native(&w, SW_RESTORE);
                        } else {
                            window_win::show_window_native(&w, SW_MAXIMIZE);
                        }
                    }
                    true
                } else {
                    false
                }
            }
            Event::Drag => {
                #[cfg(target_os = "windows")]
                {
                    if window_win::is_maximized_native(&w) && !drag_restored {
                        const SW_RESTORE: i32 = 9;
                        let max_w = w.w().max(1);
                        let click_ratio = (start_local_x as f64 / max_w as f64).clamp(0.0, 1.0);
                        window_win::show_window_native(&w, SW_RESTORE);
                        app::flush();

                        let restored_w = w.w().max(1);
                        let nx = app::event_x_root() - (click_ratio * restored_w as f64).round() as i32;
                        let ny = app::event_y_root() - 14;
                        w.set_pos(nx, ny);

                        start_x = app::event_x_root();
                        start_y = app::event_y_root();
                        win_x = w.x();
                        win_y = w.y();
                        drag_restored = true;
                    }
                }

                let dx = app::event_x_root() - start_x;
                let dy = app::event_y_root() - start_y;
                w.set_pos(win_x + dx, win_y + dy);
                true
            }
            _ => false,
        }
    });

    let total_time = Arc::new(Mutex::new(0.0f64));
    let is_scrubbing = Arc::new(Mutex::new(false));
    let is_playing_btn = Rc::new(RefCell::new(true));
    let (ui_tx, ui_rx) = mpsc::channel::<ToUi>();
    let worker_ctrl = Rc::new(RefCell::new(None::<mpsc::Sender<ToWorker>>));
    let preview_ctrl = Rc::new(RefCell::new(None::<mpsc::Sender<f64>>));
    let last_hover_request = Rc::new(RefCell::new(Instant::now()));
    let last_preview_sec = Rc::new(RefCell::new(-1.0f64));
    let preview_ready = Arc::new(Mutex::new(false));

    let wc_open = worker_ctrl.clone();
    let pc_open = preview_ctrl.clone();
    let preview_ready_open = preview_ready.clone();
    let tx_open = ui_tx.clone();
    btn_open.set_callback(move |_| {
        let mut chooser = dialog::NativeFileChooser::new(dialog::FileDialogType::BrowseFile);
        chooser.set_filter("Video\t*.{mp4,mkv,avi,mov,webm}");
        chooser.show();

        let path = chooser.filename();
        if path.as_os_str().is_empty() {
            return;
        }

        *preview_ready_open.lock().unwrap() = false;

        if let Some(tx) = wc_open.borrow().as_ref() {
            tx.send(ToWorker::Stop).ok();
        }
        *pc_open.borrow_mut() = None;

        let (wtx, wrx) = mpsc::channel();
        let (ptx, prx) = mpsc::channel();
        *wc_open.borrow_mut() = Some(wtx);
        *pc_open.borrow_mut() = Some(ptx);

        let path_str = path.to_string_lossy().to_string();
        let path_str_preview = path_str.clone();
        let ui_thread_tx = tx_open.clone();
        let ui_preview_tx = tx_open.clone();
        thread::spawn(move || {
            if let Err(err) = gst_worker(path_str, ui_thread_tx.clone(), wrx) {
                ui_thread_tx.send(ToUi::Error(err)).ok();
            }
        });
        thread::spawn(move || {
            if let Err(err) = preview_worker(path_str_preview, ui_preview_tx.clone(), prx) {
                ui_preview_tx.send(ToUi::Error(err)).ok();
            }
        });
    });

    let wc_play = worker_ctrl.clone();
    let play_icon_cb = play_icon.clone();
    let pause_icon_cb = pause_icon.clone();
    let play_state_cb = is_playing_btn.clone();
    btn_play.set_callback(move |btn| {
        if let Some(tx) = wc_play.borrow().as_ref() {
            tx.send(ToWorker::PlayPause).ok();
            let mut playing = play_state_cb.borrow_mut();
            *playing = !*playing;
            if *playing {
                apply_button_icon(btn, &pause_icon_cb, "||");
            } else {
                apply_button_icon(btn, &play_icon_cb, ">|");
            }
        }
    });

    let wc_volume = worker_ctrl.clone();
    vol_slider.set_callback(move |s| {
        if let Some(tx) = wc_volume.borrow().as_ref() {
            tx.send(ToWorker::Volume(s.value())).ok();
        }
    });

    let wc_seek = worker_ctrl.clone();
    let pc_seek = preview_ctrl.clone();
    let tt_seek = total_time.clone();
    let scrub_seek = is_scrubbing.clone();
    let hover_seek = last_hover_request.clone();
    let last_sec_seek = last_preview_sec.clone();
    let preview_ready_seek = preview_ready.clone();
    let mut preview_hover = preview_frame.clone();
    timeline.handle(move |s, ev| match ev {
        Event::Push => {
            *scrub_seek.lock().unwrap() = true;
            let pct = ((app::event_x() - s.x()) as f64 / s.width() as f64).clamp(0.0, 1.0);
            s.set_value(pct);

            let max_sec = *tt_seek.lock().unwrap();
            if max_sec > 0.0 {
                let sec = pct * max_sec;
                if let Some(tx) = pc_seek.borrow().as_ref() {
                    let should_send = (sec - *last_sec_seek.borrow()).abs() >= 0.20;
                    if should_send {
                        tx.send(sec).ok();
                        *hover_seek.borrow_mut() = Instant::now();
                        *last_sec_seek.borrow_mut() = sec;
                    }
                }
            }
            true
        }
        Event::Drag => {
            let pct = ((app::event_x() - s.x()) as f64 / s.width() as f64).clamp(0.0, 1.0);
            s.set_value(pct);

            let max_sec = *tt_seek.lock().unwrap();
            if max_sec > 0.0 {
                let sec = pct * max_sec;
                if let Some(tx) = pc_seek.borrow().as_ref() {
                    let send_now = hover_seek.borrow().elapsed() >= Duration::from_millis(110);
                    let changed = (sec - *last_sec_seek.borrow()).abs() >= 0.20;
                    if send_now && changed {
                        tx.send(sec).ok();
                        *hover_seek.borrow_mut() = Instant::now();
                        *last_sec_seek.borrow_mut() = sec;
                    }
                }
            }

            let mut px = app::event_x() - preview_hover.w() / 2;
            let win_w = s.window().map(|w| w.w()).unwrap_or(960);
            let min_x = 10;
            let max_x = (win_w - preview_hover.w() - 10).max(min_x);
            if px < min_x {
                px = min_x;
            }
            if px > max_x {
                px = max_x;
            }
            let py = (s.y() - preview_hover.h() - 8).max(10);
            if px != preview_hover.x() || py != preview_hover.y() {
                preview_hover.set_pos(px, py);
            }
            if *preview_ready_seek.lock().unwrap() && !preview_hover.visible() {
                preview_hover.show();
            }
            true
        }
        Event::Move | Event::Enter => {
            let max_sec = *tt_seek.lock().unwrap();
            if max_sec > 0.0 {
                let pct = ((app::event_x() - s.x()) as f64 / s.width() as f64).clamp(0.0, 1.0);
                let sec = pct * max_sec;
                if let Some(tx) = pc_seek.borrow().as_ref() {
                    let send_now = hover_seek.borrow().elapsed() >= Duration::from_millis(110);
                    let changed = (sec - *last_sec_seek.borrow()).abs() >= 0.20;
                    if send_now && changed {
                        tx.send(sec).ok();
                        *hover_seek.borrow_mut() = Instant::now();
                        *last_sec_seek.borrow_mut() = sec;
                    }
                }

                let mut px = app::event_x() - preview_hover.w() / 2;
                let win_w = s.window().map(|w| w.w()).unwrap_or(960);
                let min_x = 10;
                let max_x = (win_w - preview_hover.w() - 10).max(min_x);
                if px < min_x {
                    px = min_x;
                }
                if px > max_x {
                    px = max_x;
                }
                let py = (s.y() - preview_hover.h() - 8).max(10);
                if px != preview_hover.x() || py != preview_hover.y() {
                    preview_hover.set_pos(px, py);
                }
                if *preview_ready_seek.lock().unwrap() && !preview_hover.visible() {
                    preview_hover.show();
                }
            }
            true
        }
        Event::Released => {
            let max_sec = *tt_seek.lock().unwrap();
            if max_sec > 0.0 {
                let sec = s.value().clamp(0.0, 1.0) * max_sec;
                if let Some(tx) = wc_seek.borrow().as_ref() {
                    tx.send(ToWorker::Seek(sec)).ok();
                }
            }
            preview_hover.hide();
            *scrub_seek.lock().unwrap() = false;
            true
        }
        Event::Leave => {
            preview_hover.hide();
            *scrub_seek.lock().unwrap() = false;
            true
        }
        _ => false,
    });

    let ui_rx_rc = Rc::new(RefCell::new(ui_rx));
    let ui_rx_t = ui_rx_rc.clone();
    let tt_ui = total_time.clone();
    let scrub_ui = is_scrubbing.clone();
    let preview_ready_ui = preview_ready.clone();
    let last_video_frame_data = Rc::new(RefCell::new(None::<(Vec<u8>, i32, i32)>));
    let last_video_frame_data_ui = last_video_frame_data.clone();
    let mut video_frame_ui = video_frame.clone();
    let mut preview_frame_ui = preview_frame.clone();
    let mut timeline_ui = timeline.clone();
    let mut time_lbl_ui = time_lbl.clone();
    let mut total_lbl_ui = total_lbl.clone();
    let mut status_ui = status.clone();
    let mut last_vw = video_frame_ui.w();
    let mut last_vh = video_frame_ui.h();

    app::add_timeout3(0.016, move |handle| {
        let mut last_frame: Option<(Vec<u8>, i32, i32)> = None;
        let mut last_preview: Option<(Vec<u8>, i32, i32)> = None;
        let mut last_progress: Option<(f64, f64)> = None;
        let mut last_status: Option<String> = None;

        {
            let rx = ui_rx_t.borrow();
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    ToUi::Frame(d, w, h) => last_frame = Some((d, w, h)),
                    ToUi::Preview(d, w, h) => last_preview = Some((d, w, h)),
                    ToUi::Progress(c, t) => last_progress = Some((c, t)),
                    ToUi::Status(s) => last_status = Some(s),
                    ToUi::Ended => last_status = Some("Video finalizado".to_string()),
                    ToUi::Error(e) => last_status = Some(format!("Fallo: {e}")),
                }
            }
        }

        if let Some((data, w, h)) = last_frame {
            *last_video_frame_data_ui.borrow_mut() = Some((data.clone(), w, h));
            render_rgb_to_frame(&mut video_frame_ui, &data, w, h);
        } else {
            let vw = video_frame_ui.w();
            let vh = video_frame_ui.h();
            if (vw != last_vw || vh != last_vh)
                && let Some((data, w, h)) = last_video_frame_data_ui.borrow().as_ref()
            {
                render_rgb_to_frame(&mut video_frame_ui, data, *w, *h);
            }
            last_vw = vw;
            last_vh = vh;
        }

        if let Some((data, w, h)) = last_preview {
            if let Ok(mut img) = RgbImage::new(&data, w, h, ColorDepth::Rgb8) {
                let fw = preview_frame_ui.w() as f64;
                let fh = preview_frame_ui.h() as f64;
                if fw > 0.0 && fh > 0.0 && w > 0 && h > 0 {
                    let scale = (fw / w as f64).min(fh / h as f64);
                    let sw = (w as f64 * scale).round() as i32;
                    let sh = (h as f64 * scale).round() as i32;
                    img.scale(sw, sh, false, true);
                }
                preview_frame_ui.set_image(Some(img));
                *preview_ready_ui.lock().unwrap() = true;
                preview_frame_ui.redraw();
            }
        }

        if let Some((cur, tot)) = last_progress {
            *tt_ui.lock().unwrap() = tot;
            time_lbl_ui.set_label(&format_time(cur));
            total_lbl_ui.set_label(&format_time(tot));
            if tot > 0.0 && !*scrub_ui.lock().unwrap() {
                timeline_ui.set_value((cur / tot).clamp(0.0, 1.0));
            }
        }

        if let Some(s) = last_status {
            status_ui.set_label(&s);
        }

        app::repeat_timeout3(0.016, handle);
    });

    app.run().unwrap();
}
