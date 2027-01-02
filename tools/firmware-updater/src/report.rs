use std::{
    fmt::Arguments,
    fs::File,
    io::Write,
    path::{Path, PathBuf},
    sync::{LazyLock, OnceLock},
};

use indicatif::{MultiProgress, ProgressBar, ProgressFinish, ProgressStyle};
use jiff::Timestamp;

static LOG_FILE: OnceLock<(PathBuf, File)> = OnceLock::new();
static BARS: LazyLock<MultiProgress> = LazyLock::new(MultiProgress::new);

macro_rules! log {
    ($($arg:tt)*) => { $crate::report::write_line(format_args!($($arg)*)) };
}
pub(crate) use log;

pub fn init() -> std::io::Result<()> {
    let stamp = Timestamp::now().strftime("%Y%m%d%H%M%S");
    let path = std::env::temp_dir().join(format!("tixel-firmware-update-{stamp}.log"));
    let file = File::create(&path)?;
    let _ = LOG_FILE.set((path, file));
    Ok(())
}

pub fn path() -> Option<&'static Path> {
    LOG_FILE.get().map(|(path, _)| path.as_path())
}

pub fn write_line(args: Arguments) {
    let line = format!(
        "{} {args}\n",
        Timestamp::now().strftime("%Y-%m-%dT%H:%M:%S%.3fZ")
    );
    BARS.suspend(|| eprint!("{line}"));
    if let Some((_, file)) = LOG_FILE.get() {
        let _ = (&*file).write_all(line.as_bytes());
    }
}

pub fn progress(total: usize) -> ProgressBar {
    BARS.add(
        ProgressBar::new(total as u64)
            .with_style(
                ProgressStyle::with_template("[{bar:30}] {percent:>3}% ({pos}/{len})")
                    .expect("the template is valid")
                    .progress_chars("##-"),
            )
            .with_finish(ProgressFinish::AndClear),
    )
}
