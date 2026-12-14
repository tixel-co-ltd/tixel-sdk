use std::fmt::{Arguments, Display};
use std::fs::File;
use std::io::{IsTerminal, Write};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const BAR_WIDTH: usize = 30;

struct Report {
    file: File,
    path: PathBuf,
    tty: bool,
    total: u64,
    done: u64,
    status: String,
    shown: Option<(u64, String)>,
    drawn_len: usize,
}

static REPORT: Mutex<Option<Report>> = Mutex::new(None);

macro_rules! log {
    ($($arg:tt)*) => { $crate::report::write_line(format_args!($($arg)*)) };
}
pub(crate) use log;

pub fn init() -> std::io::Result<PathBuf> {
    let (date, time, _) = utc_parts(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default(),
    );
    let stamp = format!("{date}-{time}").replace([':', '-'], "");
    let path = std::env::temp_dir().join(format!("tixel-firmware-update-{stamp}.log"));
    let file = File::create(&path)?;
    *REPORT.lock().unwrap() = Some(Report {
        file,
        path: path.clone(),
        tty: std::io::stderr().is_terminal(),
        total: 0,
        done: 0,
        status: String::new(),
        shown: None,
        drawn_len: 0,
    });
    Ok(path)
}

pub fn path() -> Option<PathBuf> {
    REPORT.lock().unwrap().as_ref().map(|r| r.path.clone())
}

pub fn write_line(args: Arguments) {
    if let Some(r) = REPORT.lock().unwrap().as_mut() {
        r.write_log(args);
    }
}

pub fn status(msg: impl Display) {
    with_bar(|r| {
        r.write_log(format_args!("{msg}"));
        r.status = msg.to_string();
    });
}

pub fn add_total(n: u64) {
    with_bar(|r| r.total += n);
}

pub fn advance(n: u64) {
    with_bar(|r| r.done = r.done.saturating_add(n).min(r.total));
}

pub fn println(line: impl Display) {
    let mut report = REPORT.lock().unwrap();
    if let Some(r) = report.as_mut() {
        r.write_log(format_args!("{line}"));
        r.clear();
    }
    eprintln!("{line}");
}

fn with_bar(f: impl FnOnce(&mut Report)) {
    if let Some(r) = REPORT.lock().unwrap().as_mut() {
        f(r);
        r.draw();
    }
}

impl Report {
    fn write_log(&mut self, args: Arguments) {
        let (date, time, millis) = utc_parts(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default(),
        );
        let _ = writeln!(self.file, "{date}T{time}.{millis:03}Z {args}");
    }

    fn draw(&mut self) {
        let percent = (self.done * 100).checked_div(self.total).unwrap_or(0);
        if self.tty {
            let filled = BAR_WIDTH * percent as usize / 100;
            let line = format!(
                "[{}{}] {percent:3}% {}",
                "#".repeat(filled),
                "-".repeat(BAR_WIDTH - filled),
                self.status
            );
            eprint!("\r{line:<width$}", width = self.drawn_len);
            let _ = std::io::stderr().flush();
            self.drawn_len = line.chars().count();
        } else if self.shown.as_ref() != Some(&(percent, self.status.clone())) {
            eprintln!("{}", progress_line(percent, &self.status));
            self.shown = Some((percent, self.status.clone()));
        }
    }

    fn clear(&mut self) {
        if self.drawn_len > 0 {
            eprint!("\r{:width$}\r", "", width = self.drawn_len);
            self.drawn_len = 0;
        }
    }
}

fn progress_line(percent: u64, status: &str) -> String {
    format!("[{percent:3}%] {status}")
}

fn utc_parts(since_epoch: std::time::Duration) -> (String, String, u32) {
    let secs = since_epoch.as_secs();
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (
        format!("{year:04}-{month:02}-{day:02}"),
        format!("{:02}:{:02}:{:02}", rem / 3600, rem / 60 % 60, rem % 60),
        since_epoch.subsec_millis(),
    )
}

pub fn built_at(raw: &str) -> String {
    match raw
        .strip_suffix("s-since-epoch")
        .and_then(|secs| secs.parse().ok())
    {
        Some(secs) => {
            let (date, time, _) = utc_parts(std::time::Duration::from_secs(secs));
            format!("{date} {time} UTC")
        }
        None => raw.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_build_time_is_shown_in_utc() {
        assert_eq!(built_at("0s-since-epoch"), "1970-01-01 00:00:00 UTC");
        assert_eq!(
            built_at("951782400s-since-epoch"),
            "2000-02-29 00:00:00 UTC"
        );
        assert_eq!(
            built_at("1796973796s-since-epoch"),
            "2026-12-11 07:23:16 UTC"
        );
        assert_eq!(built_at("2026-04-29T00:00:00Z"), "2026-04-29T00:00:00Z");
    }

    #[test]
    fn a_progress_line_carries_the_percentage_and_the_status() {
        assert_eq!(progress_line(5, "Writing"), "[  5%] Writing");
    }
}
