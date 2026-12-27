//! The controls of a window themselves, as signing in needs them. What is written goes into this very control, whatever has the keyboard.
//!
//! Which controls these are, and whether anything may go there, is decided by whoever asks: see `forms` of the hands.

use crate::{
    Seen, Unseen,
    tree::{self, ENABLED, Element, FOCUSED, HIDDEN, KIND, READONLY, SECRET, Session, VALUE},
    windows as wins,
};
use std::{cell::RefCell, mem::ManuallyDrop};
use windows::{
    Win32::{
        Foundation::{CloseHandle, ERROR_SHARING_VIOLATION, GENERIC_WRITE},
        Storage::FileSystem::{
            CreateFileW, FILE_ADD_FILE, FILE_ADD_SUBDIRECTORY, FILE_FLAG_BACKUP_SEMANTICS,
            FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
            OPEN_EXISTING,
        },
        UI::Accessibility::{IUIAutomationValuePattern, TreeScope_Subtree, UIA_PATTERN_ID},
    },
    core::{BSTR, HSTRING, Interface},
};
use xenode_mind::{rows::Rect, window::Window};

/// A control that was found. It stays the same one, also when the page changes: then it does not answer any more.
pub type El = usize;

/// What can be asked of a control with yes, no, or no answer at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Is {
    Enabled,
    /// It has scrolled away, or nobody can see it.
    Hidden,
    /// It has the keyboard.
    Focused,
    /// A password field.
    Secret,
    Readonly,
}

/// The texts of a control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Text {
    Name,
    /// What is in it. Of a document its address. A browser gives one dot for each character of a password.
    Value,
}

pub trait Form {
    /// Every control of these kinds, in the order of the page.
    fn search(&self, kinds: &[i32]) -> Seen<Vec<El>>;
    /// What it lies in.
    fn above(&self, el: El) -> Seen<Option<El>>;
    /// Two controls with the same marks are the same one.
    fn id(&self, el: El) -> Seen<Vec<i32>>;
    fn kind(&self, el: El) -> Seen<i32>;
    fn process(&self, el: El) -> Seen<u32>;
    fn is(&self, el: El, what: Is) -> Seen<Option<bool>>;
    fn text(&self, el: El, what: Text) -> Seen<Option<String>>;
    fn place(&self, el: El) -> Seen<Option<Rect>>;
    /// The cursor goes there.
    fn focus(&self, el: El) -> Seen<()>;
    /// What was in it is replaced.
    fn put(&self, el: El, text: &str) -> Seen<()>;
    fn press(&self, el: El) -> Seen<()>;
}

/// So many controls of a window are looked at.
const MOST: i32 = 3000;
/// What a control has whose value can be set.
const HOLDS: i32 = 10002;

struct Controls {
    session: Session,
    found: RefCell<Vec<Element>>,
}

impl Controls {
    fn get(&self, el: El) -> Seen<Element> {
        let found = self.found.borrow();
        found
            .get(el)
            .cloned()
            .ok_or_else(|| Unseen::new("no such control"))
    }

    fn keep(&self, one: Element) -> El {
        let mut found = self.found.borrow_mut();
        found.push(one);
        found.len() - 1
    }
}

impl Form for Controls {
    fn search(&self, kinds: &[i32]) -> Seen<Vec<El>> {
        let mut fits = None;
        for kind in kinds {
            let one = self.session.condition(KIND, *kind)?;
            fits = Some(match fits {
                Some(before) => self.session.either(&before, &one)?,
                None => one,
            });
        }
        let Some(fits) = fits else {
            return Ok(vec![]);
        };
        let found = self.session.scan(TreeScope_Subtree, &fits, &[], MOST)?;
        Ok(found.into_iter().map(|one| self.keep(one)).collect())
    }

    fn above(&self, el: El) -> Seen<Option<El>> {
        let (el, walker) = (self.get(el)?, self.session.raw_walker()?);
        // SAFETY: a plain question.
        let above = tree::there(unsafe { walker.GetParentElement(&el) })?;
        Ok(above.map(|one| self.keep(one)))
    }

    fn id(&self, el: El) -> Seen<Vec<i32>> {
        tree::marks(&self.get(el)?)
    }

    fn kind(&self, el: El) -> Seen<i32> {
        tree::kind(&self.get(el)?)
    }

