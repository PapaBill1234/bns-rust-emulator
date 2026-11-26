//! The resident memory of this process.
//!
//! Linux: the `VmRSS` line of `/proc/self/status` (in kB; no page size guess).
//! Other systems: `None`, and the report prints `n/a`. There is no `unsafe` code
//! and no custom allocator.

/// The resident set size in bytes, or `None` when the system does not give it.
#[must_use]
pub fn resident_bytes() -> Option<u64> {
    #[cfg(target_os = "linux")]
    {
        parse_status(&std::fs::read_to_string("/proc/self/status").ok()?)
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

/// Reads `VmRSS:   123456 kB` from the text of `/proc/<pid>/status`.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn parse_status(text: &str) -> Option<u64> {
    let line = text.lines().find_map(|l| l.strip_prefix("VmRSS:"))?;
    let kb: u64 = line.trim().strip_suffix("kB")?.trim().parse().ok()?;
    kb.checked_mul(1024)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_status_reads_the_vmrss_line() {
        let text = "Name:\tloadsim\nVmPeak:\t  999 kB\nVmRSS:\t    2048 kB\nThreads:\t1\n";
        assert_eq!(parse_status(text), Some(2048 * 1024));
    }

    #[test]
    fn parse_status_bad_text_gives_none() {
        assert_eq!(parse_status(""), None);
        assert_eq!(parse_status("VmRSS: lots kB\n"), None);
        assert_eq!(parse_status("VmRSS: 12 pages\n"), None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn resident_bytes_is_some_on_linux() {
        assert!(resident_bytes().is_some_and(|b| b > 0));
    }
}
