use std::{
    io,
    os::windows::process::CommandExt,
    path::Path,
    process::{Command, Output},
    sync::mpsc::{self, Receiver, TryRecvError},
};

use eframe::egui::{self, Align, Align2, Context, Frame, Layout, RichText, Stroke, vec2};
use serde::Deserialize;
use tempfile::TempDir;

use crate::ui::{primary, theme::Palette};

#[derive(Deserialize)]
struct Release {
    tag: String,
    name: String,
    hash: String,
}

struct Download {
    release: Release,
    directory: TempDir,
}

enum ResultKind {
    Checked(Option<Release>),
    Downloaded(Download),
}

#[derive(Default)]
pub struct Updater {
    open: bool,
    job: Option<Receiver<Result<ResultKind, String>>>,
    release: Option<Release>,
    download: Option<Download>,
    status: String,
}

impl Updater {
    pub fn open_and_check(&mut self, ctx: &Context) {
        self.open = true;
        if self.job.is_none() && self.release.is_none() && self.download.is_none() {
            self.check_for_updates(ctx);
        }
    }

    fn check_for_updates(&mut self, ctx: &Context) {
        self.status = "Checking GitHub Releases…".into();
        self.job = Some(background(ctx, check));
    }

    pub fn show(&mut self, ctx: &Context, palette: Palette, can_restart: bool) {
        let result = self.job.as_ref().and_then(|job| match job.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("Update worker stopped.".into())),
        });
        if let Some(result) = result {
            self.job = None;
            match result {
                Ok(ResultKind::Checked(release)) => {
                    self.status = match &release {
                        Some(_) => "An update is available".into(),
                        None => "You have the latest version.".into(),
                    };
                    self.release = release;
                }
                Ok(ResultKind::Downloaded(download)) => {
                    self.status =
                        "Download verified. Waiting for the current task to finish.".into();
                    self.download = Some(download);
                }
                Err(error) => self.status = error,
            }
        }
        if can_restart && let Some(download) = self.download.take() {
            match apply(download) {
                Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                Err(error) => self.status = format!("Could not start the updater. {error}"),
            }
        }
        let mut open = self.open;
        egui::Window::new("Software update")
            .open(&mut open)
            .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(388.0)
            .default_height(0.0)
            .frame(
                Frame::window(&ctx.style())
                    .fill(palette.panel)
                    .stroke(Stroke::new(1.0_f32, palette.line))
                    .corner_radius(14)
                    .inner_margin(20),
            )
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let (icon, _) = ui.allocate_exact_size(vec2(40.0, 40.0), egui::Sense::hover());
                    let center = icon.center();
                    let painter = ui.painter();
                    painter.rect_filled(icon, 10, palette.selected);
                    let stroke = Stroke::new(2.0_f32, palette.accent);
                    if self.job.is_some() {
                        ui.put(icon, egui::Spinner::new().size(18.0).color(palette.accent));
                    } else {
                        painter.line_segment(
                            [center - vec2(0.0, 8.0), center + vec2(0.0, 6.0)],
                            stroke,
                        );
                        painter.line_segment(
                            [center + vec2(-5.0, 1.0), center + vec2(0.0, 6.0)],
                            stroke,
                        );
                        painter.line_segment(
                            [center + vec2(5.0, 1.0), center + vec2(0.0, 6.0)],
                            stroke,
                        );
                    }
                    ui.add(
                        egui::Label::new(RichText::new(&self.status).size(19.0).strong()).wrap(),
                    );
                });
                ui.add_space(8.0);
                Frame::new()
                    .fill(palette.bg)
                    .corner_radius(10)
                    .inner_margin(14)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.columns(if self.release.is_some() { 2 } else { 1 }, |columns| {
                            columns[0].label(
                                RichText::new("Installed version")
                                    .size(12.0)
                                    .color(palette.muted),
                            );
                            columns[0].label(
                                RichText::new(env!("CARGO_PKG_VERSION")).size(21.0).strong(),
                            );
                            if let Some(release) = &self.release {
                                columns[1].label(
                                    RichText::new("Available version")
                                        .size(12.0)
                                        .color(palette.muted),
                                );
                                columns[1].label(
                                    RichText::new(release.tag.trim_start_matches('v'))
                                        .size(21.0)
                                        .strong()
                                        .color(palette.accent),
                                );
                            }
                        });
                    });
                if self.release.is_some() && !can_restart {
                    ui.label(
                        RichText::new("Finish the current import or export before updating.")
                            .color(palette.warning),
                    );
                }
                if self.job.is_none() && self.download.is_none() {
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let Some(release) = self.release.take() else {
                                if ui.button("Check again").clicked() {
                                    self.check_for_updates(ctx);
                                }
                                return;
                            };
                            if !ui
                                .add_enabled(can_restart, primary("Update & restart", palette))
                                .clicked()
                            {
                                self.release = Some(release);
                                return;
                            }
                            self.status = format!("Downloading version {}…", release.tag);
                            self.job = Some(background(ctx, move || download(release)));
                        });
                    });
                }
            });
        self.open = open;
    }
}

