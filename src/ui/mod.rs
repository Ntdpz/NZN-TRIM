pub(crate) mod theme;
mod timeline;

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use eframe::egui::{
    self, Align, Button, Color32, ColorImage, Context, Frame, Layout, RichText, Stroke,
    TextureHandle, TextureOptions, Ui, vec2,
};
use nzn_trim::{
    core::{CANCELLED, Worker},
    media::{
        Tools, extension,
        playback::{self, Playback, StoppingPlayback},
    },
    models::{Exported, Range, Video},
    utils::{parse_time, size, time},
};

use self::{theme::Palette, timeline::Timeline};

const PREVIEW_DEBOUNCE: Duration = Duration::from_millis(165);

pub fn brand_mark() -> image::RgbaImage {
    image::load_from_memory_with_format(
        include_bytes!("../../assets/nzn-trim-owl-256.png"),
        image::ImageFormat::Png,
    )
    .expect("bundled NZN-TRIM mark")
    .thumbnail(128, 128)
    .into_rgba8()
}

struct ExportJob {
    worker: Worker<Exported>,
    processed: Arc<AtomicU64>,
    started: Instant,
    duration: f64,
}

pub struct App {
    #[cfg(windows)]
    updater: crate::update::Updater,
    #[cfg(windows)]
    first_frame: bool,
    tools: Result<Tools, String>,
    p: Palette,
    dark: bool,
    logo: TextureHandle,
    video: Option<Video>,
    importing: Option<Worker<Video>>,
    preview: Option<Worker<image::RgbaImage>>,
    playback: Option<Playback>,
    stopping_playback: Option<StoppingPlayback>,
    resume_playback: bool,
    pending_preview: Option<Instant>,
    frame: Option<TextureHandle>,
    preview_error: Option<String>,
    timeline: Timeline,
    seek: f64,
    range: Range,
    start: String,
    end: String,
    range_error: Option<String>,
    export: Option<ExportJob>,
    status: Option<(String, bool)>,
}

impl App {
    pub fn new(ctx: &Context, mark: image::RgbaImage) -> Self {
        theme::fonts(ctx);
        let p = Palette::apply(ctx, true);
        let logo = ctx.load_texture("NZN-TRIM mark", color_image(&mark), TextureOptions::LINEAR);
        let tools = Tools::bundled();
        let status = tools.as_ref().err().map(|error| (error.clone(), true));
        let mut app = Self {
            #[cfg(windows)]
            updater: Default::default(),
            #[cfg(windows)]
            first_frame: true,
            tools,
            p,
            dark: true,
            logo,
            video: None,
            importing: None,
            preview: None,
            playback: None,
            stopping_playback: None,
            resume_playback: false,
            pending_preview: None,
            frame: None,
            preview_error: None,
            timeline: Timeline::default(),
            seek: 0.0,
            range: Range {
                start: 0.0,
                end: 0.0,
            },
            start: String::new(),
            end: String::new(),
            range_error: None,
            export: None,
            status,
        };
        if let Some(path) = std::env::args_os().nth(1) {
            app.open(PathBuf::from(path), ctx);
        }
        app
    }

    fn open_dialog(&mut self, ctx: &Context) {
        self.stop_playback(ctx);
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("MP4 and MOV videos", &["mp4", "mov"])
            .pick_file()
        {
            self.open(path, ctx);
        }
    }

    fn open(&mut self, path: PathBuf, ctx: &Context) {
        if self.export.is_some() || self.importing.is_some() {
            return;
        }
        let tools = match self.tools.clone() {
            Ok(tools) => tools,
            Err(error) => {
                self.status = Some((error, true));
                return;
            }
        };
        if let Some(preview) = &self.preview {
            preview.cancel();
        }
        self.stop_playback(ctx);
        self.pending_preview = None;
        self.status = None;
        let wake = ctx.clone();
        self.importing = Some(Worker::start(
            move |stop| tools.probe(&path, stop),
            move || wake.request_repaint(),
        ));
    }

