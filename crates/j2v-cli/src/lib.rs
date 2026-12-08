pub mod commands;
pub mod mcp;
pub mod project_load;
pub mod time_selector;

/// Grows a pipe's kernel buffer to `bytes` (Linux `F_SETPIPE_SZ`).
///
/// The default 64 KB buffer makes every frame copy pay a huge number of
/// small reads and writes. The kernel silently keeps the old size when the
/// request exceeds the system limit, so failures are ignored.
///
/// `F_SETPIPE_SZ` is a Linux-specific `fcntl`; on other platforms the
/// default buffer size is kept.
#[cfg(target_os = "linux")]
pub fn enlarge_pipe_buffer(pipe: &impl std::os::unix::io::AsRawFd, bytes: usize) {
    const F_SETPIPE_SZ: libc::c_int = 1031;
    let max_pipe = std::fs::read_to_string("/proc/sys/fs/pipe-max-size")
        .ok()
        .and_then(|s| s.trim().parse::<usize>().ok())
        .filter(|&n| n > 0);
    let clamped = match max_pipe {
        Some(cap) => bytes.min(cap),
        None => bytes,
    }
    .min(libc::c_int::MAX as usize);
    let fd = pipe.as_raw_fd();
    // SAFETY: `pipe` owns a valid file descriptor for the whole call.
    let rc = unsafe { libc::fcntl(fd, F_SETPIPE_SZ, clamped as libc::c_int) };
    if rc < 0 && clamped > 1024 * 1024 {
        // Unprivileged Linux environments commonly cap pipes at 1 MiB; if
        // `/proc/sys/fs/pipe-max-size` wasn't readable, fall back to 1 MiB
        // instead of silently remaining at the 64 KiB kernel default.
        // SAFETY: `fd` remains a valid open descriptor owned by `pipe`.
        unsafe {
            libc::fcntl(fd, F_SETPIPE_SZ, (1024 * 1024) as libc::c_int);
        }
    }
}

#[cfg(not(target_os = "linux"))]
pub fn enlarge_pipe_buffer<P>(_pipe: &P, _bytes: usize) {}

/// Picks the default render worker thread count.
///
/// Software encoders (like `libx264`) need half the logical CPUs, whereas
/// hardware encoders (`qsv`, `nvenc`, `amf`, `videotoolbox`, `vaapi`) offload
/// encoding to the GPU media engine so render workers can use `cores - 1`.
pub fn default_render_threads(hw_encoder: bool) -> usize {
    std::thread::available_parallelism()
        .map(|n| {
            let cores = n.get();
            if hw_encoder {
                cores.saturating_sub(1).max(1)
            } else {
                (cores / 2).max(1)
            }
        })
        .unwrap_or(1)
}

/// Owned write end of the FFmpeg stdin pipe.
pub enum FfmpegStdinPipe {
    Child(std::process::ChildStdin),
    #[cfg(windows)]
    File(std::fs::File),
}

impl std::io::Write for FfmpegStdinPipe {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self {
            Self::Child(s) => s.write(buf),
            #[cfg(windows)]
            Self::File(f) => f.write(buf),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            Self::Child(s) => s.flush(),
            #[cfg(windows)]
            Self::File(f) => f.flush(),
        }
    }
}

fn spawn_with_default_pipe(
    cmd: &mut std::process::Command,
) -> std::io::Result<(std::process::Child, FfmpegStdinPipe)> {
    let mut child = cmd.stdin(std::process::Stdio::piped()).spawn()?;
    let stdin = child
        .stdin
        .take()
        .ok_or_else(|| std::io::Error::other("missing stdin"))?;
    Ok((child, FfmpegStdinPipe::Child(stdin)))
}

