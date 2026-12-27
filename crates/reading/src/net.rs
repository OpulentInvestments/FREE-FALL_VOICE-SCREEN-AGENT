//! ONNX Runtime, the library that runs the networks, through its interface for C. It is loaded only when it is needed, and its file is found while
//! the program runs: without it the app starts and works as well.

use std::{
    ffi::{CStr, CString, c_char, c_int, c_void},
    marker::PhantomData,
    path::Path,
    ptr::{null, null_mut},
    slice,
    sync::{Mutex, OnceLock},
};
use windows::{
    Win32::System::LibraryLoader::{GetProcAddress, LOAD_WITH_ALTERED_SEARCH_PATH, LoadLibraryExW},
    core::{HSTRING, s},
};

/// So many threads of the processor work on one picture.
const THREADS: c_int = 4;
/// Of the interface. The functions that are used here are in it since then, and no version moves them.
const VERSION: u32 = 11;
/// Only what is really broken is written to the console.
const ERRORS: c_int = 3;
const WARNINGS: c_int = 2;
/// Numbers of the kinds of memory and of values.
const ARENA: c_int = 1;
const USUAL: c_int = 0;
const FLOAT: c_int = 1;

type Any = *mut c_void;
/// Null is good. Everything else holds a sentence, and is given back.
type Status = *mut c_void;

/// A function of the interface: its place in the table, and what it takes.
macro_rules! functions {
    ($($name:ident = $place:literal ($($kind:ty),*) $(-> $gives:ty)?;)*) => {
        #[derive(Clone, Copy)]
        struct Api {
            $($name: unsafe extern "system" fn($($kind),*) $(-> $gives)?,)*
        }

        impl Api {
            /// # Safety
            /// `table` is that of ONNX Runtime.
            unsafe fn new(table: *const *const c_void) -> Api {
                Api {
                    // SAFETY: the place holds a function that takes this. The header of the library says so, and it only ever adds functions.
                    $($name: unsafe { std::mem::transmute::<*const c_void, unsafe extern "system" fn($($kind),*) $(-> $gives)?>(*table.add($place)) },)*
                }
            }
        }
    };
}

functions! {
    message = 2 (Status) -> *const c_char;
    env = 3 (c_int, *const c_char, *mut Any) -> Status;
    no_telemetry = 6 (Any) -> Status;
    session = 7 (Any, *const u16, Any, *mut Any) -> Status;
    run = 9 (Any, Any, *const *const c_char, *const Any, usize, *const *const c_char, usize, *mut Any) -> Status;
    options = 10 (*mut Any) -> Status;
    log_level = 22 (Any, c_int) -> Status;
    threads_inside = 24 (Any, c_int) -> Status;
    threads_between = 25 (Any, c_int) -> Status;
    input_name = 36 (Any, usize, Any, *mut *mut c_char) -> Status;
    output_name = 37 (Any, usize, Any, *mut *mut c_char) -> Status;
    tensor = 49 (Any, *mut c_void, usize, *const i64, usize, c_int, *mut Any) -> Status;
    numbers = 51 (Any, *mut *mut c_void) -> Status;
    sides_count = 61 (Any, *mut usize) -> Status;
    sides = 62 (Any, *mut i64, usize) -> Status;
    shape = 65 (Any, *mut Any) -> Status;
    memory = 69 (c_int, c_int, *mut Any) -> Status;
    give_back = 76 (Any, *mut c_void) -> Status;
    allocator = 78 (*mut Any) -> Status;
    drop_status = 93 (Status);
    drop_memory = 94 (Any);
    drop_session = 95 (Any);
    drop_value = 96 (Any);
    drop_shape = 99 (Any);
    drop_options = 100 (Any);
    about = 111 (Any, *mut Any) -> Status;
    about_word = 116 (Any, Any, *const c_char, *mut *mut c_char) -> Status;
    drop_about = 118 (Any);
    setting = 130 (Any, *const c_char, *const c_char) -> Status;
}

/// The library, once for the whole program.
struct Library {
    api: Api,
    env: Any,
    /// Its own memory for texts.
    allocator: Any,
}

