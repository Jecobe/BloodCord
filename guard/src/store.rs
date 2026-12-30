//! Where the tokens live, and files only this user can read.
use std::io::Write;
use std::path::PathBuf;

/// `~/.config/bloodcord` on Linux, `%APPDATA%\\bloodcord` on Windows.
pub fn dir() -> Result<PathBuf, String> {
    let (var, under) = if cfg!(windows) { ("APPDATA", "bloodcord") } else { ("HOME", ".config/bloodcord") };
    std::env::var_os(var).map(|home| PathBuf::from(home).join(under)).ok_or_else(|| format!("{var} is not set"))
}

/// The token in `file`, refused if other users could read it.
pub fn load(file: &str, how: &str) -> Result<String, String> {
    let path = dir()?.join(file);
    let meta = std::fs::metadata(&path).map_err(|_| format!("no {}: {how}", path.display()))?;
    // On Windows the user's AppData folder is already private to them.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o077 != 0 {
            return Err(format!("{0} is readable by others; run: chmod 600 {0}", path.display()));
        }
    }
    let _ = meta;
    Ok(std::fs::read_to_string(&path).map_err(|e| e.to_string())?.trim().trim_matches('"').to_string())
}

pub fn save(file: &str, token: &str) -> std::io::Result<PathBuf> {
    let dir = dir().map_err(std::io::Error::other)?;
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(file);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut out = options.open(&path)?;
    #[cfg(unix)]
    out.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
    writeln!(out, "{token}")?;
    Ok(path)
}

pub fn exists(file: &str) -> bool {
    dir().is_ok_and(|d| d.join(file).exists())
}

pub fn remove(file: &str) -> std::io::Result<()> {
    std::fs::remove_file(dir().map_err(std::io::Error::other)?.join(file))
}
