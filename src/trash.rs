//! Papelera freedesktop: `files/<nombre>` más `info/<nombre>.trashinfo` con la ruta original.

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

/// Mueve `path` a la papelera `trash_dir`. Un symlink se mueve como symlink.
pub fn trash(path: &Path, trash_dir: &Path) -> Result<Trashed, String> {
    let err = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    let (files, info) = (trash_dir.join("files"), trash_dir.join("info"));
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
pub fn untrash(t: &Trashed) -> std::io::Result<()> {
    fs::rename(&t.file, &t.original)?;
    fs::remove_file(&t.info)
}

/// `YYYY-MM-DDThh:mm:ss` en UTC (algoritmo days-from-civil de Howard Hinnant).
// shortcut: la especificación pide hora local; UTC evita una dependencia de zona horaria.
fn utc(secs: u64) -> String {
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
fn encode(path: &Path) -> String {
    path.as_os_str()
        .as_bytes()
        .iter()
        .map(|&b| if b.is_ascii_alphanumeric() || b"-_.~/".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn utc_formats_deletion_date() {
        assert_eq!(utc(0), "1970-01-01T00:00:00");
        assert_eq!(utc(1_700_000_000), "2023-11-14T22:13:20");
        assert_eq!(utc(951_782_400), "2000-02-29T00:00:00");
    }

    #[test]
    fn encode_percent_escapes_but_keeps_slashes() {
        assert_eq!(encode(Path::new("/home/u/my skill/ñ.md")), "/home/u/my%20skill/%C3%B1.md");
    }

    #[test]
    fn trash_moves_and_writes_trashinfo() {
        let t = tempfile::tempdir().unwrap();
        let src = t.path().join("agents/reviewer.md");
        fs::create_dir_all(src.parent().unwrap()).unwrap();
        fs::write(&src, "x").unwrap();
        let bin = t.path().join("Trash");
        let r = trash(&src, &bin).unwrap();
        assert!(!src.exists());
        assert_eq!(r.file, bin.join("files/reviewer.md"));
        assert_eq!(fs::read_to_string(&r.file).unwrap(), "x");
        let info = fs::read_to_string(bin.join("info/reviewer.md.trashinfo")).unwrap();
        let lines: Vec<&str> = info.lines().collect();
        assert_eq!(lines[0], "[Trash Info]");
        assert_eq!(lines[1], format!("Path={}", encode(&src)));
        let date = lines[2].strip_prefix("DeletionDate=").unwrap();
        assert_eq!((date.len(), &date[10..11]), (19, "T"));
    }

    #[test]
    fn repeated_names_get_a_numeric_suffix() {
        let t = tempfile::tempdir().unwrap();
        let bin = t.path().join("Trash");
        for dir in ["a", "b", "c"] {
            let src = t.path().join(dir).join("reviewer.md");
            fs::create_dir_all(src.parent().unwrap()).unwrap();
            fs::write(&src, dir).unwrap();
            trash(&src, &bin).unwrap();
        }
        assert_eq!(fs::read_to_string(bin.join("files/reviewer.md.2")).unwrap(), "b");
        assert_eq!(fs::read_to_string(bin.join("files/reviewer.md.3")).unwrap(), "c");
        assert!(bin.join("info/reviewer.md.3.trashinfo").is_file());
    }

    #[test]
    fn symlinks_are_trashed_as_links_and_untrash_restores() {
        let t = tempfile::tempdir().unwrap();
        let target = t.path().join("real");
        fs::create_dir_all(&target).unwrap();
        let link = t.path().join("skills/x");
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink("../real", &link).unwrap();
        let r = trash(&link, &t.path().join("Trash")).unwrap();
        assert!(target.is_dir(), "el destino no se toca");
        assert_eq!(fs::read_link(&r.file).unwrap(), Path::new("../real"));
        untrash(&r).unwrap();
        assert_eq!(fs::read_link(&link).unwrap(), Path::new("../real"));
        assert!(!r.info.exists());
    }
}
