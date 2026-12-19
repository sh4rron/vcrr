//! Starting `vcrr.exe` without a console window, reading what it prints, and the Windows bits
//! around it: a job object that ends a preparation (and the processes it started) when it is
//! stopped or the launcher closes, and opening web pages, folders and Windows' settings.

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;

/// No console window for a console program started from the launcher's window.
pub fn hide_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = cmd;
}

/// Whether an inherited variable is left out of what `vcrr.exe` gets: every `VCRR_*` one, as
/// `launch.ps1` removes them, so only the launcher's switches count.
pub fn stripped(name: &str) -> bool {
    name.to_ascii_uppercase().starts_with("VCRR_")
}

/// Starts `program args` in `dir` with stdout and stderr read line by line into the returned
/// receiver (both streams; the channel closes when both end). The inherited `VCRR_*` variables
/// are replaced by `env`.
pub fn spawn(program: &Path, args: &[String], dir: &Path, env: &[(String, String)]) -> std::io::Result<(Child, mpsc::Receiver<String>)> {
    let mut cmd = Command::new(program);
    cmd.args(args).current_dir(dir).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    for (k, _) in std::env::vars_os() {
        if stripped(&k.to_string_lossy()) {
            cmd.env_remove(k);
        }
    }
    for (k, v) in env {
        cmd.env(k, v);
    }
    hide_window(&mut cmd);
    let mut child = cmd.spawn()?;
    let (tx, rx) = mpsc::channel();
    if let Some(out) = child.stdout.take() {
        let tx = tx.clone();
        std::thread::spawn(move || pump(out, tx));
    }
    if let Some(err) = child.stderr.take() {
        std::thread::spawn(move || pump(err, tx));
    }
    Ok((child, rx))
}

fn pump(stream: impl std::io::Read, tx: mpsc::Sender<String>) {
    let mut reader = BufReader::new(stream);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match reader.read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                let line = String::from_utf8_lossy(&buf).trim_end_matches(['\r', '\n']).to_string();
                if tx.send(line).is_err() {
                    break;
                }
            }
        }
    }
}

/// A Windows job object: every process in it ends when `kill` is called or the job is dropped
/// (and so when the launcher ends).
pub struct Job {
    #[cfg(windows)]
    handle: windows::Win32::Foundation::HANDLE,
}

// SAFETY: a job handle may be used from any thread.
#[cfg(windows)]
unsafe impl Send for Job {}
// SAFETY: as above; the calls on it are thread-safe kernel calls.
#[cfg(windows)]
unsafe impl Sync for Job {}

impl Job {
    #[cfg(windows)]
    pub fn new_for(child: &Child) -> Option<Job> {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::System::JobObjects::*;
        // SAFETY: the job handle is ours; the child's handle stays valid while `child` lives.
        unsafe {
            let handle = CreateJobObjectW(None, None).ok()?;
            let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(
                handle,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const _,
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
            .ok()?;
            AssignProcessToJobObject(handle, HANDLE(child.as_raw_handle())).ok()?;
            Some(Job { handle })
        }
    }

    #[cfg(not(windows))]
    pub fn new_for(_child: &Child) -> Option<Job> {
        None
    }

    pub fn kill(&self) {
        #[cfg(windows)]
        // SAFETY: the handle is open until drop.
        unsafe {
            let _ = windows::Win32::System::JobObjects::TerminateJobObject(self.handle, 1);
        }
    }
}

#[cfg(windows)]
impl Drop for Job {
    fn drop(&mut self) {
        // SAFETY: closing our own handle (which ends the processes: KILL_ON_JOB_CLOSE).
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(self.handle);
        }
    }
}

/// Opens a web page, a folder or a program with Windows' default handler.
pub fn open(target: &str) -> bool {
    #[cfg(windows)]
    {
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        use windows::core::{HSTRING, w};
        // SAFETY: the strings live through the call.
        let r = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(target), None, None, SW_SHOWNORMAL) };
        r.0 as usize > 32
    }
    #[cfg(not(windows))]
    {
        let _ = target;
        false
    }
}

/// Explorer with `path` selected.
pub fn reveal(path: &Path) {
    let mut cmd = Command::new("explorer.exe");
    cmd.arg(format!("/select,{}", path.display()));
    let _ = cmd.spawn();
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_the_layers_variables_are_left_out() {
        assert!(super::stripped("VCRR_CACHE_DIR") && super::stripped("vcrr_log"));
        assert!(!super::stripped("PATH") && !super::stripped("MY_VCRR_X"));
    }
}

/// `vcrr.exe translator-id`: the identity of its shader translator (64 hex digits), or none from a
/// build without the command.
pub fn translator_id(vcrr: &Path) -> Option<String> {
    let mut cmd = Command::new(vcrr);
    cmd.arg("translator-id");
    hide_window(&mut cmd);
    let out = cmd.output().ok()?;
    let id = String::from_utf8_lossy(&out.stdout).trim().to_ascii_lowercase();
    (out.status.success() && id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit())).then_some(id)
}
