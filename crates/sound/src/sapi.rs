//! The recogniser that is part of Windows (SAPI 5), told by rules what to listen for. It gets its sound from memory, never from a microphone.

use crate::Problem;
use std::time::{Duration, Instant};
use windows::{
    Win32::{
        Globalization::LCIDToLocaleName,
        Media::{
            Audio::WAVEFORMATEX,
            Speech::{
                ISpObjectToken, ISpObjectTokenCategory, ISpRecoContext, ISpRecoGrammar,
                ISpRecoResult, ISpRecognizer, ISpStream, SPCAT_RECOGNIZERS, SPEI_END_SR_STREAM,
                SPEI_FALSE_RECOGNITION, SPEI_RECOGNITION, SPEI_RESERVED1, SPEI_RESERVED2,
                SPET_LPARAM_IS_OBJECT, SPEVENT, SPEVENTENUM, SPLO_STATIC, SPPROP_ADAPTATION_ON,
                SPPROP_COMPLEX_RESPONSE_SPEED, SPPROP_RESPONSE_SPEED, SPRS_ACTIVE, SPRST_ACTIVE,
                SPRST_INACTIVE, SpInprocRecognizer, SpObjectTokenCategory, SpStream,
            },
        },
        System::Com::{
            CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
        },
        UI::Shell::SHCreateMemStream,
    },
    core::{GUID, HSTRING, Interface, PCWSTR, w},
};

/// SPDFID_WaveFormatEx: what follows is a description of the sound.
pub const WAVE: GUID = GUID::from_u128(0xc31adbae_527f_4ff5_a230_f62bb61ff70c);

/// 16 kHz, one channel, 16 bits.
pub const FORM: WAVEFORMATEX = WAVEFORMATEX {
    wFormatTag: 1,
    nChannels: 1,
    nSamplesPerSec: 16000,
    nAvgBytesPerSec: 32000,
    nBlockAlign: 2,
    wBitsPerSample: 16,
    cbSize: 0,
};

/// Something that was heard.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub text: String,
    /// How sure it is of the whole, from 0 to 1, and of each word.
    pub sure: f32,
    pub words: Vec<(String, f32)>,
}

pub struct Ear {
    recognizer: ISpRecognizer,
    context: ISpRecoContext,
    /// They are listened for as long as they are here.
    _grammars: Vec<ISpRecoGrammar>,
}

/// The recogniser for English: the one for India when it is there, else the first. And the name of its language.
fn english() -> windows::core::Result<Option<(ISpObjectToken, String)>> {
    let mut found: Vec<(u32, ISpObjectToken)> = vec![];
    // SAFETY: plain calls. What they give counts its own uses, and texts are given back.
    unsafe {
        let all: ISpObjectTokenCategory =
            CoCreateInstance(&SpObjectTokenCategory, None, CLSCTX_ALL)?;
        all.SetId(SPCAT_RECOGNIZERS, false)?;
        let all = all.EnumTokens(PCWSTR::null(), PCWSTR::null())?;
        let mut many = 0;
        all.GetCount(&mut many)?;
        for n in 0..many {
            let one = all.Item(n)?;
            let Ok(text) = one
                .OpenKey(w!("Attributes"))
                .and_then(|about| about.GetStringValue(w!("Language")))
            else {
                continue;
            };
            let first = text.to_string().unwrap_or_default();
            CoTaskMemFree(Some(text.0.cast()));
            let first = first.split(';').next().unwrap_or("");
            let language = u32::from_str_radix(first, 16).unwrap_or(0);
            if language & 0x3ff == 9 {
                found.push((language, one));
            }
        }
        found.sort_by_key(|one| one.0 != 0x4009);
        Ok(found.into_iter().next().map(|(language, one)| {
            let mut name = [0; 85];
            let size = LCIDToLocaleName(language, Some(&mut name), 0).max(1) as usize;
            (one, String::from_utf16_lossy(&name[..size - 1]))
        }))
    }
}

const fn interest(all: &[SPEVENTENUM]) -> u64 {
    let mut out = 1 << SPEI_RESERVED1.0 | 1 << SPEI_RESERVED2.0;
    let mut n = 0;
    while n < all.len() {
        out |= 1 << all[n].0;
        n += 1;
    }
    out
}

