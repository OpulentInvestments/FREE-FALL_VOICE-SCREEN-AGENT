//! Phrases for tests, made by the voice of Windows. They go into memory, never to a loudspeaker.
#![allow(dead_code)]

use windows::{
    Win32::{
        Media::Speech::{
            ISpObjectTokenCategory, ISpStream, ISpVoice, SPCAT_VOICES, SPF_DEFAULT,
            SpObjectTokenCategory, SpStream, SpVoice,
        },
        System::Com::{
            CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, STREAM_SEEK_CUR,
            STREAM_SEEK_SET,
        },
        UI::Shell::SHCreateMemStream,
    },
    core::{HSTRING, PCWSTR},
};
use xenode_sound::sapi::{FORM, WAVE};

/// 16 kHz, 16 bits, one channel. `voice`: "David" or "Zira". `rate`: -10 to 10. None: this Windows does not have that voice.
pub fn say(voice: &str, rate: i32, text: &str) -> Option<Vec<u8>> {
    // SAFETY: plain calls for this thread. What they give counts its own uses, and the voice writes into our stream only.
    unsafe {
        _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let all: ISpObjectTokenCategory =
            CoCreateInstance(&SpObjectTokenCategory, None, CLSCTX_ALL).ok()?;
        all.SetId(SPCAT_VOICES, false).ok()?;
        let wanted = HSTRING::from(format!("Name=Microsoft {voice} Desktop"));
        let token = all.EnumTokens(&wanted, PCWSTR::null()).ok()?.Item(0).ok()?;
        let base = SHCreateMemStream(None)?;
        let stream: ISpStream = CoCreateInstance(&SpStream, None, CLSCTX_ALL).ok()?;
        stream.SetBaseStream(&base, &WAVE, &FORM).ok()?;
        let mouth: ISpVoice = CoCreateInstance(&SpVoice, None, CLSCTX_ALL).ok()?;
        mouth.SetOutput(&stream, false).ok()?;
        mouth.SetVoice(&token).ok()?;
        mouth.SetRate(rate).ok()?;
        mouth
            .Speak(&HSTRING::from(text), SPF_DEFAULT.0 as u32, None)
            .ok()?;
        let mut size = 0;
        base.Seek(0, STREAM_SEEK_CUR, Some(&mut size)).ok()?;
        base.Seek(0, STREAM_SEEK_SET, None).ok()?;
        let (mut out, mut read) = (vec![0; size as usize], 0);
        base.Read(out.as_mut_ptr().cast(), size as u32, Some(&mut read))
            .ok()
            .ok()?;
        out.truncate(read as usize);
        Some(out)
    }
}
