#![forbid(unsafe_code)]
//! SigmaOS kde-connect integration component.
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ComponentError {
    #[error("not found: {0}")]
    NotFound(String),
    #[error("invalid config: {0}")]
    InvalidConfig(String),
    #[error("already exists: {0}")]
    AlreadyExists(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum EntryState {
    Active,
    Inactive,
    Pending,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentEntry {
    pub id: String,
    pub name: String,
    pub state: EntryState,
    pub metadata: Vec<(String, String)>,
}

impl ComponentEntry {
    pub fn new(id: &str, name: &str) -> Result<Self, ComponentError> {
        if id.is_empty() {
            return Err(ComponentError::InvalidConfig("id cannot be empty".into()));
        }
        Ok(Self {
            id: id.into(),
            name: name.into(),
            state: EntryState::Pending,
            metadata: vec![],
        })
    }
    pub fn activate(&mut self) {
        self.state = EntryState::Active;
    }
    pub fn deactivate(&mut self) {
        self.state = EntryState::Inactive;
    }
    pub fn add_meta(&mut self, k: &str, v: &str) {
        self.metadata.push((k.into(), v.into()));
    }
}

pub struct ComponentManager {
    entries: Vec<ComponentEntry>,
}
impl ComponentManager {
    pub fn new() -> Self {
        Self { entries: vec![] }
    }
    pub fn add(&mut self, e: ComponentEntry) -> Result<(), ComponentError> {
        if self.entries.iter().any(|x| x.id == e.id) {
            return Err(ComponentError::AlreadyExists(e.id));
        }
        self.entries.push(e);
        Ok(())
    }
    pub fn get(&self, id: &str) -> Result<&ComponentEntry, ComponentError> {
        self.entries
            .iter()
            .find(|e| e.id == id)
            .ok_or_else(|| ComponentError::NotFound(id.into()))
    }
    pub fn active_entries(&self) -> Vec<&ComponentEntry> {
        self.entries
            .iter()
            .filter(|e| e.state == EntryState::Active)
            .collect()
    }
    pub fn count(&self) -> usize {
        self.entries.len()
    }
}
impl Default for ComponentManager {
    fn default() -> Self {
        Self::new()
    }
}

// ---------- kde connect integration probe ----------

use std::path::PathBuf;

/// Candidate binaries that provide the wrapped application/tool.
pub const PROBE_BINARIES: &[&str] = &["kdeconnect-cli"];

/// pkg-config modules to probe (GUI frameworks/libs).
pub const PROBE_PKGCONFIG: &[&str] = &[];

/// .desktop file stems to look for under XDG data dirs.
pub const PROBE_DESKTOP: &[&str] = &["kdeconnect"];

fn which(prog: &str) -> Option<PathBuf> {
    std::env::var_os("PATH")
        .and_then(|paths| {
            std::env::split_paths(&paths)
                .map(|d| d.join(prog))
                .find(|p| p.is_file())
        })
        .or_else(|| {
            ["/usr/bin", "/usr/local/bin", "/bin", "/snap/bin"]
                .iter()
                .map(|d| PathBuf::from(d).join(prog))
                .find(|p| p.is_file())
        })
}

/// First probe binary found on the system.
pub fn detected_binary() -> Option<(&'static str, PathBuf)> {
    PROBE_BINARIES
        .iter()
        .find_map(|b| which(b).map(|p| (*b, p)))
}

/// Whether any pkg-config module resolves.
pub fn detected_pkgconfig() -> Vec<&'static str> {
    PROBE_PKGCONFIG
        .iter()
        .filter(|m| {
            std::process::Command::new("pkg-config")
                .args(["--exists", m])
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        })
        .copied()
        .collect()
}

/// .desktop files matching probe stems.
pub fn detected_desktop() -> Vec<PathBuf> {
    let mut roots = vec![
        PathBuf::from("/usr/share/applications"),
        PathBuf::from("/usr/local/share/applications"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        roots.push(PathBuf::from(home).join(".local/share/applications"));
    }
    let mut out = Vec::new();
    for root in roots {
        let Ok(rd) = std::fs::read_dir(&root) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            let stem = p
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            if PROBE_DESKTOP
                .iter()
                .any(|d| stem == *d || stem.starts_with(&format!("{d}-")))
            {
                out.push(p);
            }
        }
    }
    out
}

/// Run `<bin> --version` with a hard timeout; return first line.
pub fn detect_version() -> Option<String> {
    let (_, path) = detected_binary()?;
    let out = std::process::Command::new("timeout")
        .args(["2", path.to_str()?, "--version"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines()
        .next()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
}

/// Human-readable integration status.
pub fn status_report() -> String {
    let bin = detected_binary().map(|(n, _)| n.to_string());
    let pkgs = detected_pkgconfig();
    let desks = detected_desktop();
    let mut parts = Vec::new();
    parts.push(match &bin {
        Some(b) => format!("binary: {b}"),
        None => "binary: not found".to_string(),
    });
    if !pkgs.is_empty() {
        parts.push(format!("pkg-config: {}", pkgs.join(", ")));
    }
    if !desks.is_empty() {
        parts.push(format!("desktop entries: {}", desks.len()));
    }
    if let Some(v) = detect_version() {
        parts.push(format!("version: {v}"));
    }
    parts.join(" | ")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_add_and_get_entry_aaa() {
        // Arrange
        let mut mgr = ComponentManager::new();
        let e = ComponentEntry::new("entry-1", "Test Entry").unwrap();
        // Act
        mgr.add(e).unwrap();
        // Assert
        assert_eq!(mgr.get("entry-1").unwrap().name, "Test Entry");
    }
    #[test]
    fn test_activate_entry_aaa() {
        // Arrange
        let mut mgr = ComponentManager::new();
        let mut e = ComponentEntry::new("entry-2", "Active Entry").unwrap();
        e.activate();
        mgr.add(e).unwrap();
        // Act
        let active = mgr.active_entries();
        // Assert
        assert_eq!(active.len(), 1);
    }
    #[test]
    fn test_duplicate_entry_aaa() {
        // Arrange
        let mut mgr = ComponentManager::new();
        mgr.add(ComponentEntry::new("dup", "First").unwrap())
            .unwrap();
        // Act
        let result = mgr.add(ComponentEntry::new("dup", "Second").unwrap());
        // Assert
        assert!(matches!(result, Err(ComponentError::AlreadyExists(_))));
    }
    #[test]
    fn test_not_found_aaa() {
        // Arrange
        let mgr = ComponentManager::new();
        // Act
        let result = mgr.get("nonexistent");
        // Assert
        assert!(matches!(result, Err(ComponentError::NotFound(_))));
    }

    #[test]
    fn test_deactivate_entry_aaa() {
        // Arrange
        let mut mgr = ComponentManager::new();
        let mut e = ComponentEntry::new("entry-3", "Deactivated").unwrap();
        e.activate();
        e.deactivate();
        mgr.add(e).unwrap();
        // Act / Assert
        assert!(mgr.active_entries().is_empty());
    }

    #[test]
    fn test_add_meta_aaa() {
        // Arrange
        let mut e = ComponentEntry::new("entry-4", "Meta Entry").unwrap();
        // Act
        e.add_meta("key", "value");
        // Assert
        assert_eq!(e.metadata.len(), 1);
        assert_eq!(e.metadata[0], ("key".to_string(), "value".to_string()));
    }

    #[test]
    fn test_count_entries_aaa() {
        // Arrange
        let mut mgr = ComponentManager::new();
        mgr.add(ComponentEntry::new("a", "A").unwrap()).unwrap();
        mgr.add(ComponentEntry::new("b", "B").unwrap()).unwrap();
        // Act / Assert
        assert_eq!(mgr.count(), 2);
    }

    #[test]
    fn test_entry_state_values_aaa() {
        // Arrange / Assert
        assert_eq!(EntryState::Active, EntryState::Active);
        assert_eq!(EntryState::Inactive, EntryState::Inactive);
        assert_eq!(EntryState::Pending, EntryState::Pending);
    }

    #[test]
    fn test_new_entry_default_state_aaa() {
        // Arrange / Act
        let e = ComponentEntry::new("entry-5", "New").unwrap();
        // Assert
        assert_eq!(e.state, EntryState::Pending);
    }
}
