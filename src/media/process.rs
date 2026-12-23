use std::{
    io::{self, Read},
    path::Path,
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

use crate::core::CANCELLED;

pub fn command(path: &Path) -> Command {
    let mut command = Command::new(path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command
}

pub fn capture(
    command: Command,
    cancelled: &AtomicBool,
    timeout: Duration,
    limit: usize,
) -> Result<Vec<u8>, String> {
    run(command, cancelled, Some(timeout), |mut reader| {
        let mut buffer = Vec::new();
        (&mut reader)
            .take((limit + 1) as u64)
            .read_to_end(&mut buffer)?;
        io::copy(&mut reader, &mut io::sink())?;
        if buffer.len() > limit {
            return Err(io::Error::other("Media tool returned too much data."));
        }
        Ok(buffer)
    })
}

pub fn run<T: Send>(
    mut command: Command,
    cancelled: &AtomicBool,
    timeout: Option<Duration>,
    read_stdout: impl FnOnce(std::process::ChildStdout) -> io::Result<T> + Send,
) -> Result<T, String> {
    if cancelled.load(Ordering::Relaxed) {
        return Err(CANCELLED.into());
    }
    let mut child = command.spawn().map_err(|error| {
        format!(
            "Could not start {}. Check the portable bin folder. {error}",
            command.get_program().to_string_lossy()
        )
    })?;
    let stdout = child.stdout.take().expect("stdout pipe");
    let mut stderr = child.stderr.take().expect("stderr pipe");
    thread::scope(|scope| {
        let output = scope.spawn(move || read_stdout(stdout));
        let errors = scope.spawn(move || {
            let mut tail = Vec::new();
            let mut chunk = [0; 4096];
            while let Ok(count @ 1..) = stderr.read(&mut chunk) {
                tail.extend_from_slice(&chunk[..count]);
                if tail.len() > 8192 {
                    tail.drain(..tail.len() - 8192);
                }
            }
            tail
        });
        let result = wait(&mut child, cancelled, timeout);
        let output = output
            .join()
            .map_err(|_| "Could not read media tool output.")?;
        let errors = errors
            .join()
            .map_err(|_| "Could not read media tool errors.")?;
        if !result?.success() {
            let details = String::from_utf8_lossy(&errors);
            let details = details.trim();
            let lower = details.to_ascii_lowercase();
            if lower.contains("no space left")
                || lower.contains("not enough space")
                || lower.contains("disk full")
            {
                return Err(
                    "The output drive is full. Free up space or choose another drive.".into(),
                );
            }
            if lower.contains("file too large") {
                return Err("The output exceeded the drive's file size limit. Choose a drive formatted for large files.".into());
            }
            return Err(if details.is_empty() {
                "The media tool failed. Check the input file and output folder.".into()
            } else {
                format!("The media tool failed. {details}")
            });
        }
        output.map_err(|e| e.to_string())
    })
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn disk_full_message_from_failed_process() {
        let system = std::env::var_os("SystemRoot").expect("Windows directory");
        let shell = Path::new(&system).join("System32/WindowsPowerShell/v1.0/powershell.exe");
        let mut command = command(&shell);
        command.args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "[Console]::Error.WriteLine('No space left on device'); exit 1",
        ]);
        let error = capture(
            command,
            &AtomicBool::new(false),
            Duration::from_secs(5),
            4096,
        )
        .unwrap_err();
        assert!(
            error.contains("Free up space or choose another drive"),
            "{error}"
        );
    }
}

fn wait(
    child: &mut Child,
    cancelled: &AtomicBool,
    timeout: Option<Duration>,
) -> Result<std::process::ExitStatus, String> {
    let start = Instant::now();
    loop {
        let stop = if cancelled.load(Ordering::Relaxed) {
            CANCELLED
        } else if timeout.is_some_and(|timeout| start.elapsed() >= timeout) {
            "The media tool timed out. Check whether the file is readable."
        } else {
            match child.try_wait() {
                Ok(Some(status)) => return Ok(status),
                Ok(None) => {
                    thread::sleep(Duration::from_millis(20));
                    continue;
                }
                Err(_) => "Could not wait for the media tool.",
            }
        };
        let _ = child.kill();
        let _ = child.wait();
        return Err(stop.into());
    }
}