    fn request_preview(&mut self, ctx: &Context) {
        self.stop_playback(ctx);
        if let Some(worker) = &self.preview {
            worker.cancel();
        }
        self.preview_error = None;
        self.pending_preview = Some(Instant::now() + PREVIEW_DEBOUNCE);
        ctx.request_repaint_after(PREVIEW_DEBOUNCE);
    }

    fn stop_playback(&mut self, ctx: &Context) {
        self.resume_playback = false;
        if let Some(playback) = self.playback.take() {
            self.stopping_playback = Some(playback.stop());
            ctx.request_repaint();
        }
    }

    fn toggle_playback(&mut self, ctx: &Context) {
        if self.playback.is_some() || self.resume_playback {
            self.stop_playback(ctx);
            return;
        }
        if self.importing.is_some() || self.export.is_some() {
            return;
        }
        let (Some(video), Ok(tools)) = (&self.video, &self.tools) else {
            return;
        };
        if let Some(worker) = &self.preview {
            worker.cancel();
        }
        self.pending_preview = None;
        self.preview_error = None;
        self.status = None;
        if self.stopping_playback.is_some() {
            self.resume_playback = true;
            return;
        }
        self.playback = Some(Playback::start(tools.clone(), video, self.seek));
        ctx.request_repaint();
    }

    fn show_frame(&mut self, ctx: &Context, image: ColorImage) {
        if let Some(texture) = &mut self.frame {
            texture.set(image, TextureOptions::LINEAR);
        } else {
            self.frame = Some(ctx.load_texture("Current frame", image, TextureOptions::LINEAR));
        }
    }

    fn poll_playback_cleanup(&mut self, ctx: &Context) {
        if let Some(stopping) = &self.stopping_playback {
            if stopping.is_finished() {
                self.stopping_playback = None;
                if std::mem::take(&mut self.resume_playback) {
                    self.toggle_playback(ctx);
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(16));
            }
        }
    }

    fn poll_playback(&mut self, ctx: &Context) {
        let Some(playback) = &mut self.playback else {
            return;
        };
        match playback.poll() {
            Ok(update) => {
                self.seek = update.position;
                if let Some(rgb) = update.frame {
                    self.show_frame(
                        ctx,
                        ColorImage::from_rgb([playback::WIDTH, playback::HEIGHT], &rgb),
                    );
                }
                if let Some(warning) = update.warning {
                    self.status = Some((warning, true));
                }
                if update.finished {
                    self.stop_playback(ctx);
                } else {
                    ctx.request_repaint_after(Duration::from_millis(16));
                }
            }
            Err(error) => {
                self.stop_playback(ctx);
                self.status = Some((error, true));
            }
        }
    }

    fn poll(&mut self, ctx: &Context) {
        self.poll_playback_cleanup(ctx);
        if let Some(result) = self.importing.as_ref().and_then(Worker::poll) {
            self.importing = None;
            match result {
                Ok(video) => {
                    self.seek = 0.0;
                    self.range = Range {
                        start: 0.0,
                        end: video.duration,
                    };
                    self.video = Some(video);
                    self.frame = None;
                    self.sync_times();
                }
                Err(error) => self.status = Some((error, true)),
            }
            if self.video.is_some() {
                self.request_preview(ctx);
            }
        }
        if let Some(worker) = &self.preview
            && let Some(result) = worker.poll()
        {
            if !worker.is_cancelled() {
                match result {
                    Ok(frame) => self.show_frame(ctx, color_image(&frame)),
                    Err(error) => self.preview_error = Some(error),
                }
            }
            self.preview = None;
        }
        self.poll_playback(ctx);
        if let Some(when) = self.pending_preview
            && self.preview.is_none()
        {
            if when <= Instant::now() {
                self.pending_preview = None;
                if let Some(video) = self.video.clone() {
                    match self.tools.clone() {
                        Ok(tools) => {
                            let timestamp = self.seek;
                            let wake = ctx.clone();
                            self.preview = Some(Worker::start(
                                move |stop| tools.preview(&video, timestamp, stop),
                                move || wake.request_repaint(),
                            ));
                        }
                        Err(error) => self.preview_error = Some(error),
                    }
                }
            } else {
                ctx.request_repaint_after(when.saturating_duration_since(Instant::now()));
            }
        }
        if let Some(job) = &self.export {
            if let Some(result) = job.worker.poll() {
                let elapsed = job.started.elapsed().as_secs_f64();
                self.export = None;
                self.status = Some(match result {
                    Ok(file) => (
                        format!(
                            "Saved {}  •  Duration {}  •  {:.1}s elapsed{}",
                            display_path(&file.path),
                            time(file.duration),
                            elapsed,
                            if file.omitted_scene_data {
                                "\nGoPro scene data is unsupported and was omitted."
                            } else {
                                ""
                            },
                        ),
                        false,
                    ),
                    Err(error) if error == CANCELLED => ("Export cancelled.".into(), false),
                    Err(error) => (error, true),
                });
            } else {
                ctx.request_repaint_after(Duration::from_millis(125));
            }
        }
    }

