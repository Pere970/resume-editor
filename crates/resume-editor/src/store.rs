//! File-system storage: one folder per resume.
//!
//! ```text
//! <data>/resumes/<id>/resume.json
//! <data>/resumes/<id>/photo.<ext>
//! ```

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use resume_core::{Photo, Resume};
use serde::Serialize;

const RESUME_FILE: &str = "resume.json";
const PHOTO_EXTENSIONS: &[&str] = &["jpg", "png", "webp", "gif"];
pub const MAX_PHOTO_BYTES: usize = 8 * 1024 * 1024;

/// Why a conditional save did not happen.
#[derive(Debug)]
pub enum SaveError {
    /// The stored resume changed since the caller's copy; holds the current one.
    Conflict(Box<Resume>),
    Other(anyhow::Error),
}

#[derive(Debug, Clone)]
pub struct Store {
    root: PathBuf,
}

#[derive(Debug, Serialize)]
pub struct Summary {
    pub id: String,
    pub name: String,
    pub full_name: String,
    pub job_title: String,
    pub template: String,
    pub updated_at: String,
    pub has_photo: bool,
}

impl Store {
    pub fn open(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        fs::create_dir_all(root.join("resumes"))
            .with_context(|| format!("creating data directory {}", root.display()))?;
        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn dir(&self, id: &str) -> Result<PathBuf> {
        if !is_valid_id(id) {
            bail!("invalid resume id");
        }
        Ok(self.root.join("resumes").join(id))
    }

    pub fn list(&self) -> Result<Vec<Summary>> {
        let mut out = Vec::new();
        for entry in fs::read_dir(self.root.join("resumes"))? {
            let entry = entry?;
            let id = entry.file_name().to_string_lossy().to_string();
            if !is_valid_id(&id) || !entry.path().join(RESUME_FILE).exists() {
                continue;
            }
            match self.get(&id) {
                Ok(r) => out.push(Summary {
                    full_name: r.full_name(),
                    job_title: r.personal.job_title.clone(),
                    has_photo: r.personal.photo.is_some(),
                    id: r.id,
                    name: r.name,
                    template: r.template,
                    updated_at: r.updated_at,
                }),
                Err(err) => tracing::warn!("skipping unreadable resume {id}: {err:#}"),
            }
        }
        out.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        Ok(out)
    }

    pub fn exists(&self, id: &str) -> bool {
        self.dir(id).map(|d| d.join(RESUME_FILE).exists()).unwrap_or(false)
    }

    pub fn get(&self, id: &str) -> Result<Resume> {
        let path = self.dir(id)?.join(RESUME_FILE);
        let text = fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
        let mut resume: Resume =
            serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
        resume.id = id.to_string();
        resume.normalize();
        Ok(resume)
    }

    /// Create a new resume from `resume`, assigning a fresh id.
    pub fn create(&self, mut resume: Resume) -> Result<Resume> {
        resume.id = uuid::Uuid::new_v4().to_string();
        resume.personal.photo = None;
        fs::create_dir_all(self.dir(&resume.id)?)?;
        self.save(resume)
    }

    /// The `updated_at` of a stored resume, without parsing the whole file.
    pub fn version(&self, id: &str) -> Result<String> {
        Ok(self.get(id)?.updated_at)
    }

    /// Save only if the stored copy is still at `base` (its `updated_at`).
    /// `None` saves unconditionally.
    pub fn save_if(&self, resume: Resume, base: Option<&str>) -> Result<Resume, SaveError> {
        if let Some(base) = base {
            let current = self.get(&resume.id).map_err(SaveError::Other)?;
            if current.updated_at != base {
                return Err(SaveError::Conflict(Box::new(current)));
            }
        }
        self.save(resume).map_err(SaveError::Other)
    }

    /// Persist `resume`, keeping the stored photo reference authoritative.
    pub fn save(&self, mut resume: Resume) -> Result<Resume> {
        let dir = self.dir(&resume.id)?;
        if !dir.exists() {
            bail!("resume {} does not exist", resume.id);
        }
        resume.normalize();
        resume.personal.photo = self.photo_file(&resume.id)?;
        resume.updated_at = self.next_timestamp(&resume.id)?;
        let json = serde_json::to_vec_pretty(&resume)?;
        write_atomic(&dir.join(RESUME_FILE), &json)?;
        Ok(resume)
    }

    /// A millisecond timestamp strictly newer than the stored one, so every
    /// save yields a distinct version even when two land in the same instant.
    fn next_timestamp(&self, id: &str) -> Result<String> {
        let mut now = chrono::Utc::now();
        let path = self.dir(id)?.join(RESUME_FILE);
        if let Ok(text) = fs::read_to_string(&path) {
            #[derive(serde::Deserialize)]
            struct Stamp {
                #[serde(default)]
                updated_at: String,
            }
            if let Ok(stamp) = serde_json::from_str::<Stamp>(&text) {
                if let Ok(prev) = chrono::DateTime::parse_from_rfc3339(&stamp.updated_at) {
                    let prev = prev.with_timezone(&chrono::Utc);
                    if now <= prev {
                        now = prev + chrono::Duration::milliseconds(1);
                    }
                }
            }
        }
        Ok(now.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
    }

    pub fn delete(&self, id: &str) -> Result<()> {
        let dir = self.dir(id)?;
        if dir.exists() {
            fs::remove_dir_all(dir)?;
        }
        Ok(())
    }

    pub fn duplicate(&self, id: &str) -> Result<Resume> {
        let mut copy = self.get(id)?;
        copy.name = format!("{} (copy)", copy.name);
        let photo = self.photo(id)?;
        let created = self.create(copy)?;
        if let Some(photo) = photo {
            self.set_photo(&created.id, &photo.bytes)?;
            return self.get(&created.id);
        }
        Ok(created)
    }

    fn photo_file(&self, id: &str) -> Result<Option<String>> {
        let dir = self.dir(id)?;
        Ok(PHOTO_EXTENSIONS
            .iter()
            .map(|ext| format!("photo.{ext}"))
            .find(|name| dir.join(name).exists()))
    }

    pub fn photo(&self, id: &str) -> Result<Option<Photo>> {
        let Some(name) = self.photo_file(id)? else { return Ok(None) };
        let bytes = fs::read(self.dir(id)?.join(&name))?;
        Ok(Some(Photo::from_file_name(&name, bytes)))
    }

    /// Store a photo; the format is sniffed from its content.
    pub fn set_photo(&self, id: &str, bytes: &[u8]) -> Result<Resume> {
        if bytes.len() > MAX_PHOTO_BYTES {
            bail!("photo is larger than {} MB", MAX_PHOTO_BYTES / 1024 / 1024);
        }
        let Some(ext) = sniff_image(bytes) else {
            bail!("unsupported image format (use JPEG, PNG, WebP or GIF)");
        };
        let resume = self.get(id)?;
        self.remove_photo_files(id)?;
        write_atomic(&self.dir(id)?.join(format!("photo.{ext}")), bytes)?;
        self.save(resume)
    }

    pub fn remove_photo(&self, id: &str) -> Result<Resume> {
        let resume = self.get(id)?;
        self.remove_photo_files(id)?;
        self.save(resume)
    }

    fn remove_photo_files(&self, id: &str) -> Result<()> {
        let dir = self.dir(id)?;
        for ext in PHOTO_EXTENSIONS {
            let path = dir.join(format!("photo.{ext}"));
            if path.exists() {
                fs::remove_file(path)?;
            }
        }
        Ok(())
    }
}

pub fn is_valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

pub fn sniff_image(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0xFF, 0xD8, 0xFF, ..] => Some("jpg"),
        [0x89, b'P', b'N', b'G', ..] => Some("png"),
        [b'G', b'I', b'F', b'8', ..] => Some("gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("webp"),
        _ => None,
    }
}

fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    let tmp = path.with_extension("tmp");
    {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(data)?;
        file.sync_all()?;
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store() -> Store {
        let dir = std::env::temp_dir().join(format!("resume-store-{}", uuid::Uuid::new_v4()));
        Store::open(dir).unwrap()
    }

    #[test]
    fn create_get_list_delete() {
        let store = temp_store();
        let mut r = Resume::default();
        r.personal.first_name = "Ada".into();
        let created = store.create(r).unwrap();
        assert_eq!(store.get(&created.id).unwrap().personal.first_name, "Ada");
        assert_eq!(store.list().unwrap().len(), 1);
        let copy = store.duplicate(&created.id).unwrap();
        assert_ne!(copy.id, created.id);
        store.delete(&created.id).unwrap();
        assert_eq!(store.list().unwrap().len(), 1);
        fs::remove_dir_all(store.root()).unwrap();
    }

    #[test]
    fn conditional_save_detects_conflicts() {
        let store = temp_store();
        let created = store.create(Resume::default()).unwrap();
        let base = created.updated_at.clone();

        // Someone else saves first (e.g. the MCP server).
        let mut other = created.clone();
        other.name = "Changed elsewhere".into();
        let saved = store.save(other).unwrap();
        assert_ne!(saved.updated_at, base, "every save gets a new version");

        // The editor's save based on the old version is rejected.
        let mut mine = created;
        mine.name = "Mine".into();
        match store.save_if(mine.clone(), Some(&base)) {
            Err(SaveError::Conflict(current)) => assert_eq!(current.name, "Changed elsewhere"),
            other => panic!("expected conflict, got {other:?}"),
        }
        assert!(store.save_if(mine, Some(&saved.updated_at)).is_ok());
        fs::remove_dir_all(store.root()).unwrap();
    }

    #[test]
    fn rejects_path_traversal() {
        let store = temp_store();
        assert!(store.get("../etc").is_err());
        assert!(!is_valid_id("a/b"));
        fs::remove_dir_all(store.root()).unwrap();
    }

    #[test]
    fn photo_roundtrip() {
        let store = temp_store();
        let r = store.create(Resume::default()).unwrap();
        assert!(store.set_photo(&r.id, b"not an image").is_err());
        let png = [0x89, b'P', b'N', b'G', 0, 0];
        let saved = store.set_photo(&r.id, &png).unwrap();
        assert_eq!(saved.personal.photo.as_deref(), Some("photo.png"));
        let saved = store.remove_photo(&r.id).unwrap();
        assert_eq!(saved.personal.photo, None);
        fs::remove_dir_all(store.root()).unwrap();
    }
}
