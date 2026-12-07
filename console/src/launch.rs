use std::path::PathBuf;

pub(crate) fn tool_bin(name: &str) -> std::io::Result<PathBuf> {
    let exe = std::env::current_exe()?;
    let exe_dir = exe.parent().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "could not resolve the console executable directory",
        )
    })?;
    Ok(exe_dir.join(format!("{name}{}", std::env::consts::EXE_SUFFIX)))
}