impl Ear {
    /// None: this Windows has no recogniser for English. `rules`: what to listen for.
    pub fn new(rules: &[String]) -> Result<Option<Ear>, Problem> {
        // SAFETY: plain calls for this thread. What they give counts its own uses, and every text lives until its call is over.
        unsafe {
            _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let Some((token, language)) = english()? else {
                return Ok(None);
            };
            let recognizer: ISpRecognizer =
                CoCreateInstance(&SpInprocRecognizer, None, CLSCTX_ALL)?;
            recognizer.SetRecognizer(&token)?;
            let context = recognizer.CreateRecoContext()?;
            recognizer.SetPropertyNum(SPPROP_RESPONSE_SPEED, 1500)?;
            recognizer.SetPropertyNum(SPPROP_COMPLEX_RESPONSE_SPEED, 1500)?;
            recognizer.SetPropertyNum(w!("CFGConfidenceRejectionThreshold"), 0)?;
            // It would take every sentence for a call, and learn that
            recognizer.SetPropertyNum(SPPROP_ADAPTATION_ON, 0)?;
            let events =
                const { interest(&[SPEI_RECOGNITION, SPEI_FALSE_RECOGNITION, SPEI_END_SR_STREAM]) };
            context.SetInterest(events, events)?;
            context.SetNotifyWin32Event()?;
            let mut grammars = vec![];
            for (n, rule) in rules.iter().enumerate() {
                let grammar = context.CreateGrammar(n as u64 + 1)?;
                let text = format!(
                    "<grammar version=\"1.0\" xml:lang=\"{language}\" root=\"r\" xmlns=\"http://www.w3.org/2001/06/grammar\"><rule id=\"r\" scope=\"public\">{rule}</rule></grammar>"
                );
                let file =
                    std::env::temp_dir().join(format!("xenode-{}-{n}.grxml", std::process::id()));
                std::fs::write(&file, text).map_err(|why| Problem(why.to_string()))?;
                let done = grammar.LoadCmdFromFile(&HSTRING::from(file.as_path()), SPLO_STATIC);
                _ = std::fs::remove_file(&file);
                done?;
                grammar.SetRuleState(PCWSTR::null(), std::ptr::null_mut(), SPRS_ACTIVE)?;
                grammars.push(grammar);
            }
            Ok(Some(Ear {
                recognizer,
                context,
                _grammars: grammars,
            }))
        }
    }

    /// Everything that is heard in this sound. It gives up after `most`.
    pub fn hear(&self, pcm: &[u8], most: Duration) -> Result<Vec<Found>, Problem> {
        let late = Instant::now() + most;
        let mut all = vec![];
        // SAFETY: as above. The recogniser reads the copy of the sound that the stream has made.
        unsafe {
            let base =
                SHCreateMemStream(Some(pcm)).ok_or(Problem::new("no memory for the sound"))?;
            let stream: ISpStream = CoCreateInstance(&SpStream, None, CLSCTX_ALL)?;
            stream.SetBaseStream(&base, &WAVE, &FORM)?;
            self.recognizer.SetInput(&stream, false)?;
            self.recognizer.SetRecoState(SPRST_ACTIVE)?;
            'sound: loop {
                let left = late.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    break;
                }
                self.context.WaitForNotifyEvent(left.as_millis() as u32)?;
                loop {
                    let (mut event, mut many) = (SPEVENT::default(), 0);
                    self.context.GetEvents(1, &mut event, &mut many)?;
                    if many == 0 {
                        break;
                    }
                    let result = result(&event);
                    let kind = SPEVENTENUM(event._bitfield & 0xffff);
                    if kind == SPEI_END_SR_STREAM {
                        break 'sound;
                    }
                    if let Some(result) = result.filter(|_| kind == SPEI_RECOGNITION) {
                        all.push(found(&result)?);
                    }
                }
            }
            self.recognizer.SetRecoState(SPRST_INACTIVE)?;
            self.recognizer.SetInput(None, false)?;
        }
        Ok(all)
    }
}

/// What came with an event. It is ours from now on.
unsafe fn result(event: &SPEVENT) -> Option<ISpRecoResult> {
    if event._bitfield >> 16 != SPET_LPARAM_IS_OBJECT.0 || event.lParam.0 == 0 {
        return None;
    }
    // SAFETY: Windows says that it is an object, and has counted us as one of its users.
    let object = unsafe { windows::core::IUnknown::from_raw(event.lParam.0 as *mut _) };
    object.cast().ok()
}

unsafe fn found(result: &ISpRecoResult) -> Result<Found, Problem> {
    // SAFETY: Windows gives one block of memory with everything in it. It is given back at the end.
    unsafe {
        let phrase = result.GetPhrase()?;
        let about = &(*phrase).Base;
        let many = about.Rule.ulCountOfElements as usize;
        let mut words = vec![];
        for n in 0..if about.pElements.is_null() { 0 } else { many } {
            let one = &*about.pElements.add(n);
            words.push((
                one.pszDisplayText.to_string().unwrap_or_default(),
                one.SREngineConfidence,
            ));
        }
        let sure = about.Rule.SREngineConfidence;
        CoTaskMemFree(Some(phrase.cast()));
        let mut text = windows::core::PWSTR::null();
        result.GetText(u32::MAX, u32::MAX, true, &mut text, None)?;
        let all = if text.is_null() {
            String::new()
        } else {
            text.to_string().unwrap_or_default()
        };
        CoTaskMemFree(Some(text.0.cast()));
        Ok(Found {
            text: all,
            sure,
            words,
        })
    }
}
