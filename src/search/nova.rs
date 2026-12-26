//! The vendored qBittorrent Nova 3 runtime and the isolated process runner.
//!
//! Upstream files (`assets/nova3/`, unmodified from qBittorrent
//! `release-5.3.1`) are written to `<data_dir>/search/nova3/` and executed as
//! `python3 -I -B nova2.py ...` / `nova2dl.py ...` with argument arrays only -
//! no shell, no command-string construction.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Minimum Python version required by the pinned Nova runtime
/// (`requires-python = ">=3.13"` in upstream `pyproject.toml`).
pub const MIN_PYTHON_MINOR: u32 = 13;

/// Cap on captured stdout/stderr from a plugin process.
pub const MAX_STDOUT_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_STDERR_BYTES: usize = 1024 * 1024;

/// Address-space cap for a plugin process (Linux `RLIMIT_AS`).
///
/// This is virtual address space, not resident memory: each Python thread
/// reserves an 8 MiB stack and glibc can reserve per-thread arenas. Plugins
/// that fan out over dozens of trackers (AiO-Free runs ~67 at once) need
/// headroom for those reservations; with `MALLOC_ARENA_MAX=2` set below,
/// 2 GiB keeps such plugins working while still bounding runaway processes.
pub const MEMORY_LIMIT_BYTES: u64 = 2048 * 1024 * 1024;

/// Upstream runtime files: (file name, contents). Contents are verbatim from
/// qBittorrent `release-5.3.1` (commit f3cfbccd42dc07e7aa174b525f6d6dfd2d0595a0),
/// see `assets/nova3/UPSTREAM.md` for versions and licence notices.
pub const RUNTIME_FILES: [(&str, &str); 6] = [
    ("nova2.py", include_str!("../../assets/nova3/nova2.py")),
    ("nova2dl.py", include_str!("../../assets/nova3/nova2dl.py")),
    ("helpers.py", include_str!("../../assets/nova3/helpers.py")),
    (
        "novaprinter.py",
        include_str!("../../assets/nova3/novaprinter.py"),
    ),
    ("socks.py", include_str!("../../assets/nova3/socks.py")),
    (
        "__init__.py",
        include_str!("../../assets/nova3/__init__.py"),
    ),
];

/// A Python interpreter that satisfies the Nova runtime requirement.
#[derive(Clone, Debug)]
pub struct PythonRuntime {
    pub path: PathBuf,
    pub version: String,
}

/// Write the Nova runtime into `nova_dir` and make sure `engines/` exists.
/// Files are only rewritten when their contents differ.
pub fn materialize_runtime(nova_dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(nova_dir.join("engines"))
        .map_err(|e| format!("cannot create {}: {e}", nova_dir.display()))?;
    for (name, contents) in RUNTIME_FILES {
        let target = nova_dir.join(name);
        let unchanged = std::fs::read_to_string(&target)
            .map(|existing| existing == contents)
            .unwrap_or(false);
        if !unchanged {
            std::fs::write(&target, contents)
                .map_err(|e| format!("cannot write {}: {e}", target.display()))?;
        }
    }
    Ok(())
}

/// Result of running a Python process to completion (or being stopped).
#[derive(Clone, Debug, Default)]
pub struct Outcome {
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub duration_ms: u64,
    pub timed_out: bool,
    pub cancelled: bool,
    pub stdout_truncated: bool,
}

impl Outcome {
    pub fn success(&self) -> bool {
        self.exit_code == Some(0) && !self.timed_out && !self.cancelled
    }
}

/// How long a run may take and how much memory it may use.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub timeout: Duration,
    pub memory_bytes: Option<u64>,
}

impl Limits {
    pub fn new(timeout: Duration) -> Self {
        Self {
            timeout,
            memory_bytes: Some(MEMORY_LIMIT_BYTES),
        }
    }
}

