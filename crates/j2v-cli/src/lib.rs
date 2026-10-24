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
    // SAFETY: `pipe` owns a valid file descriptor for the whole call.
    unsafe {
        libc::fcntl(pipe.as_raw_fd(), F_SETPIPE_SZ, bytes as libc::c_int);
    }
}

#[cfg(not(target_os = "linux"))]
pub fn enlarge_pipe_buffer<P>(_pipe: &P, _bytes: usize) {}
