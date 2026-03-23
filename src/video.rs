use crate::types::{ToUi, ToWorker};
use fltk::app;
use gst_video::VideoFrameExt;
use gstreamer as gst;
use gstreamer::prelude::*;
use gstreamer_app as gst_app;
use gstreamer_video as gst_video;
use std::{sync::mpsc, thread, time::Duration};
use url::Url;

fn sec_to_clock_time(sec: f64) -> gst::ClockTime {
    let ns = (sec.max(0.0) * 1_000_000_000.0) as u64;
    gst::ClockTime::from_nseconds(ns)
}

fn extract_rgb_frame(sample: &gst::Sample) -> Result<(Vec<u8>, i32, i32), String> {
    let caps = sample
        .caps()
        .ok_or_else(|| "Sample sin caps de video".to_string())?;
    let info = gst_video::VideoInfo::from_caps(caps)
        .map_err(|e| format!("No se pudo leer VideoInfo: {e}"))?;

    let buffer = sample
        .buffer()
        .ok_or_else(|| "Sample sin buffer".to_string())?;
    let frame = gst_video::VideoFrameRef::from_buffer_ref_readable(buffer, &info)
        .map_err(|_| "No se pudo mapear frame de video".to_string())?;

    let width = info.width() as usize;
    let height = info.height() as usize;
    let row_len = width * 3;

    let plane = frame
        .plane_data(0)
        .map_err(|_| "No existe plane 0".to_string())?;
    let stride = frame.plane_stride()[0] as usize;

    let mut data = vec![0u8; row_len * height];
    for y in 0..height {
        let src_start = y * stride;
        let dst_start = y * row_len;
        data[dst_start..dst_start + row_len]
            .copy_from_slice(&plane[src_start..src_start + row_len]);
    }

    Ok((data, width as i32, height as i32))
}

pub fn gst_worker(
    path: String,
    ui_tx: mpsc::Sender<ToUi>,
    cmd_rx: mpsc::Receiver<ToWorker>,
) -> Result<(), String> {
    gst::init().map_err(|e| e.to_string())?;

    let playbin = gst::ElementFactory::make("playbin")
        .build()
        .map_err(|e| format!("No se pudo crear playbin: {e}"))?;

    let appsink = gst_app::AppSink::builder()
        .caps(
            &gst::Caps::builder("video/x-raw")
                .field("format", "RGB")
                .build(),
        )
        .max_buffers(2)
        .drop(true)
        .build();

    let video_sink = appsink.clone().upcast::<gst::Element>();
    playbin.set_property("video-sink", &video_sink);

    let audio_sink = gst::ElementFactory::make("autoaudiosink")
        .build()
        .map_err(|e| format!("No se pudo crear autoaudiosink: {e}"))?;
    playbin.set_property("audio-sink", &audio_sink);

    let uri = Url::from_file_path(&path)
        .map_err(|_| format!("Ruta invalida: {path}"))?
        .to_string();
    playbin.set_property("uri", &uri);

    let bus = playbin
        .bus()
        .ok_or_else(|| "No se pudo obtener bus de GStreamer".to_string())?;

    let mut playing = true;

    playbin
        .set_state(gst::State::Playing)
        .map_err(|e| format!("Error iniciando reproduccion: {e:?}"))?;
    ui_tx
        .send(ToUi::Status(format!("Reproduciendo: {path}")))
        .ok();

    'main_loop: loop {
        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                ToWorker::Stop => break 'main_loop,
                ToWorker::PlayPause => {
                    playing = !playing;
                    let state = if playing {
                        gst::State::Playing
                    } else {
                        gst::State::Paused
                    };
                    let _ = playbin.set_state(state);
                }
                ToWorker::Volume(v) => {
                    playbin.set_property("volume", v);
                }
                ToWorker::Seek(sec) => {
                    let _ = playbin.seek_simple(
                        gst::SeekFlags::FLUSH | gst::SeekFlags::KEY_UNIT,
                        sec_to_clock_time(sec),
                    );
                }
            }
        }

        while let Some(msg) = bus.pop() {
            use gst::MessageView;
            match msg.view() {
                MessageView::Eos(..) => {
                    ui_tx.send(ToUi::Ended).ok();
                    break 'main_loop;
                }
                MessageView::Error(err) => {
                    let src = err
                        .src()
                        .map(|s| s.path_string().to_string())
                        .unwrap_or_else(|| "pipeline".to_string());
                    ui_tx
                        .send(ToUi::Error(format!("{}: {}", src, err.error())))
                        .ok();
                    break 'main_loop;
                }
                _ => {}
            }
        }

        if let (Some(pos), Some(dur)) = (
            playbin.query_position::<gst::ClockTime>(),
            playbin.query_duration::<gst::ClockTime>(),
        ) {
            let cur = pos.nseconds() as f64 / 1_000_000_000.0;
            let tot = dur.nseconds() as f64 / 1_000_000_000.0;
            ui_tx.send(ToUi::Progress(cur, tot)).ok();
        }

        if let Some(sample) = appsink.try_pull_sample(gst::ClockTime::from_mseconds(10)) {
            if let Ok((data, w, h)) = extract_rgb_frame(&sample) {
                ui_tx.send(ToUi::Frame(data, w, h)).ok();
                app::awake();
            }
        }

        thread::sleep(Duration::from_millis(5));
    }

    let _ = playbin.set_state(gst::State::Null);
    Ok(())
}

