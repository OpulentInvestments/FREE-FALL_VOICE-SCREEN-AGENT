//! The sound of this PC: how loud it is, whether it makes one right now, and what plays. All of it without touching mouse or keyboard.

use crate::world::Playing;
use std::time::{Duration, Instant};
use windows::{
    Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session,
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    },
    Win32::{
        Media::Audio::{
            Endpoints::{IAudioEndpointVolume, IAudioMeterInformation},
            IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia, eRender,
        },
        System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx},
    },
    core::{Interface, RuntimeType},
};
use windows_future::{AsyncStatus, IAsyncOperation};
use xenode_py::Str;

/// Ask the loudspeaker for one of the things that it can do.
fn speaker<T: Interface>() -> windows::core::Result<T> {
    // SAFETY: plain calls for this thread. Everything that they give counts its own uses.
    unsafe {
        _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        all.GetDefaultAudioEndpoint(eRender, eMultimedia)?
            .Activate(CLSCTX_ALL, None)
    }
}

/// This PC makes a sound right now: a song or a film. Its voices are not those of the user. It takes about a millisecond.
pub fn loud() -> bool {
    // SAFETY: a plain question.
    speaker::<IAudioMeterInformation>()
        .and_then(|one| unsafe { one.GetPeakValue() })
        .is_ok_and(|peak| peak > 0.004)
}

/// "up", "down", "mute", "unmute" or a number. Gives what the user should hear about it.
pub fn volume(change: &str) -> Result<String, String> {
    let quiet = ["mute", "unmute"].contains(&change);
    let set = || -> windows::core::Result<(f32, bool)> {
        let one = speaker::<IAudioEndpointVolume>()?;
        // SAFETY: plain calls.
        unsafe {
            let level = one.GetMasterVolumeLevelScalar()?;
            if quiet {
                one.SetMute(change == "mute", std::ptr::null())?;
            } else {
                let goal = match change {
                    "up" => level + 0.1,
                    "down" => level - 0.1,
                    number => number.parse().unwrap_or(0) as f32 / 100.0,
                };
                one.SetMasterVolumeLevelScalar(goal.clamp(0.0, 1.0), std::ptr::null())?;
                if change != "down" {
                    one.SetMute(false, std::ptr::null())?;
                }
            }
            Ok((one.GetMasterVolumeLevelScalar()?, one.GetMute()?.as_bool()))
        }
    };
    let (level, mute) = set().map_err(|_| "No sound device".to_owned())?;
    if quiet && mute != (change == "mute") {
        return Err("The sound did not change".into());
    }
    Ok(if mute {
        "Sound off.".into()
    } else {
        format!(
            "Volume {} percent.",
            (level as f64 * 100.0).round_ties_even()
        )
    })
}

// ---- what plays

/// Seconds that Windows has for an answer.
const ANSWER: Duration = Duration::from_millis(1200);

fn waited<T: RuntimeType + 'static>(operation: IAsyncOperation<T>) -> Result<T, String> {
    let end = Instant::now() + ANSWER;
    loop {
        match operation.Status() {
            Ok(AsyncStatus::Started) if Instant::now() < end => {
                std::thread::sleep(Duration::from_millis(2));
            }
            Ok(AsyncStatus::Started) => return Err("Windows does not answer about media".into()),
            Ok(AsyncStatus::Completed) => {
                return operation.GetResults().map_err(|_| unable());
            }
            _ => return Err(unable()),
        }
    }
}

fn unable() -> String {
    "Windows could not tell about media".into()
}

fn manager() -> Result<Manager, String> {
    // SAFETY: a plain call for this thread. It says so when the thread has another kind already, and that is fine too.
    unsafe { _ = CoInitializeEx(None, COINIT_MULTITHREADED) };
    let asked = Manager::RequestAsync()
        .map_err(|_| "This Windows cannot tell what is playing".to_owned())?;
    waited(asked)
}

fn told(session: &Session) -> Result<Playing, String> {
    let state = session
        .GetPlaybackInfo()
        .and_then(|info| info.PlaybackStatus())
        .map_err(|_| unable())?;
    let about = waited(session.TryGetMediaPropertiesAsync().map_err(|_| unable())?)?;
    let text = |one: windows::core::Result<windows::core::HSTRING>| {
        one.map(|text| text.to_string_lossy()).unwrap_or_default()
    };
    Ok(Playing {
        source: text(session.SourceAppUserModelId()),
        state: match state {
            Status::Closed => "Closed",
            Status::Opened => "Opened",
            Status::Changing => "Changing",
            Status::Stopped => "Stopped",
            Status::Playing => "Playing",
            Status::Paused => "Paused",
            _ => "",
        }
        .into(),
        title: text(about.Title()),
        artist: text(about.Artist()),
    })
}

/// Every player that Windows knows, the current one first. It takes a few milliseconds.
pub fn playing() -> Result<Vec<Playing>, String> {
    let all = manager()?.GetSessions().map_err(|_| unable())?;
    // One that has just ended is left out
    Ok(all.into_iter().filter_map(|one| told(&one).ok()).collect())
}

/// What plays, as one says it.
pub fn now_playing(all: &[Playing]) -> String {
    let known = |one: &&Playing| {
        !one.title.bare().is_empty() && ["Playing", "Paused"].contains(&&*one.state)
    };
    let mut known = all.iter().filter(known);
    let first = known.clone().next();
    let Some(one) = known.find(|one| one.state == "Playing").or(first) else {
        return "Nothing is playing.".into();
    };
    let by = match one.artist.bare() {
        "" => String::new(),
        artist => format!(" by {artist}"),
    };
    format!("{}{by} is {}.", one.title.bare(), one.state.low())
}

/// "pause", "play", "next" or "previous" in the app that plays now, whichever it is, and see that it happened.
pub fn player(action: &str) -> Result<String, String> {
    let session = manager()?
        .GetCurrentSession()
        .map_err(|_| "Nothing is playing.".to_owned())?;
    let before = told(&session)?.title;
    let (asked, goal, done) = match action {
        "play" => (session.TryPlayAsync(), "Playing", "Playing."),
        "pause" => (session.TryPauseAsync(), "Paused", "Paused."),
        "next" => (session.TrySkipNextAsync(), "", "Next one."),
        _ => (session.TrySkipPreviousAsync(), "", "Previous one."),
    };
    let end = Instant::now() + Duration::from_millis(1600);
    if waited(asked.map_err(|_| unable())?)? {
        while Instant::now() < end {
            let now = told(&session)?;
            if if goal.is_empty() {
                now.title != before
            } else {
                now.state == goal
            } {
                return Ok(done.into());
            }
            std::thread::sleep(Duration::from_millis(30));
        }
    }
    Err("The player did not react.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(title: &str, artist: &str, state: &str) -> Playing {
        Playing {
            title: title.into(),
            artist: artist.into(),
            state: state.into(),
            ..Playing::default()
        }
    }

    #[test]
    fn what_plays_comes_before_what_is_paused() {
        let all = [
            one("A film", "", "Paused"),
            one("Blue Song", " Some Band ", "Playing"),
        ];
        assert_eq!(now_playing(&all), "Blue Song by Some Band is playing.");
        assert_eq!(now_playing(&all[..1]), "A film is paused.");
        assert_eq!(
            now_playing(&[one(" ", "x", "Playing")]),
            "Nothing is playing."
        );
    }
}
