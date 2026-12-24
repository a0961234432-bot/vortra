use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use thiserror::Error;
use vortra_core::config::WingSmokeSpec;
use vortra_core::contract::WorkerMeta;

#[derive(Debug, Error)]
pub enum SandboxError {
    #[error("Worker executable not found: {0}")]
    WorkerNotFound(String),
    #[error("Failed to create temp directory: {0}")]
    TempDir(std::io::Error),
    #[error("Failed to serialize worker input JSON: {0}")]
    Serialize(serde_json::Error),
    #[error("Failed to spawn worker subprocess: {0}")]
    Spawn(std::io::Error),
    #[cfg(windows)]
    #[error("Win32 Job Object error during {op}: code {code}")]
    JobObject { op: &'static str, code: u32 },
    #[error("Worker timed out after {0:?}")]
    Timeout(Duration),
    #[error("Worker exited with non-zero status ({code:?}): {stderr}")]
    NonZeroExit { code: Option<i32>, stderr: String },
    #[error("Failed to read worker output ({path}): {source}")]
    ReadOutput {
        path: String,
        source: std::io::Error,
    },
    #[error("Invalid worker metadata JSON: {0}")]
    InvalidMeta(serde_json::Error),
    #[error("Worker task panicked: {0}")]
    Join(String),
}

pub struct WorkerOutput {
    pub step_bytes: Vec<u8>,
    pub vbm1_bytes: Vec<u8>,
    pub meta: WorkerMeta,
    pub wall_ms: f64,
}

#[cfg(windows)]
mod win_job {
    use std::ptr;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, TerminateJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_ACTIVE_PROCESS, JOB_OBJECT_LIMIT_JOB_MEMORY,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };

    pub struct JobGuard(HANDLE);

    // SAFETY: Win32 Job Object handle is thread-safe for assignment/termination/close.
    unsafe impl Send for JobGuard {}
    unsafe impl Sync for JobGuard {}

    impl JobGuard {
        pub fn new(memory_limit_bytes: usize, active_process_limit: u32) -> Result<Self, u32> {
            // SAFETY: Null security attributes & name create an anonymous local Job Object.
            let handle = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
            if handle.is_null() {
                return Err(unsafe { GetLastError() });
            }

            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
                | JOB_OBJECT_LIMIT_JOB_MEMORY
                | JOB_OBJECT_LIMIT_ACTIVE_PROCESS;
            info.BasicLimitInformation.ActiveProcessLimit = active_process_limit;
            info.JobMemoryLimit = memory_limit_bytes;

            let ok = unsafe {
                SetInformationJobObject(
                    handle,
                    JobObjectExtendedLimitInformation,
                    (&info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                    std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                )
            };
            if ok == 0 {
                let err = unsafe { GetLastError() };
                unsafe { CloseHandle(handle) };
                return Err(err);
            }
            Ok(Self(handle))
        }

        pub fn assign_process(&self, process_handle: HANDLE) -> Result<(), u32> {
            let ok = unsafe { AssignProcessToJobObject(self.0, process_handle) };
            if ok == 0 {
                return Err(unsafe { GetLastError() });
            }
            Ok(())
        }

        pub fn terminate(&self, exit_code: u32) {
            unsafe {
                let _ = TerminateJobObject(self.0, exit_code);
            }
        }
    }

    impl Drop for JobGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = TerminateJobObject(self.0, 1);
                let _ = CloseHandle(self.0);
            }
        }
    }
}

/// Run `vortra-brep.exe` in an isolated temp directory with Win32 Job Object limits
/// (no-admin memory limit, active process limit, kill-on-close, scrubbed environment, timeout).
pub async fn run_brep_worker(
    worker_bin: PathBuf,
    spec: WingSmokeSpec,
    timeout: Duration,
    memory_limit_bytes: usize,
) -> Result<WorkerOutput, SandboxError> {
    if !worker_bin.is_file() {
        return Err(SandboxError::WorkerNotFound(
            worker_bin.display().to_string(),
        ));
    }

    tokio::task::spawn_blocking(move || {
        execute_blocking(&worker_bin, &spec, timeout, memory_limit_bytes)
    })
    .await
    .map_err(|e| SandboxError::Join(e.to_string()))?
}

