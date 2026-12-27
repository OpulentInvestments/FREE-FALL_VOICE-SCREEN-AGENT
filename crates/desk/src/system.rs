//! The world outside as it really is: Windows, other programs, the internet.

use crate::{
    Desk, hearing, plans,
    world::{
        Ask, Ear, Errand, Found, Heard, Home, Microphone, Office, Refused, Thought, Wishes, Work,
        Worker, World,
    },
};
use chrono::Local;
use serde_json::{Value, json};
use std::{
    io,
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{Receiver, Sender, channel},
    },
    thread,
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use windows::{
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, LPARAM, WPARAM},
        Media::Speech::{ISpVoice, SPF_ASYNC, SPF_IS_NOT_XML, SPF_PURGEBEFORESPEAK, SpVoice},
        System::{
            Com::{
                CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
                CoTaskMemFree,
            },
            Registry::*,
            Threading::GetCurrentThreadId,
        },
        UI::{
            Input::KeyboardAndMouse::{MOD_ALT, MOD_CONTROL, RegisterHotKey, UnregisterHotKey},
            Shell::{
                Common::COMDLG_FILTERSPEC, FOLDERID_Documents, FOS_FILEMUSTEXIST,
                FOS_FORCEFILESYSTEM, FileOpenDialog, IFileOpenDialog, KF_FLAG_DEFAULT,
                SHGetKnownFolderPath, SIGDN_FILESYSPATH, ShellExecuteW,
            },
            WindowsAndMessaging::*,
        },
    },
    core::{BOOL, HSTRING, PCWSTR, w},
};
use xenode_cloud::{
    client::{Client, Question},
    exchange::Once,
    office::{self, Refused as No},
    sight::eyesight,
};
use xenode_hands::{forms, real::Real, world::World as Screen};
use xenode_mind::{veil::Veil, window::Window};
use xenode_secrets::Look;
use xenode_sound::{Problem, microphone};
use xenode_task::{
    serve::let_go,
    worker::{self, TASK, Told},
};
use xenode_thinker::{Agent, Model, Set, Thinker, Use, codex};
use xenode_update::{self as update, Newest, Source};

pub(crate) const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
pub(crate) const APPROVED: PCWSTR =
    w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run");
const LOOK: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
/// Something has come back from another thread.
const BACK: u32 = WM_APP + 1;

/// Where other threads leave what the desk has to do.
#[derive(Clone)]
pub struct Post {
    box_: Sender<Errand>,
    thread: u32,
}

impl Post {
    pub fn send(&self, errand: Errand) {
        if self.box_.send(errand).is_ok() {
            // SAFETY: a plain call. When the desk is gone nothing happens.
            unsafe { _ = PostThreadMessageW(self.thread, BACK, WPARAM(0), LPARAM(0)) };
        }
    }
}

pub struct System {
    post: Post,
    voice: Option<ISpVoice>,
    sound: (i32, i32),
    tray: crate::tray::Tray,
    screen: Arc<dyn Screen>,
    thinker: Thinker,
    signs: hearing::Signs,
}

impl Drop for System {
    fn drop(&mut self) {
        self.thinker.agent.close();
        self.thinker.model.close();
    }
}

impl Worker for worker::Worker {
    fn pid(&self) -> u32 {
        self.pid
    }

    fn send(&self, line: Value) {
        worker::Worker::send(self, line);
    }

    fn is_alive(&self) -> bool {
        worker::Worker::is_alive(self)
    }

    fn kill(&self) {
        worker::Worker::kill(self);
    }
}

/// Whoever thinks. What they have to say about it goes into the messages of the desk.
fn thinker(post: Post) -> Thinker {
    let model = Model::new(Set::default());
    let home = xenode_home::folder();
    let skills = vec![xenode_home::beside().join("skills"), home.join("skills")];
    let agent = Agent::new(
        model.clone(),
        codex::started(home.join("codex")),
        skills,
        move |told| {
            let told = told.to_owned();
            post.send(Box::new(move |desk| desk.keep_message(&told)));
        },
    );
    Thinker { model, agent }
}