// SAFETY: the library may be used from every thread. Its table and these two things stay as they are until the program ends.
unsafe impl Send for Library {}
// SAFETY: as above.
unsafe impl Sync for Library {}

static LIBRARY: OnceLock<Result<Library, String>> = OnceLock::new();

/// Something of the library that is given back at the end.
struct Own<'a> {
    what: Any,
    end: unsafe extern "system" fn(Any),
    of: PhantomData<&'a ()>,
}

impl Own<'_> {
    fn new(what: Any, end: unsafe extern "system" fn(Any)) -> Self {
        Own {
            what,
            end,
            of: PhantomData,
        }
    }
}

impl Drop for Own<'_> {
    fn drop(&mut self) {
        // SAFETY: it came from the library, and nobody has it any more.
        unsafe { (self.end)(self.what) }
    }
}

impl Library {
    fn load(file: &Path) -> Result<Library, String> {
        /// How the library is entered.
        #[repr(C)]
        struct Base {
            table: unsafe extern "system" fn(u32) -> *const *const c_void,
            version: unsafe extern "system" fn() -> *const c_char,
        }
        // SAFETY: the file is that of ONNX Runtime. The function of this name gives such a thing, which lives as long as the library, and that is
        // never let go of.
        let api = unsafe {
            let library = LoadLibraryExW(
                &HSTRING::from(file.as_os_str()),
                None,
                LOAD_WITH_ALTERED_SEARCH_PATH,
            )
            .map_err(|why| why.message())?;
            let door = GetProcAddress(library, s!("OrtGetApiBase"))
                .ok_or("this is not ONNX Runtime".to_owned())?;
            let door: unsafe extern "system" fn() -> *const Base = std::mem::transmute(door);
            let table = ((*door()).table)(VERSION);
            if table.is_null() {
                return Err("this ONNX Runtime is too old".into());
            }
            Api::new(table)
        };
        let mut library = Library {
            api,
            env: null_mut(),
            allocator: null_mut(),
        };
        let (mut env, mut allocator) = (null_mut(), null_mut());
        // SAFETY: the places are written before they are read, and the name lives until the call is over.
        unsafe {
            library.good((api.env)(WARNINGS, c"reading".as_ptr(), &mut env))?;
            library.good((api.no_telemetry)(env))?;
            library.good((api.allocator)(&mut allocator))?;
        }
        (library.env, library.allocator) = (env, allocator);
        Ok(library)
    }

    /// What the library says about a call.
    fn good(&self, status: Status) -> Result<(), String> {
        if status.is_null() {
            return Ok(());
        }
        // SAFETY: it is a message of the library. It is read before it is given back.
        unsafe {
            let why = CStr::from_ptr((self.api.message)(status))
                .to_string_lossy()
                .into_owned();
            (self.api.drop_status)(status);
            Err(why)
        }
    }

    /// A text that the library has made.
    ///
    /// # Safety
    /// It comes from the allocator of the library, or is null.
    unsafe fn text(&self, text: *mut c_char) -> Option<CString> {
        if text.is_null() {
            return None;
        }
        // SAFETY: it ends with a zero, and nobody else gives it back.
        unsafe {
            let own = CStr::from_ptr(text).to_owned();
            _ = self.good((self.api.give_back)(self.allocator, text.cast()));
            Some(own)
        }
    }
}

/// One network. It is used by one thread at a time.
pub struct Net {
    library: &'static Library,
    session: Mutex<Any>,
    input: CString,
    output: CString,
}

// SAFETY: a session may be used from every thread.
unsafe impl Send for Net {}
// SAFETY: as above, and only one runs at a time.
unsafe impl Sync for Net {}