pub fn confirm_startup() {
    if let Some(path) = std::env::var_os("NZN_UPDATE_READY") {
        let _ = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path);
    }
}

fn background(
    ctx: &Context,
    work: impl FnOnce() -> Result<ResultKind, String> + Send + 'static,
) -> Receiver<Result<ResultKind, String>> {
    let ctx = ctx.clone();
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(work());
        ctx.request_repaint();
    });
    receiver
}

fn command(action: &str) -> io::Result<Command> {
    let windows = std::env::var_os("SystemRoot")
        .ok_or_else(|| io::Error::other("Windows system directory is unavailable."))?;
    let mut command =
        Command::new(Path::new(&windows).join(r"System32\WindowsPowerShell\v1.0\powershell.exe"));
    command
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("update.ps1"),
        ])
        .env("NZN_UPDATE_ACTION", action)
        .env("NZN_UPDATE_TARGET", std::env::current_exe()?);
    Ok(command)
}

fn checked_output(output: Output) -> Result<Vec<u8>, String> {
    if output.status.success() {
        Ok(output.stdout)
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(format!("Update failed. {}", stderr.trim()))
    }
}

fn check() -> Result<ResultKind, String> {
    let output = command("check")
        .and_then(|mut command| {
            command
                .env("NZN_UPDATE_VERSION", env!("CARGO_PKG_VERSION"))
                .output()
        })
        .map_err(|error| error.to_string())?;
    let release = serde_json::from_slice(&checked_output(output)?)
        .map_err(|error| format!("Could not read the release information. {error}"))?;
    Ok(ResultKind::Checked(release))
}

fn asset_command(action: &str, release: &Release, directory: &TempDir) -> io::Result<Command> {
    let mut command = command(action)?;
    command
        .env("NZN_UPDATE_TAG", &release.tag)
        .env("NZN_UPDATE_NAME", &release.name)
        .env("NZN_UPDATE_HASH", &release.hash)
        .env("NZN_UPDATE_WORK", directory.path())
        .env("NZN_UPDATE_ASSET", directory.path().join("update.exe"));
    Ok(command)
}

fn download(release: Release) -> Result<ResultKind, String> {
    let directory = tempfile::Builder::new()
        .prefix("nzn-update-")
        .tempdir()
        .map_err(|error| error.to_string())?;
    let output = asset_command("download", &release, &directory)
        .and_then(|mut command| command.output())
        .map_err(|error| error.to_string())?;
    checked_output(output)?;
    Ok(ResultKind::Downloaded(Download { release, directory }))
}

fn apply(download: Download) -> io::Result<()> {
    asset_command("apply", &download.release, &download.directory)?
        .env("NZN_UPDATE_PID", std::process::id().to_string())
        .spawn()?;
    let _ = download.directory.keep();
    Ok(())
}
