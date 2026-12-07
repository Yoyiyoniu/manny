use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Un elemento ya en la papelera, con lo necesario para devolverlo (rollback).
pub struct Trashed {
    pub original: PathBuf,
    pub file: PathBuf,
    pub info: PathBuf,
}

pub fn default_dir(home: &Path) -> Option<PathBuf> {
    Some(home.join(".local/share/Trash"))
}

/// Mueve `path` a la papelera `dir`. Un symlink se mueve como symlink.
pub fn trash(path: &Path, dir: Option<&Path>) -> Result<Trashed, String> {
    let dir = dir.ok_or_else(|| format!("{}: no trash directory", path.display()))?;
    let err = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    let (files, info) = (dir.join("files"), dir.join("info"));
    for dir in [&files, &info] {
        fs::create_dir_all(dir).map_err(|e| err(dir, e))?;
    }
    let name = path.file_name().ok_or_else(|| format!("{}: no file name", path.display()))?.to_string_lossy().to_string();
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let body = format!("[Trash Info]\nPath={}\nDeletionDate={}\n", encode(path), utc(secs));
    for n in 1.. {
        let candidate = if n == 1 { name.clone() } else { format!("{name}.{n}") };
        let file = files.join(&candidate);
        let info_path = info.join(format!("{candidate}.trashinfo"));
        // symlink_metadata también ve los symlinks rotos, que ocupan el nombre aunque `exists` diga que no.
        if fs::symlink_metadata(&file).is_ok() {
            continue;
        }
        // create_new reserva el nombre de forma atómica, como pide la especificación freedesktop.
        let mut f = match OpenOptions::new().write(true).create_new(true).open(&info_path) {
            Ok(f) => f,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(err(&info_path, e)),
        };
        // shortcut: rename solo funciona en el mismo sistema de archivos; sin la papelera $topdir/.Trash-$uid de otros discos.
        if let Err(e) = f.write_all(body.as_bytes()).and_then(|()| fs::rename(path, &file)) {
            let _ = fs::remove_file(&info_path);
            return Err(err(path, e));
        }
        return Ok(Trashed { original: path.to_path_buf(), file, info: info_path });
    }
    unreachable!("1.. no termina")
}

/// Deshace `trash`: devuelve el archivo a su ruta y borra su `.trashinfo`.
pub fn untrash(t: &Trashed) -> Result<(), String> {
    fs::rename(&t.file, &t.original).map_err(|e| format!("{}: {e}", t.original.display()))?;
    fs::remove_file(&t.info).map_err(|e| format!("{}: {e}", t.info.display()))
}

/// `YYYY-MM-DDThh:mm:ss` en UTC (algoritmo days-from-civil de Howard Hinnant).
// shortcut: la especificación pide hora local; UTC evita una dependencia de zona horaria.
pub(super) fn utc(secs: u64) -> String {
    let (days, rem) = ((secs / 86_400) as i64, secs % 86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}", rem / 3_600, rem % 3_600 / 60, rem % 60)
}

/// Codificación de URI para `Path=`: todo byte fuera de `[A-Za-z0-9-_.~/]` va como `%XX`.
pub(super) fn encode(path: &Path) -> String {
    path.as_os_str()
        .as_bytes()
        .iter()
        .map(|&b| if b.is_ascii_alphanumeric() || b"-_.~/".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}
