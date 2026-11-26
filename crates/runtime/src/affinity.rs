//! Pins a thread to one core. Best effort: a failure is not an error.

/// Pins the current thread to the core with index `index` (modulo the number
/// of cores that the process may use). Returns `true` on success.
#[cfg(target_os = "linux")]
pub(crate) fn pin_current_thread(index: usize) -> bool {
    let size = size_of::<libc::cpu_set_t>();
    // SAFETY: `cpu_set_t` is a plain bit array. All zero bits is a valid value.
    let mut allowed: libc::cpu_set_t = unsafe { core::mem::zeroed() };
    // SAFETY: `allowed` is a valid `cpu_set_t` of `size` bytes. Pid 0 is the current thread.
    if unsafe { libc::sched_getaffinity(0, size, &raw mut allowed) } != 0 {
        return false;
    }
    let max = usize::try_from(libc::CPU_SETSIZE).unwrap_or(0);
    // SAFETY: `cpu` is below `CPU_SETSIZE`, so the bit is in the set.
    let is_set = |cpu: usize| unsafe { libc::CPU_ISSET(cpu, &allowed) };
    let count = (0..max).filter(|&cpu| is_set(cpu)).count();
    if count == 0 {
        return false;
    }
    let Some(cpu) = (0..max).filter(|&cpu| is_set(cpu)).nth(index % count) else {
        return false;
    };
    // SAFETY: as above, all zero bits is a valid `cpu_set_t`.
    let mut one: libc::cpu_set_t = unsafe { core::mem::zeroed() };
    // SAFETY: `cpu` is below `CPU_SETSIZE`.
    unsafe { libc::CPU_SET(cpu, &mut one) };
    // SAFETY: `one` is a valid `cpu_set_t` of `size` bytes.
    unsafe { libc::sched_setaffinity(0, size, &raw const one) == 0 }
}

/// Pins the current thread to the core with index `index` (modulo the number
/// of cores, at most 64). Returns `true` on success.
#[cfg(windows)]
pub(crate) fn pin_current_thread(index: usize) -> bool {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadAffinityMask};
    let cores = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(usize::BITS as usize);
    let mask = 1usize << (index % cores);
    // SAFETY: `GetCurrentThread` gives a pseudo handle that is always valid
    // for the calling thread. `SetThreadAffinityMask` only reads its arguments.
    unsafe { SetThreadAffinityMask(GetCurrentThread(), mask) != 0 }
}

/// This system has no pin function in the runtime.
#[cfg(not(any(target_os = "linux", windows)))]
pub(crate) fn pin_current_thread(_index: usize) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pin_current_thread_does_not_fail_hard() {
        // Run in a new thread: do not change the affinity of the test thread.
        let ok = std::thread::spawn(|| pin_current_thread(1)).join().unwrap();
        if cfg!(target_os = "linux") {
            assert!(ok);
        }
    }
}