    fn sync_times(&mut self) {
        self.start = time(self.range.start);
        self.end = time(self.range.end);
        self.range_error = None;
    }

    fn read_times(&mut self, total: f64, ctx: &Context, seek_end: bool) {
        let checked = read_trim_range(&self.start, &self.end, self.range, total);
        match checked {
            Ok(range) => {
                if self.range.start != range.start || self.range.end != range.end {
                    self.range = range;
                    self.seek = if seek_end { range.end } else { range.start };
                    self.request_preview(ctx);
                }
                self.range_error = None;
            }
            Err(error) => self.range_error = Some(error),
        }
    }

    fn exportable_video(&self) -> Option<&Video> {
        if self.range_error.is_some() || self.export.is_some() || self.importing.is_some() {
            return None;
        }
        self.video.as_ref()
    }

    fn export_dialog(&mut self, ctx: &Context) {
        let Some(video) = self.exportable_video().cloned() else {
            return;
        };
        self.stop_playback(ctx);
        let ext = extension(&video.path).unwrap_or("mp4");
        let stem = video.path.file_stem().unwrap_or_default().to_string_lossy();
        let mut dialog = rfd::FileDialog::new()
            .set_title("Export lossless video")
            .add_filter("MP4 video", &["mp4"])
            .add_filter("MOV video", &["mov"])
            .set_file_name(format!("{stem}-trim.{ext}"));
        if let Some(folder) = video.path.parent() {
            dialog = dialog.set_directory(folder);
        }
        let Some(mut output) = dialog.save_file() else {
            return;
        };
        if output.extension().is_none() {
            output.set_extension(ext);
        }
        let tools = match self.tools.clone() {
            Ok(tools) => tools,
            Err(error) => {
                self.status = Some((error, true));
                return;
            }
        };
        self.status = None;
        let range = self.range;
        let processed = Arc::new(AtomicU64::new(0));
        let counter = processed.clone();
        let wake = ctx.clone();
        self.export = Some(ExportJob {
            worker: Worker::start(
                move |stop| tools.export(&video, range, &output, stop, &counter),
                move || wake.request_repaint(),
            ),
            processed,
            started: Instant::now(),
            duration: range.duration(),
        });
    }