/// Windows: keep child console programs (Python, taskkill) from opening a
/// console window of their own. Debug builds inherit the parent's console so
/// nothing flashes; release builds are windowed (`windows_subsystem =
/// "windows"`) and would otherwise show one terminal window per child.
#[cfg(windows)]
fn hide_console(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn hide_console(_command: &mut Command) {}

fn probe_version(program: &Path) -> Option<String> {
    let mut command = Command::new(program);
    command
        .args([
            "-I",
            "-B",
            "-c",
            "import sys; print('%d.%d.%d' % sys.version_info[:3])",
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    hide_console(&mut command);
    let output = command.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if version.is_empty() {
        None
    } else {
        Some(version)
    }
}

fn version_supported(version: &str) -> bool {
    let mut parts = version.split('.');
    let major: u32 = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    let minor: u32 = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    major == 3 && minor >= MIN_PYTHON_MINOR
}

/// Resolve a program name against `PATH` (and `PATHEXT` on Windows) the way
/// the OS would.
///
/// Detection must store an absolute path: `base_command` clears the child
/// environment and replaces `PATH` with a minimal one, and Windows resolves a
/// bare program name against the child's `PATH`, so a bare `python` would stop
/// resolving at spawn time.
fn resolve_program(program: &str) -> Option<PathBuf> {
    let path = Path::new(program);
    if path.is_absolute() || program.contains('/') || program.contains('\\') {
        return path.is_file().then(|| path.to_path_buf());
    }
    let dirs = std::env::var_os("PATH")?;
    find_in_dirs(program, std::env::split_paths(&dirs))
}

fn find_in_dirs(program: &str, dirs: impl IntoIterator<Item = PathBuf>) -> Option<PathBuf> {
    #[cfg(windows)]
    let extensions: Vec<String> = {
        let pathext =
            std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".to_string());
        std::iter::once(String::new())
            .chain(
                pathext
                    .split(';')
                    .filter(|ext| !ext.is_empty())
                    .map(str::to_string),
            )
            .collect()
    };
    for dir in dirs {
        #[cfg(windows)]
        {
            for ext in &extensions {
                let candidate = dir.join(format!("{program}{ext}"));
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
        #[cfg(not(windows))]
        {
            let candidate = dir.join(program);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// Find a Python interpreter that can run the Nova runtime.
///
/// `SWARMIO_PYTHON` overrides the search. Candidates whose version is too old are
/// reported in the error message so the user knows what to install.
pub fn detect_python() -> Result<PythonRuntime, String> {
    let mut candidates: Vec<String> = Vec::new();
    if let Ok(explicit) = std::env::var("SWARMIO_PYTHON")
        && !explicit.trim().is_empty()
    {
        candidates.push(explicit.trim().to_string());
    }
    #[cfg(windows)]
    let names: &[&str] = &["python", "python3", "python3.14", "python3.13", "py"];
    #[cfg(not(windows))]
    let names: &[&str] = &["python3", "python3.14", "python3.13"];
    for name in names {
        candidates.push(name.to_string());
    }
    let mut too_old: Vec<String> = Vec::new();
    for candidate in candidates {
        let Some(program) = resolve_program(&candidate) else {
            continue;
        };
        let Some(version) = probe_version(&program) else {
            continue;
        };
        if version_supported(&version) {
            return Ok(PythonRuntime {
                path: program,
                version,
            });
        }
        too_old.push(format!("{} {version}", program.display()));
    }
    if too_old.is_empty() {
        Err(format!(
            "no Python 3.{MIN_PYTHON_MINOR}+ interpreter found; install Python 3.{MIN_PYTHON_MINOR} or newer, or set SWARMIO_PYTHON"
        ))
    } else {
        Err(format!(
            "Python 3.{MIN_PYTHON_MINOR}+ is required by the bundled search runtime; found {}",
            too_old.join(", ")
        ))
    }
}

fn read_capped<R: Read + Send + 'static>(
    mut reader: R,
    cap: usize,
) -> std::thread::JoinHandle<(Vec<u8>, bool)> {
    std::thread::spawn(move || {
        let mut buffer = Vec::new();
        let mut chunk = [0u8; 8192];
        let mut truncated = false;
        loop {
            match reader.read(&mut chunk) {
                Ok(0) => break,
                Ok(read) => {
                    let room = cap.saturating_sub(buffer.len());
                    if room == 0 {
                        truncated = true;
                        continue;
                    }
                    let take = read.min(room);
                    buffer.extend_from_slice(&chunk[..take]);
                    if take < read {
                        truncated = true;
                    }
                }
                Err(_) => break,
            }
        }
        (buffer, truncated)
    })
}

/// Kill a plugin process and every child it spawned (Nova uses
/// `multiprocessing`, which starts children in the same process group).
#[cfg(unix)]
fn kill_tree(pid: u32) {
    // SAFETY: `kill` with a negative pid signals the process group; the group
    // exists because the child was spawned with `process_group(0)`.
    unsafe {
        libc::kill(-(pid as i32), libc::SIGKILL);
    }
}

#[cfg(windows)]
fn kill_tree(pid: u32) {
    // `multiprocessing` children survive TerminateProcess on the parent and
    // keep the stdout/stderr pipes open, so the reader threads would block
    // until the children finish on their own. `/T` kills the whole tree.
    let mut command = std::process::Command::new("taskkill");
    command
        .args(["/F", "/T", "/PID", &pid.to_string()])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    hide_console(&mut command);
    let _ = command.status();
}

#[cfg(not(any(unix, windows)))]
fn kill_tree(_pid: u32) {}

/// Where a plugin process runs: a private per-run working directory and a
/// plugin home directory that persists between runs (plugins commonly write
/// caches under `$HOME/.local/share` or `$HOME/.cache`). The plugin home is
/// owned by this application, not the user's real home directory.
#[derive(Clone, Copy, Debug)]
pub struct Workspace<'a> {
    pub workdir: &'a Path,
    pub home: &'a Path,
}

/// The common, scrubbed command line: isolated Python, private working
/// directory, only the variables Python needs, no shell.
fn base_command(python: &Path, workspace: Workspace<'_>, memory_bytes: Option<u64>) -> Command {
    let mut command = Command::new(python);
    command
        .arg("-I")
        .arg("-B")
        .arg("-X")
        .arg("utf8")
        .current_dir(workspace.workdir)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", workspace.home)
        .env("XDG_DATA_HOME", workspace.home.join(".local/share"))
        .env("XDG_CACHE_HOME", workspace.home.join(".cache"))
        .env("TMPDIR", workspace.workdir)
        .env("LANG", "C.UTF-8")
        .env("LC_ALL", "C.UTF-8")
        // Keep glibc from reserving a 64 MiB malloc arena per plugin thread,
        // which otherwise exhausts RLIMIT_AS for multi-threaded plugins.
        .env("MALLOC_ARENA_MAX", "2")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    hide_console(&mut command);
    #[cfg(windows)]
    {
        // Winsock refuses to start without %SystemRoot% (urllib fails with
        // WinError 10106), and Python cannot find the system DLLs without a
        // PATH that points at System32.
        let system_root = std::env::var_os("SystemRoot")
            .unwrap_or_else(|| std::ffi::OsString::from("C:\\Windows"));
        let system32 = Path::new(&system_root).join("System32");
        let system_drive =
            std::env::var_os("SystemDrive").unwrap_or_else(|| std::ffi::OsString::from("C:"));
        // CPython on Windows reads USERPROFILE/APPDATA (not HOME/XDG_*), so
        // point them at the plugin home as well to keep caches inside it.
        command
            .env("SystemRoot", &system_root)
            .env("windir", &system_root)
            .env("SystemDrive", system_drive)
            .env("PATH", system32)
            .env("TEMP", workspace.workdir)
            .env("TMP", workspace.workdir)
            .env("USERPROFILE", workspace.home)
            .env("APPDATA", workspace.home.join("AppData").join("Roaming"))
            .env("LOCALAPPDATA", workspace.home.join("AppData").join("Local"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    #[cfg(target_os = "linux")]
    if let Some(bytes) = memory_bytes {
        use std::os::unix::process::CommandExt;
        // SAFETY: only async-signal-safe `setrlimit` runs in the child.
        unsafe {
            command.pre_exec(move || {
                let limit = libc::rlimit {
                    rlim_cur: bytes as libc::rlim_t,
                    rlim_max: bytes as libc::rlim_t,
                };
                libc::setrlimit(libc::RLIMIT_AS, &limit);
                Ok(())
            });
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = memory_bytes;
    command
}

/// Spawn, capture output, enforce timeout/cancellation, reap the child.
fn execute(
    mut command: Command,
    workdir: &Path,
    limits: Limits,
    cancel: Option<&AtomicBool>,
) -> Result<Outcome, String> {
    std::fs::create_dir_all(workdir)
        .map_err(|e| format!("cannot create working directory {}: {e}", workdir.display()))?;
    let started = Instant::now();
    let mut child: Child = command.spawn().map_err(|e| {
        format!(
            "failed to start {}: {e}",
            command.get_program().to_string_lossy()
        )
    })?;
    let pid = child.id();
    let stdout_reader = child
        .stdout
        .take()
        .map(|out| read_capped(out, MAX_STDOUT_BYTES));
    let stderr_reader = child
        .stderr
        .take()
        .map(|err| read_capped(err, MAX_STDERR_BYTES));

    let mut status = None;
    let mut timed_out = false;
    let mut cancelled = false;
    loop {
        match child.try_wait() {
            Ok(Some(exit)) => {
                status = Some(exit);
                break;
            }
            Ok(None) => {}
            Err(_) => break,
        }
        if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            cancelled = true;
            kill_tree(pid);
            let _ = child.kill();
            break;
        }
        if started.elapsed() >= limits.timeout {
            timed_out = true;
            kill_tree(pid);
            let _ = child.kill();
            break;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    let status = match status {
        Some(exit) => Some(exit),
        None => child.wait().ok(),
    };
    let (stdout, stdout_truncated) = stdout_reader
        .and_then(|handle| handle.join().ok())
        .unwrap_or_default();
    let (stderr, _) = stderr_reader
        .and_then(|handle| handle.join().ok())
        .unwrap_or_default();

    Ok(Outcome {
        exit_code: status.and_then(|exit| exit.code()),
        stdout: String::from_utf8_lossy(&stdout).into_owned(),
        stderr: String::from_utf8_lossy(&stderr).into_owned(),
        duration_ms: started.elapsed().as_millis() as u64,
        timed_out,
        cancelled,
        stdout_truncated,
    })
}

/// Run a Nova script (`nova2.py` or `nova2dl.py`) from `nova_dir`.
pub fn run_nova(
    python: &Path,
    nova_dir: &Path,
    script: &str,
    args: &[String],
    workspace: Workspace<'_>,
    limits: Limits,
    cancel: Option<&AtomicBool>,
) -> Result<Outcome, String> {
    let mut command = base_command(python, workspace, limits.memory_bytes);
    command.arg(nova_dir.join(script)).args(args);
    execute(command, workspace.workdir, limits, cancel)
}

/// Run a Python one-liner (used only to capture the import traceback that
/// Nova's `import_engine()` silently swallows, and in unit tests).
pub fn run_python_code(
    python: &Path,
    code: &str,
    args: &[String],
    workspace: Workspace<'_>,
    limits: Limits,
    cancel: Option<&AtomicBool>,
) -> Result<Outcome, String> {
    let mut command = base_command(python, workspace, limits.memory_bytes);
    command.arg("-c").arg(code).args(args);
    execute(command, workspace.workdir, limits, cancel)
}

/// Workspace that uses one directory as both working directory and home
/// (unit tests only).
#[cfg(test)]
fn self_contained(dir: &Path) -> Workspace<'_> {
    Workspace {
        workdir: dir,
        home: dir,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn python() -> Option<PathBuf> {
        detect_python().ok().map(|runtime| runtime.path)
    }

    #[test]
    fn runtime_files_are_materialised_idempotently() {
        let tmp = tempfile::tempdir().unwrap();
        let nova = tmp.path().join("nova3");
        materialize_runtime(&nova).unwrap();
        assert!(nova.join("nova2.py").exists());
        assert!(nova.join("engines").is_dir());
        materialize_runtime(&nova).unwrap();
        let on_disk = std::fs::read_to_string(nova.join("nova2.py")).unwrap();
        assert!(on_disk.contains("--capabilities"));
        assert!(on_disk.contains("Fabien Devaux"), "licence header kept");
    }

    #[test]
    fn python_is_resolved_to_an_absolute_path() {
        let tmp = tempfile::tempdir().unwrap();
        let name = if cfg!(windows) {
            "fakepython.exe"
        } else {
            "fakepython"
        };
        let file = tmp.path().join(name);
        std::fs::write(&file, b"").unwrap();
        let found = find_in_dirs("fakepython", [tmp.path().to_path_buf()])
            .expect("program on PATH resolves");
        assert!(found.is_absolute());
        if cfg!(windows) {
            // PATHEXT entries are upper-case (.EXE) while the file may be lower-case.
            assert_eq!(
                found.to_string_lossy().to_lowercase(),
                file.to_string_lossy().to_lowercase()
            );
        } else {
            assert_eq!(found, file);
        }
        assert!(find_in_dirs("missing", [tmp.path().to_path_buf()]).is_none());
        // An explicit path is accepted as-is only when it exists.
        assert_eq!(resolve_program(file.to_str().unwrap()), Some(file.clone()));
        assert!(
            resolve_program(tmp.path().join("absent").to_str().unwrap()).is_none(),
            "missing explicit path must not resolve"
        );
    }

    #[test]
    fn version_check_requires_python_3_13() {
        assert!(version_supported("3.13.0"));
        assert!(version_supported("3.14.10"));
        assert!(!version_supported("3.12.9"));
        assert!(!version_supported("2.7.18"));
        assert!(!version_supported("garbage"));
    }

    #[test]
    fn timeout_kills_a_sleeping_process() {
        let Some(python) = python() else { return };
        let tmp = tempfile::tempdir().unwrap();
        let outcome = run_python_code(
            &python,
            "import time; time.sleep(30)",
            &[],
            self_contained(tmp.path()),
            Limits::new(Duration::from_millis(300)),
            None,
        )
        .unwrap();
        assert!(outcome.timed_out);
        assert!(outcome.duration_ms < 5_000);
    }

    #[test]
    fn cancellation_stops_a_running_process() {
        let Some(python) = python() else { return };
        let tmp = tempfile::tempdir().unwrap();
        let flag = std::sync::Arc::new(AtomicBool::new(false));
        let flag_thread = flag.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(250));
            flag_thread.store(true, Ordering::Relaxed);
        });
        let outcome = run_python_code(
            &python,
            "import time; time.sleep(30)",
            &[],
            self_contained(tmp.path()),
            Limits::new(Duration::from_secs(30)),
            Some(flag.as_ref()),
        )
        .unwrap();
        assert!(outcome.cancelled);
        assert!(outcome.duration_ms < 5_000);
    }

    #[test]
    fn plugin_environment_is_scrubbed() {
        let Some(python) = python() else { return };
        let tmp = tempfile::tempdir().unwrap();
        let outcome = run_python_code(
            &python,
            "import os; print('|'.join(f'{k}={v}' for k, v in sorted(os.environ.items())))",
            &[],
            self_contained(tmp.path()),
            Limits::new(Duration::from_secs(10)),
            None,
        )
        .unwrap();
        assert!(outcome.success());
        // Only the variables Python needs reach a plugin process.
        let mut allowed = vec![
            "PATH",
            "HOME",
            "TMPDIR",
            "LANG",
            "LC_ALL",
            "XDG_DATA_HOME",
            "XDG_CACHE_HOME",
            "LC_CTYPE",
            "MALLOC_ARENA_MAX",
        ];
        if cfg!(windows) {
            // Winsock and the DLL loader need these on Windows, and the
            // Microsoft Store Python adds PYTHONUSERBASE itself.
            allowed.extend([
                "SystemRoot",
                "windir",
                "SystemDrive",
                "TEMP",
                "TMP",
                "PYTHONUSERBASE",
                "USERPROFILE",
                "APPDATA",
                "LOCALAPPDATA",
            ]);
        }
        for entry in outcome.stdout.split('|').filter(|e| !e.trim().is_empty()) {
            let (name, value) = entry.split_once('=').unwrap_or((entry, ""));
            // Python upper-cases environment names on Windows.
            let known = allowed
                .iter()
                .any(|ok| ok.eq_ignore_ascii_case(name) || *ok == name);
            assert!(
                known,
                "unexpected variable leaked to plugin: {name}={value}"
            );
            assert!(
                !value.contains("/run/user") && !value.contains("tok"),
                "path or token leaked: {name}={value}"
            );
        }
        assert!(
            outcome
                .stdout
                .contains(&format!("HOME={}", tmp.path().display())),
            "HOME must be the plugin workspace: {}",
            outcome.stdout
        );
    }
}