pub fn preview_worker(
    path: String,
    ui_tx: mpsc::Sender<ToUi>,
    rx: mpsc::Receiver<f64>,
) -> Result<(), String> {
    gst::init().map_err(|e| e.to_string())?;

    let playbin = gst::ElementFactory::make("playbin")
        .build()
        .map_err(|e| format!("No se pudo crear playbin preview: {e}"))?;

    let appsink = gst_app::AppSink::builder()
        .caps(
            &gst::Caps::builder("video/x-raw")
                .field("format", "RGB")
                .build(),
        )
        .max_buffers(1)
        .drop(true)
        .build();

    let video_sink = appsink.clone().upcast::<gst::Element>();
    playbin.set_property("video-sink", &video_sink);

    let fake_audio = gst::ElementFactory::make("fakesink")
        .build()
        .map_err(|e| format!("No se pudo crear fakesink: {e}"))?;
    playbin.set_property("audio-sink", &fake_audio);

    let uri = Url::from_file_path(&path)
        .map_err(|_| format!("Ruta invalida: {path}"))?
        .to_string();
    playbin.set_property("uri", &uri);

    playbin
        .set_state(gst::State::Paused)
        .map_err(|e| format!("No se pudo iniciar preview en pause: {e:?}"))?;

    while let Ok(sec) = rx.recv() {
        let mut target = sec;
        while let Ok(next) = rx.try_recv() {
            target = next;
        }

        let _ = playbin.seek_simple(
            gst::SeekFlags::FLUSH | gst::SeekFlags::KEY_UNIT,
            sec_to_clock_time(target),
        );

        for _ in 0..8 {
            if let Some(sample) = appsink.try_pull_preroll(gst::ClockTime::from_mseconds(80)) {
                if let Ok((data, w, h)) = extract_rgb_frame(&sample) {
                    ui_tx.send(ToUi::Preview(data, w, h)).ok();
                    app::awake();
                    break;
                }
            }

            if let Some(sample) = appsink.try_pull_sample(gst::ClockTime::from_mseconds(35)) {
                if let Ok((data, w, h)) = extract_rgb_frame(&sample) {
                    ui_tx.send(ToUi::Preview(data, w, h)).ok();
                    app::awake();
                    break;
                }
            }
        }
    }

    let _ = playbin.set_state(gst::State::Null);
    Ok(())
}
