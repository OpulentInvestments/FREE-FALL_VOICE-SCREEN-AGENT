//! The library that runs the speech model (transcribe.cpp), as its header declares it.

use crate::{
    Problem,
    library::{Library, path},
};
use std::{
    ffi::{CStr, CString, c_char, c_int, c_void},
    path::Path,
    sync::Mutex,
};

/// What went wrong with one piece of sound.
#[derive(Debug, PartialEq, Eq)]
pub enum Trouble {
    /// It began to repeat itself, or found no end: that was no speech.
    Endless,
    Other(c_int),
}

const OUTPUT_TRUNCATED: c_int = 18;
const OUTPUT_REPETITION: c_int = 19;

#[repr(C)]
struct LoadParams {
    struct_size: u64,
    backend: c_int,
    device: *mut c_void,
    no_mmap: bool,
    metadata_only: bool,
}

#[repr(C)]
struct SessionParams {
    struct_size: u64,
    n_threads: c_int,
    kv_type: c_int,
    n_ctx: i32,
}

#[repr(C)]
struct RunParams {
    struct_size: u64,
    task: c_int,
    timestamps: c_int,
    pnc: c_int,
    itn: c_int,
    diarize: c_int,
    language: *const c_char,
    target_language: *const c_char,
    keep_special_tags: bool,
    family: *const c_void,
    spec_k_drafts: i32,
    vocabulary: *const *const c_char,
    n_vocabulary: i32,
    prompt: *const c_char,
    prefix: *const c_char,
    transcript_style: c_int,
}

/// The version for which all of this holds.
const VERSION: &str = "0.6.0";
/// The number that the library has for each of them, and its size.
const LAYOUT: [(c_int, usize); 3] = [
    (0, size_of::<LoadParams>()),
    (1, size_of::<SessionParams>()),
    (2, size_of::<RunParams>()),
];

/// Where the model works.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    Processor = 1,
    /// The graphics card.
    Vulkan = 3,
}

const TIMESTAMPS_AUTO: c_int = 1;

type Handle = *mut c_void;

#[derive(Clone, Copy)]
struct Runtime {
    load_params: unsafe extern "C" fn(*mut LoadParams),
    load: unsafe extern "C" fn(*const c_char, *const LoadParams, *mut Handle) -> c_int,
    unload: unsafe extern "C" fn(Handle),
    session_params: unsafe extern "C" fn(*mut SessionParams),
    begin: unsafe extern "C" fn(Handle, *const SessionParams, *mut Handle) -> c_int,
    end: unsafe extern "C" fn(Handle),
    run_params: unsafe extern "C" fn(*mut RunParams),
    run: unsafe extern "C" fn(Handle, *const f32, c_int, *const RunParams) -> c_int,
    text: unsafe extern "C" fn(Handle) -> *const c_char,
}

/// It tells a lot about itself, and nobody reads that.
unsafe extern "C" fn quiet(_: c_int, _: *const c_char, _: *mut c_void) {}

type Log = unsafe extern "C" fn(c_int, *const c_char, *mut c_void);

impl Runtime {
    /// It is loaded once.
    fn of(program: &Path) -> Result<Runtime, Problem> {
        static LOADED: Mutex<Option<Runtime>> = Mutex::new(None);
        let mut loaded = LOADED.lock().unwrap_or_else(|broken| broken.into_inner());
        if let Some(there) = *loaded {
            return Ok(there);
        }
        let folder = program.parent().unwrap_or(program);
        // SAFETY: these are the functions of transcribe.cpp as its header declares them.
        let there = unsafe {
            let dll = Library::load(program)?;
            let size: unsafe extern "C" fn(c_int) -> usize =
                dll.function("transcribe_abi_struct_size")?;
            if LAYOUT.iter().any(|(id, wanted)| size(*id) != *wanted) {
                return Err(Problem::new("another version of the speech library"));
            }
            let version: unsafe extern "C" fn() -> *const c_char =
                dll.function("transcribe_version")?;
            let version = CStr::from_ptr(version()).to_string_lossy();
            if !(version == VERSION || version.starts_with(&format!("{VERSION}."))) {
                return Err(Problem::new("another version of the speech library"));
            }
            let look: unsafe extern "C" fn(*const c_char) -> c_int =
                dll.function("transcribe_init_backends")?;
            if look(path(folder)?.as_ptr()) != 0 {
                return Err(Problem::new("nothing on this PC can run the speech model"));
            }
            let log: unsafe extern "C" fn(Log, *mut c_void) = dll.function("transcribe_log_set")?;
            log(quiet, std::ptr::null_mut());
            Runtime {
                load_params: dll.function("transcribe_model_load_params_init")?,
                load: dll.function("transcribe_model_load_file")?,
                unload: dll.function("transcribe_model_free")?,
                session_params: dll.function("transcribe_session_params_init")?,
                begin: dll.function("transcribe_session_init")?,
                end: dll.function("transcribe_session_free")?,
                run_params: dll.function("transcribe_run_params_init")?,
                run: dll.function("transcribe_run")?,
                text: dll.function("transcribe_full_text")?,
            }
        };
        *loaded = Some(there);
        Ok(there)
    }
}

