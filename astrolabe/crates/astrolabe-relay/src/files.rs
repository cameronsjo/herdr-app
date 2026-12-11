use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileError {
    OutsideAllowedRoots(String),
    SymlinkDenied(String),
    InstructionWriteRequiresConfirm(String),
    StaleCas { expected: String, actual: String },
    NotFound(String),
    Io(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileSnapshot {
    pub path: String,
    pub content: String,
    pub sha256: String,
    pub is_instruction_file: bool,
}

/// FIPS 180-4 SHA-256 hex digest using the workspace `sha2` crate (zero full-buffer copy).
pub fn sha256_hex(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let digest = Sha256::digest(data);
    let mut out = String::with_capacity(64);
    for &b in &digest {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

/// Returns true if `path` is an agent instruction file requiring explicit write confirmation.
pub fn is_instruction_file(path: &Path) -> bool {
    if let Some(name) = path.file_name().and_then(|n| n.to_str())
        && matches!(name, "AGENTS.md" | "CLAUDE.md" | "GEMINI.md")
    {
        return true;
    }
    for comp in path.components() {
        if let Component::Normal(seg) = comp
            && matches!(seg.to_str(), Some(".pi" | ".claude"))
        {
            return true;
        }
    }
    false
}

/// Ancestor-canonicalized containment check refusing symlink targets and escapes outside `allowed_roots`.
pub fn resolve_within_roots(target: &Path, allowed_roots: &[PathBuf]) -> Result<PathBuf, FileError> {
    if allowed_roots.is_empty() {
        return Err(FileError::OutsideAllowedRoots(
            "no allowed roots configured".into(),
        ));
    }

    let abs = if target.is_absolute() {
        target.to_path_buf()
    } else {
        return Err(FileError::OutsideAllowedRoots(format!(
            "path must be absolute: {}",
            target.display()
        )));
    };

    // Refuse if the final path itself is a symlink (checked via symlink_metadata).
    if let Ok(meta) = fs::symlink_metadata(&abs)
        && meta.file_type().is_symlink()
    {
        return Err(FileError::SymlinkDenied(abs.display().to_string()));
    }

    // Canonicalize the parent directory so symlinks in ancestors cannot escape allowed roots.
    let parent = abs
        .parent()
        .ok_or_else(|| FileError::OutsideAllowedRoots(abs.display().to_string()))?;
    let file_name = abs
        .file_name()
        .ok_or_else(|| FileError::OutsideAllowedRoots(abs.display().to_string()))?;
    let canon_parent = fs::canonicalize(parent)
        .map_err(|e| FileError::NotFound(format!("{}: {e}", parent.display())))?;
    let resolved = canon_parent.join(file_name);

    // Double-check resolved final target is not a symlink either.
    if let Ok(meta) = fs::symlink_metadata(&resolved)
        && meta.file_type().is_symlink()
    {
        return Err(FileError::SymlinkDenied(resolved.display().to_string()));
    }

    for root in allowed_roots {
        if let Ok(canon_root) = fs::canonicalize(root)
            && resolved.starts_with(&canon_root)
        {
            return Ok(resolved);
        }
    }

    Err(FileError::OutsideAllowedRoots(resolved.display().to_string()))
}

fn open_nofollow_read(path: &Path) -> Result<File, FileError> {
    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .map_err(|e| match e.raw_os_error() {
            Some(code) if code == libc::ELOOP => FileError::SymlinkDenied(path.display().to_string()),
            Some(code) if code == libc::ENOENT => FileError::NotFound(path.display().to_string()),
            _ => FileError::Io(e.to_string()),
        })
}

/// Read a file within `allowed_roots` using `O_NOFOLLOW` and return its content + SHA-256 ETag.
pub fn read_file_checked(path: &Path, allowed_roots: &[PathBuf]) -> Result<FileSnapshot, FileError> {
    let resolved = resolve_within_roots(path, allowed_roots)?;
    let mut file = open_nofollow_read(&resolved)?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)
        .map_err(|e| FileError::Io(e.to_string()))?;
    let sha256 = sha256_hex(&bytes);
    let content = String::from_utf8(bytes)
        .map_err(|e| FileError::Io(format!("non-UTF8 file: {e}")))?;
    Ok(FileSnapshot {
        path: resolved.display().to_string(),
        content,
        sha256,
        is_instruction_file: is_instruction_file(&resolved),
    })
}

/// Atomically write a file within `allowed_roots` with SHA-256 CAS and instruction-file write confirmation.
pub fn write_file_cas(
    path: &Path,
    new_content: &str,
    expected_sha256: Option<&str>,
    confirm_instruction_write: bool,
    allowed_roots: &[PathBuf],
) -> Result<FileSnapshot, FileError> {
    let resolved = resolve_within_roots(path, allowed_roots)?;
    let instruction = is_instruction_file(&resolved);
    if instruction && !confirm_instruction_write {
        return Err(FileError::InstructionWriteRequiresConfirm(
            resolved.display().to_string(),
        ));
    }

    // Verify CAS against current on-disk content (opened with O_NOFOLLOW).
    match open_nofollow_read(&resolved) {
        Ok(mut existing) => {
            let mut bytes = Vec::new();
            existing
                .read_to_end(&mut bytes)
                .map_err(|e| FileError::Io(e.to_string()))?;
            let actual = sha256_hex(&bytes);
            if let Some(expected) = expected_sha256
                && expected != actual
            {
                return Err(FileError::StaleCas {
                    expected: expected.to_string(),
                    actual,
                });
            }
        }
        Err(FileError::NotFound(_)) => {
            if let Some(expected) = expected_sha256
                && !expected.is_empty()
            {
                return Err(FileError::StaleCas {
                    expected: expected.to_string(),
                    actual: String::new(),
                });
            }
        }
        Err(e) => return Err(e),
    }

    let parent = resolved
        .parent()
        .ok_or_else(|| FileError::Io("missing parent dir".into()))?;
    let tmp = parent.join(format!(
        ".astrolabe-doc-{}.tmp",
        std::process::id()
    ));
    let mut f = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&tmp)
        .map_err(|e| FileError::Io(e.to_string()))?;
    f.write_all(new_content.as_bytes())
        .map_err(|e| FileError::Io(e.to_string()))?;
    f.sync_all().map_err(|e| FileError::Io(e.to_string()))?;
    fs::rename(&tmp, &resolved).map_err(|e| FileError::Io(e.to_string()))?;

    let sha256 = sha256_hex(new_content.as_bytes());
    Ok(FileSnapshot {
        path: resolved.display().to_string(),
        content: new_content.to_string(),
        sha256,
        is_instruction_file: instruction,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn round_trips_exact_bytes_and_rejects_stale_cas_symlink_and_unconfirmed_instruction_write() {
        let base = std::env::temp_dir().join(format!("astrolabe-files-{}", std::process::id()));
        let outside = std::env::temp_dir().join(format!("astrolabe-outside-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let _ = fs::remove_dir_all(&outside);
        fs::create_dir_all(&base).unwrap();
        fs::create_dir_all(&outside).unwrap();

        let roots = vec![base.clone()];
        let doc = base.join("note.md");
        let original = "# Title\n\n- item 1\n- `code` & _nuance_\n";
        fs::write(&doc, original).unwrap();

        let snap = read_file_checked(&doc, &roots).unwrap();
        assert_eq!(snap.content, original);
        assert!(!snap.is_instruction_file);

        // Stale CAS -> rejected
        let stale = write_file_cas(&doc, "new", Some("deadbeef"), false, &roots);
        assert!(matches!(stale, Err(FileError::StaleCas { .. })));

        // Matching CAS -> succeeds and preserves exact bytes
        let updated = format!("{original}Line 2\n");
        let snap2 = write_file_cas(&doc, &updated, Some(&snap.sha256), false, &roots).unwrap();
        assert_eq!(fs::read_to_string(&doc).unwrap(), updated);
        assert_eq!(snap2.sha256, sha256_hex(updated.as_bytes()));

        // Symlink pointing outside allowed roots -> rejected
        let secret = outside.join("secret.txt");
        fs::write(&secret, "top-secret").unwrap();
        let link = base.join("escape.md");
        symlink(&secret, &link).unwrap();
        let sym_res = read_file_checked(&link, &roots);
        assert!(matches!(sym_res, Err(FileError::SymlinkDenied(_))));

        // Instruction file write without confirmation -> rejected; with confirmation -> allowed
        let agents_md = base.join("AGENTS.md");
        fs::write(&agents_md, "# Rules\n").unwrap();
        let unconfirmed = write_file_cas(&agents_md, "# Updated\n", None, false, &roots);
        assert!(matches!(
            unconfirmed,
            Err(FileError::InstructionWriteRequiresConfirm(_))
        ));
        let confirmed = write_file_cas(&agents_md, "# Updated\n", None, true, &roots).unwrap();
        assert!(confirmed.is_instruction_file);
        assert_eq!(fs::read_to_string(&agents_md).unwrap(), "# Updated\n");

        let _ = fs::remove_dir_all(&base);
        let _ = fs::remove_dir_all(&outside);
    }
}