impl Net {
    /// `library`: the file of ONNX Runtime. Only the first one counts.
    pub fn open(library: &Path, file: &Path) -> Result<Net, String> {
        let library = LIBRARY
            .get_or_init(|| Library::load(library))
            .as_ref()
            .map_err(Clone::clone)?;
        let api = &library.api;
        let name = HSTRING::from(file.as_os_str());
        // SAFETY: every place is written by the library before it is read, all texts live until the call with them is over, and what the library
        // gives is given back once.
        unsafe {
            let mut options = null_mut();
            library.good((api.options)(&mut options))?;
            let options = Own::new(options, api.drop_options);
            library.good((api.threads_inside)(options.what, THREADS))?;
            library.good((api.threads_between)(options.what, 1))?;
            // It does not keep the processor busy while there is nothing to read
            let (waits, no) = (c"session.intra_op.allow_spinning", c"0");
            library.good((api.setting)(options.what, waits.as_ptr(), no.as_ptr()))?;
            library.good((api.log_level)(options.what, ERRORS))?;
            let mut session = null_mut();
            library.good((api.session)(
                library.env,
                name.as_ptr(),
                options.what,
                &mut session,
            ))?;
            let session = Own::new(session, api.drop_session);
            let named =
                |which: unsafe extern "system" fn(Any, usize, Any, *mut *mut c_char) -> Status| {
                    let mut text = null_mut();
                    library.good(which(session.what, 0, library.allocator, &mut text))?;
                    library.text(text).ok_or("without a name".to_owned())
                };
            let (input, output) = (named(api.input_name)?, named(api.output_name)?);
            let one = session.what;
            std::mem::forget(session); // the network has it from now on
            Ok(Net {
                library,
                session: Mutex::new(one),
                input,
                output,
            })
        }
    }

    /// A word that its makers have put into the file.
    pub fn about(&self, word: &CStr) -> Result<String, String> {
        let (library, api) = (self.library, &self.library.api);
        let session = self.session.lock().map_err(|why| why.to_string())?;
        // SAFETY: as in `open`.
        unsafe {
            let mut about = null_mut();
            library.good((api.about)(*session, &mut about))?;
            let about = Own::new(about, api.drop_about);
            let mut text = null_mut();
            let asked = (api.about_word)(about.what, library.allocator, word.as_ptr(), &mut text);
            library.good(asked)?;
            let text = library.text(text).ok_or("it does not say that")?;
            text.into_string().map_err(|why| why.to_string())
        }
    }

    /// Let it work on numbers of this shape. `then` sees the shape and the numbers of what comes out.
    pub fn run<T>(
        &self,
        numbers: &[f32],
        shape: &[i64],
        then: impl FnOnce(&[i64], &[f32]) -> T,
    ) -> Result<T, String> {
        let whole: i64 = shape.iter().product();
        if usize::try_from(whole) != Ok(numbers.len()) {
            return Err("the shape does not fit".into());
        }
        let (library, api) = (self.library, &self.library.api);
        let session = self.session.lock().map_err(|why| why.to_string())?;
        // SAFETY: as in `open`. The library only reads the numbers that it is given, and they live longer than the value that is made of them.
        // What it answers lives until `out` is given back, after `then`.
        unsafe {
            let mut memory = null_mut();
            library.good((api.memory)(ARENA, USUAL, &mut memory))?;
            let memory = Own::new(memory, api.drop_memory);
            let mut given = null_mut();
            library.good((api.tensor)(
                memory.what,
                numbers.as_ptr().cast_mut().cast(),
                size_of_val(numbers),
                shape.as_ptr(),
                shape.len(),
                FLOAT,
                &mut given,
            ))?;
            let given = Own::new(given, api.drop_value);
            let mut out = null_mut();
            library.good((api.run)(
                *session,
                null::<c_void>().cast_mut(),
                &self.input.as_ptr(),
                &given.what,
                1,
                &self.output.as_ptr(),
                1,
                &mut out,
            ))?;
            let out = Own::new(out, api.drop_value);
            let mut kind = null_mut();
            library.good((api.shape)(out.what, &mut kind))?;
            let kind = Own::new(kind, api.drop_shape);
            let mut many = 0;
            library.good((api.sides_count)(kind.what, &mut many))?;
            let mut sides = vec![0i64; many];
            library.good((api.sides)(kind.what, sides.as_mut_ptr(), many))?;
            let whole = usize::try_from(sides.iter().product::<i64>()).unwrap_or(0);
            let mut first = null_mut();
            library.good((api.numbers)(out.what, &mut first))?;
            let found = if whole == 0 || first.is_null() {
                &[]
            } else {
                slice::from_raw_parts(first.cast::<f32>().cast_const(), whole)
            };
            Ok(then(&sides, found))
        }
    }
}
