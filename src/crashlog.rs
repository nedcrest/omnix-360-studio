//! A panic's report kept on disk (the user, 2026-11-27: Omnix closed
//! while a stinger's sound was switched off and again during a luma fade,
//! started from the desktop, where nothing it printed was seen). Each
//! panic is added to `crash.log` in Omnix's cache folder, with the time,
//! the version, the thread, where and why, and the stack; then Rust's own
//! report runs as before.

use std::io::Write;

/// The log's file name in the cache folder.
pub const FILE: &str = "crash.log";

/// Keeps every panic's report from now on (called once, at the start).
pub fn install() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let stack = std::backtrace::Backtrace::force_capture().to_string();
        let thread = std::thread::current().name().unwrap_or("unnamed").to_owned();
        let when = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let text = report(&when, &thread, &info.to_string(), &stack);
        if let Some(dir) = crate::fsutil::cache_dir() {
            let _ = std::fs::create_dir_all(&dir);
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join(FILE)) {
                let _ = f.write_all(text.as_bytes());
            }
        }
        before(info);
    }));
}

/// One panic's entry: when, which version and thread, what it said and
/// where, its stack.
pub fn report(when: &str, thread: &str, panic: &str, stack: &str) -> String {
    format!("=== {when} · Omnix {} · thread «{thread}»\n{panic}\n{stack}\n", env!("CARGO_PKG_VERSION"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_panics_entry_says_when_where_and_why() {
        let r = super::report("2030-05-01 12:00:00", "main", "panicked at src/x.rs:3:9:\nno such cut", "0: omnix::x");
        assert!(r.starts_with("=== 2030-05-01 12:00:00 · Omnix ") && r.contains("thread «main»") && r.contains("src/x.rs:3:9") && r.contains("0: omnix::x"));
    }
}