#[cfg_attr(not(windows), allow(unused_variables))]
fn execute_blocking(
    worker_bin: &Path,
    spec: &WingSmokeSpec,
    timeout: Duration,
    memory_limit_bytes: usize,
) -> Result<WorkerOutput, SandboxError> {
    let temp_dir = tempfile::Builder::new()
        .prefix("vortra-brep-")
        .tempdir()
        .map_err(SandboxError::TempDir)?;
    let input_path = temp_dir.path().join("spec.json");
    let step_path = temp_dir.path().join("out.step");
    let mesh_path = temp_dir.path().join("out.vbm");
    let meta_path = temp_dir.path().join("out.json");

    let spec_json = serde_json::to_vec_pretty(spec).map_err(SandboxError::Serialize)?;
    std::fs::write(&input_path, spec_json).map_err(SandboxError::TempDir)?;

    let worker_dir = worker_bin.parent().unwrap_or_else(|| Path::new("."));
    let mut cmd = Command::new(worker_bin);
    cmd.arg("--input")
        .arg(&input_path)
        .arg("--step-out")
        .arg(&step_path)
        .arg("--mesh-out")
        .arg(&mesh_path)
        .arg("--meta-out")
        .arg(&meta_path)
        .current_dir(temp_dir.path())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env_clear();

    // Minimal scrubbed environment so OCCT finds only its adjacent DLLs + Win32 system DLLs.
    cmd.env("PATH", worker_dir);
    if let Ok(sysroot) = std::env::var("SYSTEMROOT") {
        cmd.env("SYSTEMROOT", sysroot);
    }
    if let Ok(windir) = std::env::var("WINDIR") {
        cmd.env("WINDIR", windir);
    }
    cmd.env("TEMP", temp_dir.path());
    cmd.env("TMP", temp_dir.path());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    #[cfg(windows)]
    let job = win_job::JobGuard::new(memory_limit_bytes, 4).map_err(|code| {
        SandboxError::JobObject {
            op: "Create/ConfigureJobObject",
            code,
        }
    })?;

    let start = Instant::now();
    let mut child = cmd.spawn().map_err(SandboxError::Spawn)?;

    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        let proc_handle = child.as_raw_handle() as windows_sys::Win32::Foundation::HANDLE;
        if let Err(code) = job.assign_process(proc_handle) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(SandboxError::JobObject {
                op: "AssignProcessToJobObject",
                code,
            });
        }
    }

    let status = loop {
        match child.try_wait().map_err(SandboxError::Spawn)? {
            Some(s) => break s,
            None => {
                if start.elapsed() >= timeout {
                    #[cfg(windows)]
                    job.terminate(1);
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(SandboxError::Timeout(timeout));
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    };

    let wall_ms = start.elapsed().as_secs_f64() * 1000.0;
    let output = child.wait_with_output().map_err(SandboxError::Spawn)?;
    if !status.success() {
        return Err(SandboxError::NonZeroExit {
            code: status.code(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }

    let step_bytes = std::fs::read(&step_path).map_err(|source| SandboxError::ReadOutput {
        path: step_path.display().to_string(),
        source,
    })?;
    let vbm1_bytes = std::fs::read(&mesh_path).map_err(|source| SandboxError::ReadOutput {
        path: mesh_path.display().to_string(),
        source,
    })?;
    let meta_bytes = std::fs::read(&meta_path).map_err(|source| SandboxError::ReadOutput {
        path: meta_path.display().to_string(),
        source,
    })?;
    let meta: WorkerMeta = serde_json::from_slice(&meta_bytes).map_err(SandboxError::InvalidMeta)?;

    Ok(WorkerOutput {
        step_bytes,
        vbm1_bytes,
        meta,
        wall_ms,
    })
}
