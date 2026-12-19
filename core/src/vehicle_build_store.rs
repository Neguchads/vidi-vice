// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

//! Persistent wrapper around the bounded vehicle-build data model.

use crate::vehicle_builds::{Error, VehicleBuild, VehicleBuildLibrary};
use std::sync::Mutex;

static LIBRARY: Mutex<VehicleBuildLibrary> = Mutex::new(VehicleBuildLibrary {
    capacity: crate::vehicle_builds::INITIAL_CAPACITY,
    builds: Vec::new(),
});

pub fn snapshot() -> VehicleBuildLibrary {
    LIBRARY.lock().unwrap_or_else(|p| p.into_inner()).clone()
}

pub fn load() -> Result<(), String> {
    let Some(path) = crate::log::beside("vehicle_builds.txt") else {
        return Err("vehicle build path unavailable".into());
    };
    let candidate = match std::fs::metadata(&path) {
        Ok(meta) if meta.len() > crate::vehicle_builds::MAX_FILE_BYTES as u64 => {
            return Err("vehicle builds file exceeds size limit".into());
        }
        Ok(_) => {
            use std::io::Read;
            let mut bytes = Vec::new();
            std::fs::File::open(&path)
                .and_then(|file| {
                    file.take((crate::vehicle_builds::MAX_FILE_BYTES + 1) as u64)
                        .read_to_end(&mut bytes)
                })
                .map_err(|e| format!("read failed: {e}"))?;
            if bytes.len() > crate::vehicle_builds::MAX_FILE_BYTES {
                return Err("vehicle builds file exceeds size limit".into());
            }
            VehicleBuildLibrary::parse(
                &String::from_utf8(bytes).map_err(|e| format!("file is not UTF-8: {e}"))?,
            )
            .map_err(|e| format!("invalid vehicle builds file: {e:?}"))?
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            VehicleBuildLibrary::default()
        }
        Err(error) => return Err(format!("metadata failed: {error}")),
    };
    *LIBRARY.lock().unwrap_or_else(|p| p.into_inner()) = candidate;
    Ok(())
}

pub fn save(build: VehicleBuild) -> Result<usize, String> {
    mutate(|library| library.save(build))
}

pub fn replace(index: usize, build: VehicleBuild) -> Result<(), String> {
    mutate(|library| library.replace(index, build))
}

pub fn rename(index: usize, name: &str) -> Result<(), String> {
    let name = name.to_string();
    mutate(|library| library.rename(index, &name))
}

pub fn delete(index: usize) -> Result<(), String> {
    mutate(|library| library.delete(index).map(|_| ()))
}

pub fn expand() -> Result<usize, String> {
    mutate(VehicleBuildLibrary::expand)
}

fn mutate<T>(
    operation: impl FnOnce(&mut VehicleBuildLibrary) -> Result<T, Error>,
) -> Result<T, String> {
    let mut current = LIBRARY.lock().unwrap_or_else(|p| p.into_inner());
    let mut candidate = current.clone();
    let value = operation(&mut candidate).map_err(|error| format!("{error:?}"))?;
    persist(&candidate)?;
    *current = candidate;
    Ok(value)
}

fn persist(library: &VehicleBuildLibrary) -> Result<(), String> {
    let text = library.serialize().map_err(|error| format!("{error:?}"))?;
    let Some(path) = crate::log::beside("vehicle_builds.txt") else {
        return Err("vehicle build path unavailable".into());
    };
    atomic_write(&path, &text)
}

fn atomic_write(path: &std::path::Path, text: &str) -> Result<(), String> {
    use std::io::Write;
    let mut temp = path.to_path_buf();
    temp.set_extension("txt.tmp");
    let write_result = (|| {
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(&temp)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        Ok::<_, std::io::Error>(())
    })();
    if let Err(error) = write_result {
        let _ = std::fs::remove_file(&temp);
        return Err(format!("temporary write failed: {error}"));
    }
    let source: Vec<u16> = temp.as_os_str().encode_wide().chain(Some(0)).collect();
    let destination: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let replaced = unsafe {
        windows_sys::Win32::Storage::FileSystem::MoveFileExW(
            source.as_ptr(),
            destination.as_ptr(),
            windows_sys::Win32::Storage::FileSystem::MOVEFILE_REPLACE_EXISTING
                | windows_sys::Win32::Storage::FileSystem::MOVEFILE_WRITE_THROUGH,
        )
    };
    if replaced == 0 {
        let error = std::io::Error::last_os_error();
        let _ = std::fs::remove_file(&temp);
        return Err(format!("atomic replace failed: {error}"));
    }
    Ok(())
}

use std::os::windows::ffi::OsStrExt;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_write_replaces_existing_file_and_leaves_readable_data() {
        let path = std::env::temp_dir().join(format!(
            "vidi-vehicle-build-store-{}-{}.txt",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::write(&path, "old").unwrap();
        atomic_write(&path, "new complete data\n").unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "new complete data\n"
        );
        let mut temp = path.clone();
        temp.set_extension("txt.tmp");
        assert!(!temp.exists());
        let _ = std::fs::remove_file(path);
    }
}