    fn process(&self, el: El) -> Seen<u32> {
        tree::process(&self.get(el)?)
    }

    fn is(&self, el: El, what: Is) -> Seen<Option<bool>> {
        let what = match what {
            Is::Enabled => ENABLED,
            Is::Hidden => HIDDEN,
            Is::Focused => FOCUSED,
            Is::Secret => SECRET,
            Is::Readonly => READONLY,
        };
        tree::flag(&self.get(el)?, what, false)
    }

    fn text(&self, el: El, what: Text) -> Seen<Option<String>> {
        let what = match what {
            Text::Name => tree::NAME,
            Text::Value => VALUE,
        };
        tree::text(&self.get(el)?, what, false)
    }

    fn place(&self, el: El) -> Seen<Option<Rect>> {
        tree::place(&self.get(el)?, false)
    }

    fn focus(&self, el: El) -> Seen<()> {
        // SAFETY: a plain call.
        unsafe { self.get(el)?.SetFocus()? };
        Ok(())
    }

    fn put(&self, el: El, text: &str) -> Seen<()> {
        let el = self.get(el)?;
        // SAFETY: a plain question.
        let way = tree::there(unsafe { el.GetCurrentPattern(UIA_PATTERN_ID(HOLDS)) })?;
        let way = way.ok_or_else(|| Unseen::new("no value pattern"))?;
        let way: IUIAutomationValuePattern = way.cast()?;
        let copy = Copy::of(text);
        // SAFETY: the text lives until the call is over.
        unsafe { way.SetValue(&copy.0)? };
        Ok(())
    }

    fn press(&self, el: El) -> Seen<()> {
        if tree::invoke(&self.get(el)?)? {
            Ok(())
        } else {
            Err(Unseen::new("no invoke pattern"))
        }
    }
}

/// The copy of a text that is handed to Windows. Nothing of it stays in the memory.
struct Copy(ManuallyDrop<BSTR>);

impl Copy {
    fn of(text: &str) -> Copy {
        Copy(ManuallyDrop::new(BSTR::from(text)))
    }
}

impl Drop for Copy {
    fn drop(&mut self) {
        // SAFETY: it is taken out only here, and not used afterwards.
        let copy = unsafe { ManuallyDrop::take(&mut self.0) };
        let (many, letters) = (copy.len(), copy.into_raw().cast_mut());
        if letters.is_null() {
            return;
        }
        // SAFETY: Windows has made room for that many letters, and nobody else knows this copy.
        unsafe {
            for n in 0..many {
                letters.add(n).write_volatile(0);
            }
            drop(BSTR::from_raw(letters));
        }
    }
}

/// The controls of this window, when it is still the same one.
pub fn open(win: &Window) -> Seen<Box<dyn Form>> {
    let session = tree::session(win.hwnd)?;
    if tree::process(&session.root)? != win.pid {
        return Err(Unseen::new("Accessibility identity changed"));
    }
    Ok(Box::new(Controls {
        session,
        found: RefCell::default(),
    }))
}

/// Whether this account may change the file or add to its folder. Asks for the right to write, changes nothing.
pub fn replaceable(path: &str) -> bool {
    let folder = path.rfind(['\\', '/']).map_or("", |at| &path[..=at]);
    let rights = FILE_ADD_FILE.0 | FILE_ADD_SUBDIRECTORY.0;
    may(path, GENERIC_WRITE.0, FILE_FLAGS_AND_ATTRIBUTES(0))
        || may(folder, rights, FILE_FLAG_BACKUP_SEMANTICS)
}

fn may(target: &str, right: u32, how: FILE_FLAGS_AND_ATTRIBUTES) -> bool {
    let shared = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
    // SAFETY: the text lives until the call is over. What was opened is closed at once.
    unsafe {
        let target = HSTRING::from(target);
        match CreateFileW(&target, right, shared, None, OPEN_EXISTING, how, None) {
            Ok(file) => {
                _ = CloseHandle(file);
                true
            }
            // Allowed, only not while it runs
            Err(why) => why.code() == ERROR_SHARING_VIOLATION.to_hresult(),
        }
    }
}

/// The full path of a running program, or "".
pub fn program(pid: u32) -> String {
    wins::image_of(pid)
}