/// A value of this user's part of the registry, as bytes.
pub(crate) fn value(path: PCWSTR, name: PCWSTR) -> io::Result<Option<Vec<u8>>> {
    let mut many = 0;
    let ask = |to: Option<*mut u8>, many: &mut u32| {
        // SAFETY: Windows writes at most as many bytes as it is told that there are.
        unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                path,
                name,
                RRF_RT_ANY,
                None,
                to.map(|one| one.cast()),
                Some(many),
            )
        }
    };
    let found = ask(None, &mut many);
    if found == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    found.ok()?;
    let mut bytes = vec![0; many as usize];
    ask(Some(bytes.as_mut_ptr()), &mut many).ok()?;
    bytes.truncate(many as usize);
    Ok(Some(bytes))
}

pub(crate) fn units(bytes: &[u8]) -> String {
    let all: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|two| u16::from_le_bytes(*two))
        .collect();
    String::from_utf16_lossy(all.split(|one| *one == 0).next().unwrap_or_default())
}

/// How Windows starts the app. That process watches the real one, and starts it again after a crash.
pub(crate) fn command() -> io::Result<String> {
    Ok(format!("\"{}\"", std::env::current_exe()?.display()))
}

impl System {
    /// It belongs to the thread that makes it: there the desk lives.
    pub fn new() -> windows::core::Result<(System, Receiver<Errand>)> {
        let (box_, receiver) = channel();
        // SAFETY: plain calls for this thread. The queue for messages is there after the second one.
        let thread = unsafe {
            _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let mut message = MSG::default();
            _ = PeekMessageW(&mut message, None, WM_USER, WM_USER, PM_NOREMOVE);
            GetCurrentThreadId()
        };
        let post = Post { box_, thread };
        let system = System {
            thinker: thinker(post.clone()),
            screen: Arc::new(Real::new()),
            signs: hearing::Signs::new()?,
            post,
            voice: None,
            sound: (1, 100),
            tray: crate::tray::Tray::new()?,
        };
        Ok((system, receiver))
    }

    pub fn post(&self) -> Post {
        self.post.clone()
    }

    /// Something that happened to the sign beside the clock.
    pub fn tray_events(&self) -> crate::tray::Events {
        self.tray.events()
    }
}

/// The microphone of this PC, and since when it is open.
struct Opened(microphone::Microphone, Instant);

fn heard_nothing(problem: Problem) -> io::Error {
    io::Error::other(problem.0)
}

impl Microphone for Opened {
    fn read(&mut self) -> io::Result<Vec<u8>> {
        let now = self.1.elapsed().as_secs_f64();
        self.0.read(now, false).map_err(heard_nothing)
    }
    fn clean(&mut self, on: bool) {
        self.0.clean = on;
    }
    fn cleaning(&self) -> bool {
        self.0.cleaning(self.1.elapsed().as_secs_f64())
    }
    fn silent(&self) -> f64 {
        self.0.silent
    }
}

/// The user chooses a file.
fn choose(title: &str) -> windows::core::Result<Option<PathBuf>> {
    // SAFETY: COM is there on this thread, and everything given to the dialog lives until it is closed.
    unsafe {
        _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL)?;
        dialog.SetTitle(&HSTRING::from(title))?;
        dialog.SetOptions(dialog.GetOptions()? | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM)?;
        dialog.SetFileTypes(&[
            COMDLG_FILTERSPEC {
                pszName: w!("Settings (.env)"),
                pszSpec: w!("*.env;.env*;*.env.*"),
            },
            COMDLG_FILTERSPEC {
                pszName: w!("All files"),
                pszSpec: w!("*.*"),
            },
        ])?;
        if dialog.Show(None).is_err() {
            return Ok(None); // closed without a choice
        }
        let name = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let file = name.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(name.0.cast()));
        Ok(file)
    }
}

impl From<No> for Refused {
    fn from(no: No) -> Refused {
        Refused {
            text: no.text,
            code: no.code,
        }
    }
}

impl World for System {
    fn aside(&mut self, work: Work) {
        let post = self.post.clone();
        // Without another thread it is done here: late is better than never
        let started = thread::Builder::new()
            .name("aside".into())
            .spawn(move || post.send(work()));
        _ = started;
    }

