use std::{
    io,
    os::windows::process::CommandExt,
    path::Path,
    process::{Command, Output},
    sync::mpsc::{self, Receiver, TryRecvError},
};

use eframe::egui::{self, Context};
use serde::Deserialize;
use tempfile::TempDir;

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

    pub fn show(&mut self, ctx: &Context, can_restart: bool) {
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
                        Some(release) => format!("Version {} is available.", release.tag),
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
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(format!("Installed version {}", env!("CARGO_PKG_VERSION")));
                if !self.status.is_empty() {
                    ui.label(&self.status);
                }
                if self.job.is_some() {
                    ui.spinner();
                } else if let Some(release) = self.release.take() {
                    if ui
                        .add_enabled(can_restart, egui::Button::new("Update & restart"))
                        .on_disabled_hover_text("Wait for the current media task to finish.")
                        .clicked()
                    {
                        self.status = format!("Downloading version {}…", release.tag);
                        self.job = Some(background(ctx, move || download(release)));
                    } else {
                        self.release = Some(release);
                    }
                } else if self.download.is_none() && ui.button("Check for updates").clicked() {
                    self.check_for_updates(ctx);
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
