//! Programs of others that are loaded while the app runs: a DLL with C functions.

use crate::Problem;
use std::{
    ffi::{CString, OsStr},
    path::{Path, PathBuf},
};
use windows::{
    Win32::{
        Foundation::HMODULE,
        System::LibraryLoader::{
            GetProcAddress, LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,
            LoadLibraryExW,
        },
    },
    core::{HSTRING, PCSTR},
};

/// It stays loaded until the process ends: its threads may still run when nobody needs it any more.
#[derive(Clone, Copy)]
pub struct Library(HMODULE);

// SAFETY: it is only the address at which the DLL lies.
unsafe impl Send for Library {}
// SAFETY: the same.
unsafe impl Sync for Library {}

impl Library {
    /// `file`: the whole path. What it needs itself is looked for in its own folder and in those of Windows, nowhere else.
    pub fn load(file: &Path) -> Result<Library, Problem> {
        // With a “/” in the path, Windows takes another folder for its own
        let file = PathBuf::from(file.to_string_lossy().replace('/', "\\"));
        let how = LOAD_LIBRARY_SEARCH_DEFAULT_DIRS | LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR;
        // SAFETY: the text lives until the call is over.
        let there = unsafe { LoadLibraryExW(&HSTRING::from(file.as_path()), None, how) };
        there.map(Library).map_err(|error| {
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            Problem(format!("{name} cannot be loaded ({:08x})", error.code().0))
        })
    }

    /// The address of a function in it.
    ///
    /// # Safety
    ///
    /// `T` is the type of a function with exactly the arguments and the result that this one has.
    pub unsafe fn function<T: Copy>(self, name: &str) -> Result<T, Problem> {
        const { assert!(size_of::<T>() == size_of::<usize>()) };
        let missing = || Problem(format!("{name} is missing"));
        let word = CString::new(name).map_err(|_| missing())?;
        // SAFETY: the name lives until the call is over, and the caller promises what the function is.
        unsafe {
            let found = GetProcAddress(self.0, PCSTR(word.as_ptr().cast())).ok_or_else(missing)?;
            Ok(std::mem::transmute_copy(&found))
        }
    }
}

/// A path as these libraries want it.
pub fn path(place: &Path) -> Result<CString, Problem> {
    text(place.as_os_str())
}

fn text(place: &OsStr) -> Result<CString, Problem> {
    let text = place
        .to_str()
        .ok_or_else(|| Problem::new("a path cannot be written down"))?;
    CString::new(text).map_err(|_| Problem::new("a path has a zero in it"))
}
