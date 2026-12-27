//! Whether somebody speaks. A small network says that for each 32 ms, on the processor. It runs in the library of whisper.cpp.

use crate::{
    Problem,
    indic::PROGRAM,
    library::{Library, path},
    part, samples,
    transcribe::go_first,
};
use sha2::{Digest, Sha256};
use std::{
    ffi::{c_char, c_int, c_void},
    path::{Path, PathBuf},
    sync::Mutex,
};

pub const MODEL: &str = "models/ggml-silero-v6.2.0.bin";
const SIZE: u64 = 885_098;
const SHA: &str = "2aa269b785eeb53a82983a20501ddf7c1d9c48e33ab63a41391ac6c9f7fb6987";
/// The folder with the library.
pub const FOLDER: &str = "whisper/Release";
/// The network looks at so many samples at once: 32 ms.
const WINDOW: usize = 512;
/// From here on a window is speech at the beginning of a phrase, and within one.
const BEGINS: f64 = 0.55;
const GOES_ON: f64 = 0.32;

/// Whether this file is the network that was tested, whole and unchanged.
pub fn valid(file: &Path) -> bool {
    std::fs::metadata(file).is_ok_and(|about| about.is_file() && about.len() == SIZE)
        && std::fs::read(file).is_ok_and(|data| format!("{:x}", Sha256::digest(data)) == SHA)
}

/// Whether the network and its library are on this PC.
pub fn there() -> bool {
    part(MODEL).is_file() && part(FOLDER).join("whisper.dll").is_file()
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Params {
    threads: c_int,
    gpu: bool,
    device: c_int,
}

type Context = *mut c_void;

#[derive(Clone, Copy)]
struct Runtime {
    open: unsafe extern "C" fn(*const c_char, Params) -> Context,
    listen: unsafe extern "C" fn(Context, *const f32, c_int) -> bool,
    many: unsafe extern "C" fn(Context) -> c_int,
    scores: unsafe extern "C" fn(Context) -> *const f32,
    reset: unsafe extern "C" fn(Context),
    free: unsafe extern "C" fn(Context),
}

/// Otherwise four lines are printed for each piece of sound.
unsafe extern "C" fn quiet(_: c_int, _: *const c_char, _: *mut c_void) {}

type Log = unsafe extern "C" fn(c_int, *const c_char, *mut c_void);

impl Runtime {
    /// The library in this folder. It is loaded once.
    fn of(folder: &Path) -> Result<Runtime, Problem> {
        static LOADED: Mutex<Vec<(PathBuf, Runtime)>> = Mutex::new(vec![]);
        let mut loaded = LOADED.lock().unwrap_or_else(|broken| broken.into_inner());
        if let Some((_, there)) = loaded.iter().find(|(place, _)| place == folder) {
            return Ok(*there);
        }
        let words = part(PROGRAM);
        if words.is_file() {
            go_first(&words);
        }
        // SAFETY: these are the functions of whisper.cpp as its header declares them.
        let there = unsafe {
            let backend = Library::load(&folder.join("ggml.dll"))?;
            let look: unsafe extern "C" fn(*const c_char) =
                backend.function("ggml_backend_load_all_from_path")?;
            look(path(folder)?.as_ptr());
            let dll = Library::load(&folder.join("whisper.dll"))?;
            let log: unsafe extern "C" fn(Log, *mut c_void) = dll.function("whisper_log_set")?;
            log(quiet, std::ptr::null_mut());
            Runtime {
                open: dll.function("whisper_vad_init_from_file_with_params")?,
                listen: dll.function("whisper_vad_detect_speech_no_reset")?,
                many: dll.function("whisper_vad_n_probs")?,
                scores: dll.function("whisper_vad_probs")?,
                reset: dll.function("whisper_vad_reset_state")?,
                free: dll.function("whisper_vad_free")?,
            }
        };
        loaded.push((folder.to_owned(), there));
        Ok(there)
    }
}

pub struct Silero {
    lib: Runtime,
    context: Context,
    /// What was too short for a window, and waits for more sound.
    pending: Vec<u8>,
    /// So many windows in a row were speech.
    streak: u32,
}

// SAFETY: it is used by one thread at a time, and does not care which one that is.
unsafe impl Send for Silero {}

impl Silero {
    /// The network of this PC.
    pub fn new() -> Result<Silero, Problem> {
        Silero::from(&part(MODEL), &part(FOLDER))
    }

    /// `folder`: where its library is.
    pub fn from(model: &Path, folder: &Path) -> Result<Silero, Problem> {
        if !valid(model) {
            return Err(Problem::new("Missing or invalid Silero model"));
        }
        let (lib, file) = (Runtime::of(folder)?, path(model)?);
        let how = Params {
            threads: 1,
            gpu: false,
            device: 0,
        };
        // SAFETY: the path lives until the call is over.
        let context = unsafe { (lib.open)(file.as_ptr(), how) };
        if context.is_null() {
            return Err(Problem::new("Silero initialization failed"));
        }
        let mut one = Silero {
            lib,
            context,
            pending: vec![],
            streak: 0,
        };
        one.reset();
        Ok(one)
    }

    /// The next sound has nothing to do with what came before it.
    pub fn reset(&mut self) {
        self.pending.clear();
        self.streak = 0;
        // SAFETY: the context is open as long as this lives.
        unsafe { (self.lib.reset)(self.context) };
    }

    /// How much each window sounds like speech, from 0 to 1. What does not fill a window is kept for the next time.
    pub fn scores(&mut self, pcm: &[u8]) -> Result<Vec<f32>, Problem> {
        self.pending.extend_from_slice(pcm);
        let many = self.pending.len() / (2 * WINDOW);
        if many == 0 {
            return Ok(vec![]);
        }
        let whole: Vec<u8> = self.pending.drain(..2 * WINDOW * many).collect();
        let sound: Vec<f32> = samples(&whole).map(|v| f32::from(v) / 32768.0).collect();
        // SAFETY: the library reads `sound`, and lends its scores until the next call. They are copied before that.
        let scores = unsafe {
            if !(self.lib.listen)(self.context, sound.as_ptr(), sound.len() as c_int) {
                return Err(Problem::new("Silero processing failed"));
            }
            let (size, all) = (
                (self.lib.many)(self.context),
                (self.lib.scores)(self.context),
            );
            if size != many as c_int || all.is_null() {
                let told = format!(
                    "Unexpected probability count {size} for {} samples",
                    sound.len()
                );
                return Err(Problem(told));
            }
            std::slice::from_raw_parts(all, many).to_vec()
        };
        if scores.iter().all(|one| (0.0..=1.0).contains(one)) {
            Ok(scores)
        } else {
            Err(Problem::new("Invalid speech score"))
        }
    }

    /// Whether this sound is speech. It takes three windows in a row to begin, and less to go on. `active`: somebody is speaking already.
    pub fn speech(&mut self, pcm: &[u8], active: bool) -> Result<bool, Problem> {
        let mut detected = false;
        for score in self.scores(pcm)?.into_iter().map(f64::from) {
            self.streak = if score >= BEGINS { self.streak + 1 } else { 0 };
            detected |= self.streak >= 3 || active && score >= GOES_ON;
        }
        Ok(detected)
    }
}

impl Drop for Silero {
    fn drop(&mut self) {
        // SAFETY: nobody uses the context after this.
        unsafe { (self.lib.free)(self.context) };
    }
}
