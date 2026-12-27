//! The large parts of the old app: the speech model, the programs that run it, what reads the screen, the typeface. They are found in its folder
//! and used from there, so that nothing has to be fetched twice. Before the user deletes that folder they are copied.

use std::{
    fs, io,
    path::{Path, PathBuf},
};
use windows::{Win32::Storage::FileSystem::GetDiskFreeSpaceExW, core::HSTRING};

/// The folders with them. They have the same names here.
const FOLDERS: [&str; 6] = [
    "fonts",
    "indic",
    "models",
    "whisper/Release",
    "stockfish",
    "app/brain/python/Lib/site-packages/onnxruntime/capi",
];
/// What is needed of them. The rest is Python, or programs that nobody starts.
const KINDS: [&str; 7] = ["bin", "dll", "gguf", "md", "onnx", "ttf", "txt"];
/// So much has to stay free on the disk.
const FREE: u64 = 2 << 30;

fn needed(file: &Path) -> bool {
    let end = |one: &Path| {
        one.extension()
            .map(|end| end.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    };
    let program = file.file_name().is_some_and(|name| {
        name.to_string_lossy()
            .to_lowercase()
            .starts_with("stockfish")
    });
    KINDS.contains(&end(file).as_str())
        || program
        || file.parent().is_some_and(|one| one.ends_with("licenses"))
}

/// Every file below a folder.
fn files(folder: &Path, found: &mut Vec<PathBuf>) {
    for one in fs::read_dir(folder).into_iter().flatten().flatten() {
        match one.file_type() {
            Ok(kind) if kind.is_dir() => files(&one.path(), found),
            Ok(kind) if kind.is_file() => found.push(one.path()),
            _ => {} // a link may lead anywhere
        }
    }
}

/// The ones that are only there: the name below the folder, and how large it is.
fn only_there(app: &Path) -> Vec<(PathBuf, u64)> {
    let own = [xenode_home::beside(), xenode_home::folder()];
    let mut all = vec![];
    for folder in FOLDERS {
        files(&app.join(folder), &mut all);
    }
    all.into_iter()
        .filter(|file| needed(file))
        .filter_map(|file| {
            let name = file.strip_prefix(app).ok()?.to_owned();
            let size = fs::metadata(&file).ok()?.len();
            let here = own
                .iter()
                .any(|own| fs::metadata(own.join(&name)).is_ok_and(|one| one.len() == size));
            (!here).then_some((name, size))
        })
        .collect()
}

/// So many bytes are used from there.
pub fn borrowed(app: &Path) -> u64 {
    only_there(app).iter().map(|one| one.1).sum()
}

/// So many bytes are free where this folder is.
fn free(folder: &Path) -> u64 {
    let mut free = 0;
    // SAFETY: Windows writes one number.
    let asked = unsafe { GetDiskFreeSpaceExW(&HSTRING::from(folder), Some(&mut free), None, None) };
    if asked.is_ok() { free } else { u64::MAX }
}

/// One file. On the same disk both names lead to the same bytes: that takes no time and no room.
fn copy_file(from: &Path, to: &Path) -> io::Result<()> {
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder)?;
    }
    if to.exists() {
        fs::remove_file(to)?; // an unfinished one
    }
    if fs::hard_link(from, to).is_ok() {
        return Ok(());
    }
    let mut beside = to.as_os_str().to_owned();
    beside.push(".part");
    let beside = PathBuf::from(beside);
    let copied = fs::copy(from, &beside).and_then(|_| fs::rename(&beside, to));
    copied.inspect_err(|_| _ = fs::remove_file(&beside))
}

/// A folder with everything in it that `wanted` says yes to.
pub fn copy(from: &Path, to: &Path, wanted: &dyn Fn(&Path) -> bool) -> io::Result<()> {
    let mut all = vec![];
    files(from, &mut all);
    for file in all.iter().filter(|one| wanted(one)) {
        if let Ok(name) = file.strip_prefix(from) {
            let to = to.join(name);
            if let Some(folder) = to.parent() {
                fs::create_dir_all(folder)?;
            }
            fs::copy(file, to)?;
        }
    }
    Ok(())
}

/// Copy the large parts here. It takes as long as 1.5 GB take. It can be done again after it broke off.
pub fn bring(app: &Path) -> io::Result<()> {
    let own = xenode_home::folder();
    fs::create_dir_all(&own)?;
    let all = only_there(app);
    let size: u64 = all.iter().map(|one| one.1).sum();
    if size > 0 && free(&own) < size + FREE {
        return Err(io::ErrorKind::StorageFull.into());
    }
    for (name, _) in all {
        copy_file(&app.join(&name), &own.join(&name))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_needed() {
        for (name, yes) in [
            ("indic/transcribe.dll", true),
            ("indic/licenses/LICENSE", true),
            ("indic/transcribe_cpp/__init__.py", false),
            ("whisper/Release/main.exe", false),
            ("stockfish/stockfish-windows-x86-64.exe", true),
            ("models/reading/READ.ONNX", true),
            ("onnxruntime/capi/onnxruntime_pybind11_state.pyd", false),
        ] {
            assert_eq!(needed(Path::new(name)), yes, "{name}");
        }
    }

    #[test]
    fn there_is_room_on_this_pc() {
        let free = free(&std::env::temp_dir());
        assert!(free > 0 && free < u64::MAX);
        assert_eq!(super::free(Path::new("Q:/nowhere/at/all")), u64::MAX);
    }
}
