//! A small log file next to the database, for problems worth knowing about
//! but not worth interrupting anyone: a broken manifest, a missing folder.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::paths;

const MAX_BYTES: u64 = 1024 * 1024;

pub fn write(message: &str) {
    let Some(dir) = paths::data_dir() else {
        return;
    };
    let file = dir.join("atelier.log");
    // Keep one older file, so the log never grows past about 2 MB.
    if fs::metadata(&file).is_ok_and(|meta| meta.len() > MAX_BYTES) {
        let _ = fs::rename(&file, dir.join("atelier.old.log"));
    }
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    if let Ok(mut out) = OpenOptions::new().create(true).append(true).open(file) {
        let _ = writeln!(out, "{} {message}", timestamp());
    }
}

/// The current time in UTC, like 2026-12-20 21:04:05.
fn timestamp() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs());
    let (days, time) = (seconds / 86_400, seconds % 86_400);
    let (year, month, day) = civil_date(days as i64);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}",
        time / 3600,
        time % 3600 / 60,
        time % 60
    )
}

/// Days since 1970-01-01 to a calendar date (Howard Hinnant's algorithm).
fn civil_date(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::civil_date;

    #[test]
    fn dates() {
        assert_eq!(civil_date(0), (1970, 1, 1));
        assert_eq!(civil_date(20_442), (2025, 12, 20));
        assert_eq!(civil_date(11_016), (2000, 2, 29));
    }
}
