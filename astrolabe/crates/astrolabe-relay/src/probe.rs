use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeSignal {
    Unchanged,
    Appended { from: u64, to: u64 },
    Resync { size: u64 },
}

/// Race-free JSONL transcript probe modeled after Claude Desktop's `openCliTail`:
/// refuses symlinks and keeps `Resync` sticky over `Appended` when truncated/compacted.
#[derive(Debug)]
pub struct JsonlProbe {
    path: PathBuf,
    last_size: Option<u64>,
    pending: ProbeSignal,
}

impl JsonlProbe {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            last_size: None,
            pending: ProbeSignal::Unchanged,
        }
    }

    pub fn probe(&mut self) -> std::io::Result<ProbeSignal> {
        let meta = fs::symlink_metadata(&self.path)?;
        if meta.file_type().is_symlink() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "refusing symlinked transcript file",
            ));
        }
        let size = meta.len();
        let signal = match self.last_size {
            None => ProbeSignal::Resync { size },
            Some(prev) if size == prev => ProbeSignal::Unchanged,
            Some(prev) if size > prev => ProbeSignal::Appended { from: prev, to: size },
            Some(_) => ProbeSignal::Resync { size },
        };
        self.last_size = Some(size);
        self.merge_pending(signal);
        Ok(signal)
    }

    fn merge_pending(&mut self, next: ProbeSignal) {
        match (self.pending, next) {
            (ProbeSignal::Resync { .. }, ProbeSignal::Appended { to, .. }) => {
                self.pending = ProbeSignal::Resync { size: to };
            }
            (_, ProbeSignal::Unchanged) => {}
            (_, other) => self.pending = other,
        }
    }

    pub fn take_pending(&mut self) -> ProbeSignal {
        let out = self.pending;
        self.pending = ProbeSignal::Unchanged;
        out
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::os::unix::fs::symlink;

    #[test]
    fn distinguishes_appended_from_sticky_resync_and_refuses_symlinks() {
        let dir = std::env::temp_dir().join(format!("astrolabe-probe-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("session.jsonl");
        fs::write(&file, "{\"type\":\"header\"}\n").unwrap();

        let mut p = JsonlProbe::new(file.clone());
        assert!(matches!(p.probe().unwrap(), ProbeSignal::Resync { .. }));
        assert!(matches!(p.take_pending(), ProbeSignal::Resync { .. }));

        let mut f = fs::OpenOptions::new().append(true).open(&file).unwrap();
        writeln!(f, "{{\"type\":\"msg\"}}").unwrap();
        assert!(matches!(p.probe().unwrap(), ProbeSignal::Appended { .. }));

        // Truncation forces Resync, and a subsequent append keeps Resync sticky.
        fs::write(&file, "{}\n").unwrap();
        assert!(matches!(p.probe().unwrap(), ProbeSignal::Resync { size: 3 }));
        let mut f = fs::OpenOptions::new().append(true).open(&file).unwrap();
        writeln!(f, "{{\"a\":1}}").unwrap();
        let _ = p.probe().unwrap();
        assert!(matches!(p.take_pending(), ProbeSignal::Resync { .. }));

        let link = dir.join("link.jsonl");
        symlink(&file, &link).unwrap();
        let mut lp = JsonlProbe::new(link);
        assert_eq!(lp.probe().unwrap_err().kind(), std::io::ErrorKind::PermissionDenied);

        let _ = fs::remove_dir_all(&dir);
    }
}
