//! Local file system side of the dual-pane browser.

use gio::prelude::*;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use crate::models::FileItem;

fn mode_string(mode: u32, is_dir: bool) -> String {
    let mut s = String::with_capacity(10);
    s.push(if is_dir { 'd' } else { '-' });
    for shift in [6, 3, 0] {
        let bits = (mode >> shift) & 0o7;
        s.push(if bits & 4 != 0 { 'r' } else { '-' });
        s.push(if bits & 2 != 0 { 'w' } else { '-' });
        s.push(if bits & 1 != 0 { 'x' } else { '-' });
    }
    s
}

pub fn list_dir(dir: &str) -> Result<Vec<FileItem>, String> {
    let rd = std::fs::read_dir(dir).map_err(|e| format!("Klasör okunamadı ({}): {}", dir, e))?;
    let mut items = Vec::new();
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let path = entry.path();
        // Follow symlinks so linked folders open like folders.
        let meta = match std::fs::metadata(&path).or_else(|_| entry.metadata()) {
            Ok(m) => m,
            Err(_) => continue,
        };
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        items.push(FileItem {
            name,
            is_dir: meta.is_dir(),
            size: if meta.is_dir() { 0 } else { meta.len() },
            modified_time: modified,
            permissions: mode_string(meta.permissions().mode(), meta.is_dir()),
            path: path.to_string_lossy().to_string(),
        });
    }
    Ok(items)
}

pub fn create_dir(parent: &str, name: &str) -> Result<(), String> {
    if name.contains('/') {
        return Err("Klasör adı '/' içeremez.".into());
    }
    std::fs::create_dir(Path::new(parent).join(name)).map_err(|e| format!("Klasör oluşturulamadı: {}", e))
}

pub fn rename(old: &str, new_name: &str) -> Result<PathBuf, String> {
    if new_name.contains('/') {
        return Err("Ad '/' içeremez.".into());
    }
    let old = Path::new(old);
    let target = old.with_file_name(new_name);
    if target.exists() {
        return Err(format!("'{}' zaten var.", new_name));
    }
    std::fs::rename(old, &target).map_err(|e| format!("Yeniden adlandırılamadı: {}", e))?;
    Ok(target)
}

/// Moves to the desktop's trash (reversible) instead of deleting.
pub fn trash(path: &str) -> Result<(), String> {
    gio::File::for_path(path)
        .trash(gio::Cancellable::NONE)
        .map_err(|e| format!("Çöp kutusuna taşınamadı: {}", e))
}

/// Files below `root` (recursively) with their size, plus the folders to create,
/// both relative to `root`'s parent. Symlinked folders are not followed.
pub fn walk(root: &Path) -> (Vec<PathBuf>, Vec<(PathBuf, u64)>) {
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        dirs.push(d.clone());
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        let mut entries: Vec<_> = rd.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                stack.push(e.path());
            } else if ft.is_file() {
                let size = e.metadata().map(|m| m.len()).unwrap_or(0);
                files.push((e.path(), size));
            }
        }
    }
    (dirs, files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_string_matches_ls() {
        assert_eq!(mode_string(0o755, true), "drwxr-xr-x");
        assert_eq!(mode_string(0o640, false), "-rw-r-----");
    }

    #[test]
    fn walk_lists_nested_files() {
        let base = std::env::temp_dir().join(format!("shift-walk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("a/b")).unwrap();
        std::fs::write(base.join("a/one.txt"), b"12345").unwrap();
        std::fs::write(base.join("a/b/two.txt"), b"1").unwrap();
        let (dirs, files) = walk(&base.join("a"));
        assert_eq!(dirs.len(), 2);
        assert_eq!(files.iter().map(|f| f.1).sum::<u64>(), 6);
        let _ = std::fs::remove_dir_all(&base);
    }
}