    fn shortcuts(&mut self, ctx: &Context) {
        use egui::{Event, Key, Modifiers};

        if let Some(job) = &self.export {
            if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape)) {
                job.worker.cancel();
            }
            return;
        }
        if self.importing.is_some() {
            return;
        }
        if ctx.input_mut(|input| input.consume_key(Modifiers::CTRL, Key::O)) {
            self.open_dialog(ctx);
            return;
        }
        let Some(total) = self.video.as_ref().map(|video| video.duration) else {
            return;
        };
        if ctx.memory(|memory| {
            memory.has_focus(timestamp_id("Start")) || memory.has_focus(timestamp_id("End"))
        }) {
            return;
        }
        if ctx.input_mut(|input| input.consume_key(Modifiers::CTRL, Key::E)) {
            self.export_dialog(ctx);
            return;
        }

        let mut toggle = false;
        ctx.input_mut(|input| {
            input.events.retain(|event| {
                if let Event::Key {
                    key: Key::Space,
                    pressed: true,
                    modifiers,
                    repeat,
                    ..
                } = event
                    && modifiers.is_none()
                {
                    toggle |= !repeat;
                    false
                } else {
                    true
                }
            });
        });
        if toggle {
            self.toggle_playback(ctx);
            return;
        }

        let previous = self.seek;
        ctx.input(|input| {
            for event in &input.events {
                let Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } = event
                else {
                    continue;
                };
                if !modifiers.is_none() && *modifiers != Modifiers::SHIFT {
                    continue;
                }
                let step = if modifiers.shift { 5.0 } else { 1.0 };
                match key {
                    Key::ArrowLeft => self.seek = (self.seek - step).max(0.0),
                    Key::ArrowRight => self.seek = (self.seek + step).min(total),
                    Key::Home if modifiers.is_none() => self.seek = 0.0,
                    Key::End if modifiers.is_none() => self.seek = total,
                    Key::I | Key::O if modifiers.is_none() => {
                        let mut range = self.range;
                        if *key == Key::I {
                            range.start = self.seek;
                        } else {
                            range.end = self.seek;
                        }
                        match range.validate(total) {
                            Ok(range) => {
                                self.range = range;
                                self.sync_times();
                                self.status = None;
                            }
                            Err(error) => self.status = Some((error, true)),
                        }
                    }
                    _ => {}
                }
            }
        });
        if self.seek != previous {
            self.request_preview(ctx);
        }
    }

    fn header(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.image((self.logo.id(), vec2(40.0, 40.0)));
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(RichText::new("NZN-TRIM").size(26.0).strong());
                ui.label(
                    RichText::new(concat!("Version ", env!("CARGO_PKG_VERSION")))
                        .size(12.0)
                        .color(self.p.muted),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(
                        self.export.is_none() && self.importing.is_none(),
                        primary("Open video", self.p),
                    )
                    .clicked()
                {
                    self.open_dialog(ui.ctx());
                }
                let theme = if self.dark {
                    "Light theme"
                } else {
                    "Dark theme"
                };
                if ui.button(theme).clicked() {
                    self.dark = !self.dark;
                    self.p = Palette::apply(ui.ctx(), self.dark);
                }
                #[cfg(windows)]
                if ui.button("Check for updates").clicked() {
                    self.updater.open_and_check(ui.ctx());
                }
            });
        });
    }

    fn preview(&mut self, ui: &mut Ui, height: f32) {
        Frame::new()
            .fill(self.p.preview)
            .stroke(Stroke::new(1.0_f32, self.p.line))
            .corner_radius(10)
            .show(ui, |ui| {
                let (rect, _) = ui
                    .allocate_exact_size(vec2(ui.available_width(), height), egui::Sense::hover());
                let painter = ui.painter_at(rect);
                if let Some(frame) = &self.frame {
                    let bounds = rect.shrink(6.0);
                    let source = frame.size_vec2();
                    let scale = (bounds.width() / source.x).min(bounds.height() / source.y);
                    painter.image(
                        frame.id(),
                        egui::Rect::from_center_size(rect.center(), source * scale),
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                } else if self.video.is_none() && self.importing.is_none() {
                    let center = rect.center();
                    let icon =
                        egui::Rect::from_center_size(center - vec2(0.0, 36.0), vec2(49.0, 36.0));
                    painter.rect_stroke(
                        icon,
                        7,
                        Stroke::new(1.5_f32, self.p.accent),
                        egui::StrokeKind::Inside,
                    );
                    for y in [-9.0, 0.0, 9.0] {
                        for x in [-16.0, 16.0] {
                            painter.rect_filled(
                                egui::Rect::from_center_size(
                                    icon.center() + vec2(x, y),
                                    vec2(5.0, 4.0),
                                ),
                                1,
                                self.p.accent,
                            );
                        }
                    }
                    painter.text(
                        center + vec2(0.0, 6.0),
                        egui::Align2::CENTER_CENTER,
                        "Drop a video here",
                        egui::FontId::proportional(24.0),
                        self.p.text,
                    );
                    painter.text(
                        center + vec2(0.0, 35.0),
                        egui::Align2::CENTER_CENTER,
                        "MP4 or MOV",
                        egui::FontId::proportional(14.0),
                        self.p.muted,
                    );
                } else {
                    let message = if self.importing.is_some() {
                        "Reading video information…"
                    } else if self.preview_error.is_some() {
                        "Preview unavailable"
                    } else {
                        "Getting preview…"
                    };
                    painter.text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        message,
                        egui::FontId::proportional(17.0),
                        self.p.muted,
                    );
                }
            });
        if let Some(error) = &self.preview_error {
            ui.label(RichText::new(error).color(self.p.warning).size(12.0));
        }
    }

    fn controls(&mut self, ui: &mut Ui) {
        let Some(video) = self.video.as_ref() else {
            return;
        };
        let total = video.duration;
        let name = video
            .path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let details = format!(
            "{}   •   {} × {}   •   {}   •   {}",
            size(video.bytes),
            video.width,
            video.height,
            if video.fps > 0.0 {
                format!("{:.3} FPS", video.fps)
            } else {
                "Unknown FPS".to_owned()
            },
            video.codec.to_uppercase()
        );
        Frame::new()
            .fill(self.p.panel)
            .stroke(Stroke::new(1.0_f32, self.p.line))
            .corner_radius(10)
            .inner_margin(14)
            .show(ui, |ui| {
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width(), 26.0),
                    Layout::right_to_left(Align::Center),
                    |ui| {
                        ui.label(
                            RichText::new(time(self.seek))
                                .monospace()
                                .color(self.p.accent),
                        );
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.add(
                                egui::Label::new(RichText::new(&name).size(16.0).strong())
                                    .truncate(),
                            )
                            .on_hover_text(&name);
                        });
                    },
                );
                ui.label(RichText::new(details).color(self.p.muted).size(12.0));
                let before = self.range;
                let seek_changed =
                    self.timeline
                        .show(ui, total, &mut self.range, &mut self.seek, self.p);
                if before.start != self.range.start || before.end != self.range.end {
                    self.sync_times();
                }
                if seek_changed {
                    self.request_preview(ui.ctx());
                }
                ui.horizontal_wrapped(|ui| {
                    let playing = self.playback.is_some() || self.resume_playback;
                    if ui
                        .add_enabled(
                            self.export.is_none() && self.importing.is_none(),
                            Button::new(if playing { "Pause" } else { "Play" })
                                .min_size(vec2(65.0, 32.0)),
                        )
                        .on_hover_text("Space to play or pause")
                        .clicked()
                    {
                        self.toggle_playback(ui.ctx());
                    }
                    let a = timestamp(ui, "Start", &mut self.start);
                    let b = timestamp(ui, "End", &mut self.end);
                    if a || b {
                        self.read_times(total, ui.ctx(), b);
                    }
                    ui.label(
                        RichText::new(format!("Selected  {}", time(self.range.duration())))
                            .color(self.p.accent)
                            .strong(),
                    );
                });
                if let Some(error) = &self.range_error {
                    ui.label(RichText::new(error).color(self.p.warning).size(12.0));
                }
            });
    }

    fn footer(&mut self, ui: &mut Ui) {
        if let Some(job) = &self.export {
            let fraction = (job.processed.load(Ordering::Relaxed) as f64 / 1e6 / job.duration)
                .clamp(0.0, 0.99);
            ui.horizontal(|ui| {
                ui.label(format!(
                    "{}  {}",
                    if job.worker.is_cancelled() {
                        "Cancelling…"
                    } else {
                        "Exporting"
                    },
                    time(job.started.elapsed().as_secs_f64())
                ));
                if ui
                    .add_enabled(!job.worker.is_cancelled(), Button::new("Cancel"))
                    .clicked()
                {
                    job.worker.cancel();
                }
            });
            ui.add(
                egui::ProgressBar::new(fraction as f32)
                    .show_percentage()
                    .fill(self.p.accent),
            );
        } else {
            if self.video.is_some() {
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            self.exportable_video().is_some(),
                            primary("Export lossless", self.p),
                        )
                        .on_hover_text("Ctrl+E")
                        .clicked()
                    {
                        self.export_dialog(ui.ctx());
                    }
                    ui.label(
                        RichText::new(
                            "⚠ Keyframe cutting can shift the exported start and duration.",
                        )
                        .size(12.0)
                        .color(self.p.warning),
                    );
                });
            }
            if let Some((message, error)) = &self.status {
                ui.label(RichText::new(message).color(if *error {
                    self.p.warning
                } else {
                    self.p.accent
                }));
            }
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.poll(ctx);
        let dropped = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .find_map(|file| file.path.clone())
        });
        if let Some(path) = dropped {
            self.open(path, ctx);
        }
        self.shortcuts(ctx);
        egui::CentralPanel::default()
            .frame(Frame::new().fill(self.p.bg).inner_margin(20))
            .show(ctx, |ui| {
                self.header(ui);
                ui.add_space(6.0);
                let reserved = if self.video.is_some() { 275.0 } else { 42.0 };
                let height = (ui.available_height() - reserved).max(172.0);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.preview(ui, height);
                        self.controls(ui);
                        self.footer(ui);
                    });
            });
        #[cfg(windows)]
        {
            if std::mem::take(&mut self.first_frame) {
                crate::update::confirm_startup();
            }
            self.updater.show(
                ctx,
                self.p,
                self.export.is_none() && self.importing.is_none(),
            );
        }
    }
}