/// Spawns `cmd` with a stdin pipe sized to `pipe_bytes`.
///
/// On Windows, anonymous pipes cannot be resized after `spawn()`, so this
/// creates the pipe upfront with `CreatePipe(..., pipe_bytes)` and clears
/// inheritance on the write handle so closing the parent end delivers EOF
/// immediately. Falls back cleanly to `Stdio::piped()` if `CreatePipe` fails.
pub fn spawn_with_large_stdin_pipe(
    cmd: &mut std::process::Command,
    pipe_bytes: usize,
) -> std::io::Result<(std::process::Child, FfmpegStdinPipe)> {
    #[cfg(windows)]
    {
        use std::os::windows::io::{FromRawHandle, OwnedHandle, RawHandle};
        use windows_sys::Win32::Foundation::{
            CloseHandle, HANDLE, HANDLE_FLAG_INHERIT, SetHandleInformation,
        };
        use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
        use windows_sys::Win32::System::Pipes::CreatePipe;

        let mut read_raw: HANDLE = std::ptr::null_mut();
        let mut write_raw: HANDLE = std::ptr::null_mut();
        let sa = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: std::ptr::null_mut(),
            bInheritHandle: 1,
        };
        let requested_size = pipe_bytes.min(u32::MAX as usize) as u32;
        // SAFETY: `read_raw`, `write_raw`, and `sa` are valid stack pointers.
        let created = unsafe { CreatePipe(&mut read_raw, &mut write_raw, &sa, requested_size) };
        if created == 0 {
            return spawn_with_default_pipe(cmd);
        }

        // Prevent the child process from inheriting the write handle; otherwise
        // closing the parent's writer would never signal EOF to FFmpeg.
        // SAFETY: `write_raw` is a valid pipe handle returned by `CreatePipe`.
        let cleared = unsafe { SetHandleInformation(write_raw, HANDLE_FLAG_INHERIT, 0) };
        if cleared == 0 {
            unsafe {
                CloseHandle(read_raw);
                CloseHandle(write_raw);
            }
            return spawn_with_default_pipe(cmd);
        }

        // SAFETY: Both raw handles are exclusively owned after `CreatePipe`.
        let read_owned = unsafe { OwnedHandle::from_raw_handle(read_raw as RawHandle) };
        let write_owned = unsafe { OwnedHandle::from_raw_handle(write_raw as RawHandle) };
        let read_stdio = std::process::Stdio::from(read_owned);
        let write_file = std::fs::File::from(write_owned);

        cmd.stdin(read_stdio);
        let child = cmd.spawn();
        cmd.stdin(std::process::Stdio::null());
        let child = child?;
        Ok((child, FfmpegStdinPipe::File(write_file)))
    }

    #[cfg(not(windows))]
    {
        let (child, pipe) = spawn_with_default_pipe(cmd)?;
        let FfmpegStdinPipe::Child(ref stdin) = pipe;
        enlarge_pipe_buffer(stdin, pipe_bytes);
        Ok((child, pipe))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn spawn_with_large_stdin_pipe_delivers_4mb_and_eof() {
        let mut cmd = if cfg!(windows) {
            let mut c = std::process::Command::new("findstr");
            c.args(["/R", "^"]);
            c
        } else {
            let mut c = std::process::Command::new("sh");
            c.args(["-c", "cat > /dev/null"]);
            c
        };
        cmd.stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());

        let (mut child, mut stdin) =
            spawn_with_large_stdin_pipe(&mut cmd, 4 * 1024 * 1024).expect("spawn");
        let line = b"0123456789abcdef0123456789abcdef\n";
        let mut payload = Vec::with_capacity(4 * 1024 * 1024 + line.len());
        while payload.len() < 4 * 1024 * 1024 {
            payload.extend_from_slice(line);
        }
        stdin.write_all(&payload).expect("write 4MB");
        drop(stdin);

        let status = child.wait().expect("wait child");
        assert!(status.success(), "child exited with status {:?}", status);
    }

    #[test]
    fn default_render_threads_scales_for_hardware_encoders() {
        let hw = default_render_threads(true);
        let sw = default_render_threads(false);
        assert!(hw >= 1);
        assert!(sw >= 1);
        assert!(hw >= sw);
    }
}
