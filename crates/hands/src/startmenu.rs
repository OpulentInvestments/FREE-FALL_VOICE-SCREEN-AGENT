//! What is in the Start menu, by its small name, with the address by which Windows starts it.

use std::sync::{Arc, LazyLock, Mutex, Once, PoisonError, RwLock};
use windows::{
    Win32::{
        System::Com::{CoInitializeEx, CoTaskMemFree},
        UI::Shell::{
            BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, KF_FLAG_DEFAULT,
            SHGetKnownFolderItem, SIGDN, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
        },
    },
    core::Result,
};
use xenode_mind::launcher::Apps;
use xenode_py::Str;

/// (name, address) of every app, as Windows lists them.
pub fn listed() -> Result<Vec<(String, String)>> {
    let name = |item: &IShellItem, how: SIGDN| -> Result<String> {
        // SAFETY: Windows gives a text that ends with a zero, and it is released once.
        unsafe {
            let raw = item.GetDisplayName(how)?;
            let text = String::from_utf16_lossy(raw.as_wide());
            CoTaskMemFree(Some(raw.0.cast()));
            Ok(text)
        }
    };
    let mut all = Vec::new();
    // SAFETY: plain calls for this thread. Everything that they give counts its own uses.
    unsafe {
        _ = CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let mut one = [None];
            if items.Next(&mut one, None).is_err() {
                break;
            }
            let [Some(item)] = one else { break };
            let (Ok(title), Ok(id)) = (
                name(&item, SIGDN_NORMALDISPLAY),
                name(&item, SIGDN_PARENTRELATIVEPARSING),
            ) else {
                continue;
            };
            if !title.is_empty() && !id.is_empty() {
                all.push((title.bare().low(), id));
            }
        }
    }
    Ok(all)
}

static KNOWN: LazyLock<RwLock<Option<Arc<Apps>>>> = LazyLock::new(|| RwLock::new(None));
static ASKED: Once = Once::new();

fn known() -> Option<Arc<Apps>> {
    KNOWN.read().unwrap_or_else(PoisonError::into_inner).clone()
}

fn keep(apps: Apps) -> Arc<Apps> {
    let apps = Arc::new(apps);
    *KNOWN.write().unwrap_or_else(PoisonError::into_inner) = Some(apps.clone());
    apps
}

fn ask() -> Arc<Apps> {
    // Of two with the same name the last one counts
    let mut all: Vec<(String, String)> = vec![];
    for (name, id) in listed().unwrap_or_default() {
        match all.iter_mut().find(|one| one.0 == name) {
            Some(one) => one.1 = id,
            None => all.push((name, id)),
        }
    }
    keep(Apps::new(all))
}

/// The apps that may be started. `wait`: until Windows has told them. Else what is known already, and somebody asks meanwhile.
pub fn apps(wait: bool) -> Arc<Apps> {
    static ONE: Mutex<()> = Mutex::new(());
    if let Some(apps) = known() {
        return apps;
    }
    if wait {
        let _alone = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        return known().unwrap_or_else(ask);
    }
    ASKED.call_once(|| {
        std::thread::spawn(|| apps(true));
    });
    Arc::default()
}

/// The user has said yes to a program that is closed otherwise. It lasts until the app is closed.
pub fn allow(name: &str) {
    let mut now = (*apps(true)).clone();
    now.allow(name);
    keep(now);
}