fn color_image(image: &image::RgbaImage) -> ColorImage {
    ColorImage::from_rgba_unmultiplied(
        [image.width() as usize, image.height() as usize],
        image.as_raw(),
    )
}

fn read_trim_range(start: &str, end: &str, current: Range, total: f64) -> Result<Range, String> {
    let (parsed_start, parsed_end) = parse_time(start)
        .zip(parse_time(end))
        .ok_or_else(|| "Enter seconds or a time like 00:01:23.456.".to_owned())?;
    // The displayed timestamps are rounded to milliseconds.
    let start = if start.trim() == time(current.start) {
        current.start
    } else {
        parsed_start
    };
    let end = if end.trim() == time(current.end) {
        current.end
    } else if end.trim() == time(total) {
        total
    } else {
        parsed_end
    };
    Range { start, end }.validate(total)
}

fn timestamp(ui: &mut Ui, label: &str, value: &mut String) -> bool {
    let label_widget = ui.label(RichText::new(label).strong());
    ui.add(
        egui::TextEdit::singleline(value)
            .id(timestamp_id(label))
            .font(egui::TextStyle::Monospace)
            .desired_width(119.0)
            .margin(vec2(7.0, 7.0)),
    )
    .labelled_by(label_widget.id)
    .changed()
}

fn timestamp_id(label: &str) -> egui::Id {
    egui::Id::new(("trim-timestamp", label))
}

pub(crate) fn primary(label: &str, palette: Palette) -> Button<'_> {
    Button::new(RichText::new(label).strong().color(palette.button_text))
        .fill(palette.accent)
        .stroke(Stroke::NONE)
        .corner_radius(7)
}

fn display_path(path: &Path) -> String {
    let text = path.to_string_lossy();
    if let Some(unc) = text.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{unc}")
    } else {
        text.strip_prefix(r"\\?\").unwrap_or(&text).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editing_one_trim_time_keeps_the_other_endpoint_precise() {
        let current = Range {
            start: 1.23449,
            end: 2.34567,
        };
        let edited_start = read_trim_range("1.5", &time(current.end), current, 3.0001).unwrap();
        assert_eq!(edited_start.start, 1.5);
        assert_eq!(edited_start.end, current.end);

        let edited_end = read_trim_range(&time(current.start), "2.8", current, 3.0001).unwrap();
        assert_eq!(edited_end.start, current.start);
        assert_eq!(edited_end.end, 2.8);

        let total = 3.0001;
        let full_end = read_trim_range("1.5", &time(total), current, total).unwrap();
        assert_eq!(full_end.end, total);
        assert!(read_trim_range("bad", "2.8", current, total).is_err());
    }
}