/// Load the library, but no model. Other libraries bring a `ggml-base.dll` along as well, and whichever comes first is taken for all: with that of
/// Silero this one cannot be loaded any more, the other way round both work.
pub fn go_first(program: &Path) {
    _ = Runtime::of(program); // when it is broken, whoever needs the model will be told
}

/// The model, loaded and ready to listen.
pub struct Session {
    lib: Runtime,
    model: Handle,
    session: Handle,
}

// SAFETY: it is used by one thread at a time, and does not care which one that is.
unsafe impl Send for Session {}

impl Session {
    /// `program`: the DLL. `model`: the file with the model.
    pub fn new(program: &Path, model: &Path, backend: Backend) -> Result<Session, Problem> {
        let (lib, file) = (Runtime::of(program)?, path(model)?);
        let mut one = Session {
            lib,
            model: std::ptr::null_mut(),
            session: std::ptr::null_mut(),
        };
        // SAFETY: the library fills the structures with what is usual before anything is changed, and everything lives until its call is over.
        // What was opened before something fails is closed when `one` goes.
        unsafe {
            let mut how = std::mem::zeroed::<LoadParams>();
            (lib.load_params)(&mut how);
            how.backend = backend as c_int;
            (how.no_mmap, how.metadata_only) = (false, false);
            let done = (lib.load)(file.as_ptr(), &how, &mut one.model);
            if done != 0 || one.model.is_null() {
                return Err(Problem(format!("loading the speech model: {done}")));
            }
            let mut how = std::mem::zeroed::<SessionParams>();
            (lib.session_params)(&mut how);
            (how.n_threads, how.kv_type, how.n_ctx) = (0, 0, 0);
            let done = (lib.begin)(one.model, &how, &mut one.session);
            if done != 0 || one.session.is_null() {
                return Err(Problem(format!("opening the speech model: {done}")));
            }
        }
        Ok(one)
    }

    /// The words in this sound: 16,000 numbers from -1 to 1 for each second. `language`: its code.
    pub fn run(&mut self, sound: &[f32], language: &str) -> Result<String, Trouble> {
        let wrong = |_| Trouble::Other(-1);
        let many = c_int::try_from(sound.len()).map_err(wrong)?;
        let language = CString::new(language).map_err(|_| Trouble::Other(-1))?;
        // SAFETY: as above. The library lends the text until its next call, and it is copied before that.
        unsafe {
            let mut how = std::mem::zeroed::<RunParams>();
            (self.lib.run_params)(&mut how);
            how.timestamps = TIMESTAMPS_AUTO;
            how.language = language.as_ptr();
            how.spec_k_drafts = -1;
            match (self.lib.run)(self.session, sound.as_ptr(), many, &how) {
                0 => {}
                OUTPUT_TRUNCATED | OUTPUT_REPETITION => return Err(Trouble::Endless),
                other => return Err(Trouble::Other(other)),
            }
            let text = (self.lib.text)(self.session);
            Ok(if text.is_null() {
                String::new()
            } else {
                CStr::from_ptr(text).to_string_lossy().into_owned()
            })
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY: nobody uses the two after this, and the session goes before its model.
        unsafe {
            if !self.session.is_null() {
                (self.lib.end)(self.session);
            }
            if !self.model.is_null() {
                (self.lib.unload)(self.model);
            }
        }
    }
}