    fn wishes(&self) -> Wishes {
        let light = value(LOOK, w!("AppsUseLightTheme")).ok().flatten();
        let mut moves = BOOL(1);
        // SAFETY: Windows writes one BOOL.
        unsafe {
            _ = SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                Some((&raw mut moves).cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            );
        }
        Wishes {
            dark: light.is_some_and(|bytes| bytes.first() == Some(&0)),
            reduce: !moves.as_bool(),
        }
    }

    fn day(&self) -> String {
        Local::now().format("%Y-%m-%d").to_string()
    }

    fn starts(&self) -> io::Result<bool> {
        let name = HSTRING::from(xenode_home::name());
        let name = PCWSTR(name.as_ptr());
        // The list of startup apps in the task manager can switch it off as well
        let off = value(APPROVED, name)?
            .is_some_and(|bytes| bytes.first().is_some_and(|one| one & 1 == 1));
        let mine = value(RUN, name)?.map(|bytes| units(&bytes));
        Ok(!off && mine == Some(command()?))
    }

    fn start(&mut self, on: bool) -> io::Result<()> {
        let name = HSTRING::from(xenode_home::name());
        let line: Vec<u16> = command()?.encode_utf16().chain([0]).collect();
        // SAFETY: the name and the line live until the calls are over, and the size is that of the line.
        let done = unsafe {
            if on {
                let size = size_of_val(line.as_slice()) as u32;
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    RUN,
                    &name,
                    REG_SZ.0,
                    Some(line.as_ptr().cast()),
                    size,
                )
            } else {
                RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, &name)
            }
        };
        if done == ERROR_FILE_NOT_FOUND && !on {
            return Ok(());
        }
        Ok(done.ok()?)
    }

    fn open(&mut self, what: &str) {
        // SAFETY: the text lives until the call is over.
        unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                &HSTRING::from(what),
                None,
                None,
                SW_SHOWNORMAL,
            )
        };
    }

    fn speak(&mut self, text: &str) -> bool {
        if self.voice.is_none() {
            // SAFETY: COM is there on this thread.
            self.voice = unsafe { CoCreateInstance(&SpVoice, None, CLSCTX_ALL) }.ok();
            let (rate, volume) = self.sound;
            self.tune_voice(rate, volume);
        }
        let how = (SPF_ASYNC.0 | SPF_PURGEBEFORESPEAK.0 | SPF_IS_NOT_XML.0) as u32;
        let said = self.voice.as_ref().is_some_and(|voice| {
            // SAFETY: Windows keeps its own copy of the text.
            unsafe { voice.Speak(&HSTRING::from(text), how, None) }.is_ok()
        });
        if !said {
            self.voice = None; // another loudspeaker may be there the next time
        }
        said
    }

    fn speaks(&self) -> bool {
        // SAFETY: a plain question.
        self.voice.as_ref().is_some_and(|voice| {
            let result = unsafe {
                (windows::core::Interface::vtable(voice).WaitUntilDone)(
                    windows::core::Interface::as_raw(voice),
                    0,
                )
            };
            result.0 != 0 // it is not done yet
        })
    }

    fn hush(&mut self) {
        if let Some(voice) = &self.voice {
            let how = (SPF_ASYNC.0 | SPF_PURGEBEFORESPEAK.0) as u32;
            // SAFETY: a plain call.
            unsafe { _ = voice.Speak(&HSTRING::new(), how, None) };
        }
    }

    fn tune_voice(&mut self, rate: i32, volume: i32) {
        self.sound = (rate, volume);
        if let Some(voice) = &self.voice {
            // SAFETY: plain calls.
            unsafe {
                _ = voice.SetRate(rate.clamp(-10, 10));
                _ = voice.SetVolume(volume.clamp(0, 100) as u16);
            }
        }
    }

    fn tray(&mut self, tip: &str, set: &str) {
        self.tray.show(tip, set);
    }

    fn shortcut(&mut self, number: usize, key: u32) -> bool {
        // SAFETY: plain calls for this thread, which hears of the keys.
        unsafe {
            _ = UnregisterHotKey(None, number as i32);
            RegisterHotKey(None, number as i32, MOD_ALT | MOD_CONTROL, key).is_ok()
        }
    }

    fn choose_file(&self, title: &str) -> Box<dyn FnOnce() -> Option<PathBuf> + Send> {
        let title = title.to_owned();
        Box::new(move || choose(&title).ok().flatten())
    }

    fn speech_model(&self) -> bool {
        crate::parts::speech_model()
    }

    fn reads(&self) -> bool {
        crate::parts::reads()
    }

    fn servers(&self) -> Box<dyn FnOnce() -> Vec<Home> + Send> {
        Box::new(plans::servers)
    }

    fn ask(
        &self,
        provider: &str,
        base: &str,
        ask: Ask,
    ) -> Box<dyn FnOnce() -> Result<Value, String> + Send> {
        let (provider, base) = (provider.to_owned(), base.to_owned());
        Box::new(move || {
            let client = Client::new(&provider, &base, &Once).map_err(|trouble| trouble.text)?;
            match ask {
                Ask::Models => client.models().map(Value::from),
                Ask::Sight { model } => eyesight(&client, &model),
                Ask::Answer { model, text } => {
                    let question = Question {
                        model: &model,
                        instruction: ANSWER,
                        text: &text,
                        ..Question::default()
                    };
                    let answer = client.generate(&question, &mut |_| {});
                    answer.map(|(answer, usage)| json!({"answer": answer, "usage": usage}))
                }
            }
            .map_err(|trouble| trouble.text)
        })
    }

    fn office(&self, ask: Office) -> Box<dyn FnOnce() -> Result<Value, Refused> + Send> {
        Box::new(move || {
            Ok(match ask {
                Office::Link => json!(office::link()?),
                Office::Account(using) => office::account(using.as_deref())?,
                Office::Leave => {
                    office::leave()?;
                    Value::Null
                }
                Office::Subscribe(plan) => json!(office::subscribe(&plan)?),
                Office::TopUp(pack) => json!(office::top_up(&pack)?),
                Office::Cancel => office::cancel()?,
                Office::Redeem(code) => office::redeem(&code)?,
            })
        })
    }

    fn screen(&self) -> Arc<dyn Screen> {
        self.screen.clone()
    }

    fn worker(&mut self, number: u64) -> io::Result<Box<dyn Worker>> {
        let post = self.post.clone();
        let heard = move |told: Told| {
            post.send(Box::new(move |desk| desk.task_told(number, told)));
        };
        let program = std::env::current_exe()?;
        Ok(Box::new(worker::Worker::start(&program, TASK, heard)?))
    }

    fn let_go(&mut self) {
        let_go(&self.screen);
    }

    fn think(&mut self, Thought { worker, event }: Thought) {
        let (post, thinker) = (self.post.clone(), self.thinker.clone());
        let work = move || {
            let (began, id, parts) = (Instant::now(), event["id"].clone(), post.clone());
            let lines = std::sync::atomic::AtomicUsize::new(0);
            let part = move |said: &str| {
                // One more line of the answer is there
                let many = said.matches('\n').count();
                if many > lines.fetch_max(many, std::sync::atomic::Ordering::SeqCst) {
                    let (id, said) = (id.clone(), said.to_owned());
                    parts.send(Box::new(move |desk| desk.part_came(worker, &id, &said)));
                }
            };
            let answer = thinker.answer(&event, Some(Arc::new(part)));
            let took = began.elapsed().as_secs_f64();
            post.send(Box::new(move |desk| {
                desk.answer_came(worker, &event, answer, took);
            }));
        };
        _ = thread::Builder::new().name("think".into()).spawn(work);
    }

    fn thinks(&mut self, set: Set, veil: &Veil) {
        self.thinker.model.choose(set);
        self.thinker.model.hide(veil);
    }

    fn warm(&mut self, agent: bool) {
        if agent {
            self.thinker.agent.warm();
        } else {
            self.thinker.model.warm(Use::Act);
        }
    }

    fn rest(&mut self) {
        let model = self.thinker.model.clone();
        thread::spawn(move || model.tidy());
    }

    fn task_over(&mut self, outcome: &Value) {
        self.thinker.agent.over(outcome);
    }

    fn whereabouts(&self) -> String {
        crate::place::whereabouts()
    }

    fn newest(&self) -> Option<Box<dyn FnOnce() -> Found + Send>> {
        let source = Source::known()?;
        Some(Box::new(move || source.look()))
    }

    fn bring(&self, newest: &Newest) -> Box<dyn FnOnce() -> Result<PathBuf, update::No> + Send> {
        let (source, newest) = (Source::known(), newest.clone());
        Box::new(move || {
            let source = source.ok_or(update::No::Away)?;
            source.bring(&newest, &xenode_home::file("updates"))
        })
    }

    fn install(&mut self, file: &Path, newest: &Newest) -> Result<(), update::No> {
        update::install(file, newest, &xenode_home::beside(), &[])
    }

    // ---- the ear

    fn microphone(&mut self) -> io::Result<Box<dyn Microphone>> {
        if std::env::var_os("XENODE_HARMLESS").is_some() {
            return Err(io::Error::other("no microphone in a trial"));
        }
        let screen = self.screen.clone();
        let open = microphone::Microphone::open(move || screen.loud()).map_err(heard_nothing)?;
        Ok(Box::new(Opened(open, Instant::now())))
    }

    fn ear(&mut self, number: u64, how: &[String]) -> io::Result<Box<dyn Ear>> {
        let post = self.post.clone();
        let heard = move |heard: Heard| {
            post.send(Box::new(move |desk| desk.ear_told(number, heard)));
        };
        let program = std::env::current_exe()?;
        Ok(Box::new(hearing::Process::start(&program, how, heard)?))
    }

    fn signs(&mut self, letters: bool, here: bool) {
        self.signs.show(letters, here);
    }

    fn owned(&mut self) {
        self.signs.owned();
    }

    fn stay_awake(&mut self, on: bool) {
        hearing::stay_awake(on);
    }

    fn prompted(&self) -> bool {
        crate::signin::prompted()
    }

    // ---- passwords

    fn sign_in(&self, win: &Window) -> Box<dyn FnOnce() -> Option<Look> + Send> {
        let (screen, win) = (self.screen.clone(), win.clone());
        Box::new(move || forms::look(&*screen, &win).ok())
    }

    fn written_name(&self, win: &Window) -> Box<dyn FnOnce() -> Option<String> + Send> {
        let (screen, win) = (self.screen.clone(), win.clone());
        Box::new(move || forms::typed(&*screen, &win).ok())
    }

    fn documents(&self) -> PathBuf {
        // SAFETY: Windows gives a text of its own, which is read up to its end and released.
        unsafe {
            let found = SHGetKnownFolderPath(&FOLDERID_Documents, KF_FLAG_DEFAULT, None);
            found.map_or(PathBuf::new(), |name| {
                let folder = name.to_string().unwrap_or_default();
                CoTaskMemFree(Some(name.0.cast()));
                folder.into()
            })
        }
    }

    fn date(&self) -> f64 {
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        since.map_or(0.0, |since| since.as_secs_f64())
    }

    fn dice(&mut self, below: usize) -> usize {
        xenode_secrets::dice(below)
    }
}

