//! Gives freed heap memory back to the operating system.
//!
//! glibc keeps the memory freed by the program in its arenas for later
//! allocations instead of returning it, so after the model load and each
//! transcription (large temporary buffers: audio, mel features, encoder
//! output) the process keeps hundreds of MiB it no longer uses
//! (Kieirra/murmure#530). Measured on Ubuntu 24.04 (glibc 2.39) with the
//! 0.6B int8 model, as private memory (RssAnon + swap):
//!
//! - idle 60 s after launch: 1662 MiB, 1214 MiB right after `malloc_trim(0)`;
//! - transcribing a 14 min file: peak 2122 MiB, 1943 MiB when trimming
//!   every 0.5 s, same text and same duration.
//!
//! `MALLOC_MMAP_THRESHOLD_` / `MALLOC_TRIM_THRESHOLD_` give the same saving
//! but made the transcription 16% slower, so the trim runs only at the end of
//! the heavy steps. Other allocators (Windows, macOS, musl) return memory on
//! their own: there it does nothing.

/// Returns the free pages of every glibc arena to the system. Takes a few
/// milliseconds, so call it after a heavy step, not in a hot loop.
pub fn release_freed_memory() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        // SAFETY: malloc_trim only walks glibc's own arenas under their
        // locks; it is safe to call from any thread at any time.
        let released = unsafe { libc::malloc_trim(0) };
        log::debug!("malloc_trim released memory: {}", released == 1);
    }
}

#[cfg(test)]
mod tests {
    use super::release_freed_memory;

    // How much it gives back depends on the whole process (other tests
    // allocate in parallel), so this only checks the call links and returns.
    #[test]
    fn can_be_called_after_freeing_memory() {
        let blocks: Vec<Vec<u8>> = (0..1024).map(|i| vec![i as u8; 16 * 1024]).collect();
        drop(blocks);
        release_freed_memory();
    }
}
