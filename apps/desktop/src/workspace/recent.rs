use std::io;
use std::path::{Path, PathBuf};

const LIMIT: usize = 10;

#[derive(Clone)]
pub struct Recent {
    file: PathBuf,
}

impl Recent {
    pub fn new(file: PathBuf) -> Self {
        Self { file }
    }

    pub fn folders(&self) -> io::Result<Vec<PathBuf>> {
        let json = match std::fs::read(&self.file) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            json => json?,
        };
        let mut folders: Vec<PathBuf> = serde_json::from_slice(&json)?;
        folders.retain(|folder| folder.is_dir());
        Ok(folders)
    }

    pub fn push(&self, folder: &Path) -> io::Result<()> {
        // Read again first: every window adds to the same list.
        let mut folders = self.folders()?;
        folders.retain(|other| other != folder);
        folders.insert(0, folder.to_path_buf());
        folders.truncate(LIMIT);
        if let Some(parent) = self.file.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&self.file, serde_json::to_vec_pretty(&folders)?)
    }
}

pub fn name(folder: &Path) -> String {
    let name = folder.file_name().unwrap_or(folder.as_os_str());
    name.to_string_lossy().into_owned()
}

pub fn location(folder: &Path) -> String {
    let parent = folder.parent().unwrap_or(folder);
    let home = dirs::home_dir().and_then(|home| Some(parent.strip_prefix(home).ok()?.to_owned()));
    match home {
        Some(path) => Path::new("~").join(path).display().to_string(),
        None => parent.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_first() {
        let dir = tempfile::tempdir().unwrap();
        let recent = Recent::new(dir.path().join("my-ide").join("recent.json"));
        assert!(recent.folders().unwrap().is_empty());

        let folders: Vec<_> = (0..LIMIT + 2)
            .map(|i| dir.path().join(i.to_string()))
            .collect();
        for folder in &folders {
            std::fs::create_dir(folder).unwrap();
            recent.push(folder).unwrap();
        }
        recent.push(&folders[5]).unwrap();
        std::fs::remove_dir(&folders[4]).unwrap();

        let kept = recent.folders().unwrap();
        assert_eq!(kept.len(), LIMIT - 1);
        assert_eq!(kept[..2], [folders[5].clone(), folders[LIMIT + 1].clone()]);
    }

    #[test]
    fn damaged_list() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("recent.json");
        std::fs::write(&file, "[").unwrap();
        assert!(Recent::new(file).folders().is_err());
    }
}