/// Is told to the AI in the mode that only answers questions.
const ANSWER: &str = "Answer the user's text question concisely. You have no desktop access. Never claim to have seen, opened, changed or verified anything on the user's PC.";

impl Desk {
    /// The three shortcuts that work everywhere. One that belongs to another program is told in the messages.
    pub fn take_shortcuts(&mut self) {
        let mine = self.s.number_or("talk_key", 32.0) as u32;
        if !self.world.shortcut(1, mine) {
            let other = "JVMGT"
                .chars()
                .map(|one| one as u32)
                .find(|key| *key != mine && self.world.shortcut(1, *key));
            match other {
                Some(key) => {
                    self.s.put("talk_key", key);
                    self.save();
                }
                None => {
                    self.keep_message("The shortcut for the microphone belongs to another program.")
                }
            }
        }
        if !self.world.shortcut(2, 'F' as u32) {
            self.keep_message("Ctrl+Alt+F belongs to another program.");
        }
        if !self.world.shortcut(3, 'X' as u32) {
            // The round button, “stop” and Esc twice still stop everything
            self.keep_message("Ctrl+Alt+X belongs to another program.");
            self.every("shortcut", 30.0, |desk| {
                if desk.world.shortcut(3, 'X' as u32) {
                    desk.calm("shortcut"); // the other program has let go of it
                }
            });
        }
    }
}
