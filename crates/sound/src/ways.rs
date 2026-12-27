//! The two ways to the microphone, as Windows gives them. Nothing in here decides anything.

use crate::{
    Problem,
    microphone::{Kind, Old, RATE, Way},
};
use std::collections::VecDeque;
use windows::{
    Win32::{
        Media::Audio::{
            AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
            AUDCLNT_STREAMOPTIONS_NONE, AUDIO_EFFECT, AUDIO_EFFECT_STATE, AudioCategory_Other,
            AudioCategory_Speech, AudioClientProperties, CALLBACK_NULL,
            Endpoints::IAudioEndpointVolume, HWAVEIN, IAudioCaptureClient, IAudioClient2,
            IAudioEffectsManager, IMMDeviceEnumerator, MMDeviceEnumerator, WAVE_MAPPER,
            WAVEFORMATEX, WAVEHDR, WHDR_DONE, eCapture, eConsole, waveInAddBuffer, waveInClose,
            waveInOpen, waveInPrepareHeader, waveInReset, waveInStart, waveInUnprepareHeader,
        },
        System::Com::{
            CLSCTX_ALL, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance,
            CoInitializeEx, CoTaskMemFree,
        },
    },
    core::{BOOL, GUID, PSTR},
};

/// Windows takes the sound of the loudspeaker out (AUDIO_EFFECT_TYPE_ACOUSTIC_ECHO_CANCELLATION).
const ECHO: GUID = GUID::from_u128(0x6f64adbe_8211_11e2_8c70_2c27d7f001fa);
/// Windows keeps two seconds, counted in units of 100 ns.
const KEEPS: i64 = 20_000_000;

/// 16 kHz, one channel, 16 bits.
const FORM: WAVEFORMATEX = WAVEFORMATEX {
    wFormatTag: 1,
    nChannels: 1,
    nSamplesPerSec: RATE as u32,
    nAvgBytesPerSec: 2 * RATE as u32,
    nBlockAlign: 2,
    wBitsPerSample: 16,
    cbSize: 0,
};

/// One way to the microphone that Windows calls the usual one.
pub struct Stream {
    client: IAudioClient2,
    taker: IAudioCaptureClient,
    volume: IAudioEndpointVolume,
}

impl Stream {
    pub fn open(kind: Kind) -> Result<Stream, Problem> {
        // SAFETY: plain calls for this thread. The window has done the first one already, then it changes nothing.
        let devices: IMMDeviceEnumerator = unsafe {
            _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER)?
        };
        Stream::of(&devices, kind)
    }

    /// The same with these devices.
    pub fn of(devices: &IMMDeviceEnumerator, kind: Kind) -> Result<Stream, Problem> {
        let category = match kind {
            Kind::Ordinary => AudioCategory_Other,
            Kind::Speech => AudioCategory_Speech,
        };
        let wanted = AudioClientProperties {
            cbSize: size_of::<AudioClientProperties>() as u32,
            bIsOffload: BOOL(0),
            eCategory: category,
            Options: AUDCLNT_STREAMOPTIONS_NONE,
        };
        // SAFETY: everything that is handed over lives until its call is over, and what they give counts its own uses.
        unsafe {
            let device = devices.GetDefaultAudioEndpoint(eCapture, eConsole)?;
            let client: IAudioClient2 = device.Activate(CLSCTX_ALL, None)?;
            let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
            client.SetClientProperties(&wanted)?;
            // Windows converts
            let how = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, how, KEEPS, 0, &FORM, None)?;
            let taker: IAudioCaptureClient = client.GetService()?;
            if kind == Kind::Speech && !cleans(&client) {
                return Err(Problem::new("no echo cancellation"));
            }
            client.Start()?;
            Ok(Stream {
                client,
                taker,
                volume,
            })
        }
    }
}

/// Whether Windows takes the sound of the loudspeaker out here. A Windows that is older than that says no.
fn cleans(client: &IAudioClient2) -> bool {
    let (mut some, mut many) = (std::ptr::null_mut::<AUDIO_EFFECT>(), 0);
    // SAFETY: Windows gives `many` effects in memory that we have to give back.
    unsafe {
        let Ok(manager) = client.GetService::<IAudioEffectsManager>() else {
            return false;
        };
        let there = manager.GetAudioEffects(&mut some, &mut many).is_ok()
            && !some.is_null()
            && std::slice::from_raw_parts(some, many as usize)
                .iter()
                .any(|one| one.id == ECHO && one.state != AUDIO_EFFECT_STATE(0));
        if !some.is_null() {
            CoTaskMemFree(Some(some.cast()));
        }
        there
    }
}

impl Way for Stream {
    fn read(&mut self) -> Result<Vec<u8>, Problem> {
        let mut out = vec![];
        loop {
            // SAFETY: Windows lends `size` samples until they are given back, and they are copied before that.
            unsafe {
                if self.taker.GetNextPacketSize()? == 0 {
                    return Ok(out);
                }
                let (mut data, mut size, mut flags) = (std::ptr::null_mut(), 0, 0);
                self.taker
                    .GetBuffer(&mut data, &mut size, &mut flags, None, None)?;
                let bytes = 2 * size as usize;
                if data.is_null() || flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
                    out.resize(out.len() + bytes, 0);
                } else {
                    out.extend_from_slice(std::slice::from_raw_parts(data, bytes));
                }
                self.taker.ReleaseBuffer(size)?;
            }
        }
    }

    fn muted(&mut self) -> Result<bool, Problem> {
        // SAFETY: a plain question.
        Ok(unsafe { self.volume.GetMute() }?.as_bool())
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        // SAFETY: a plain call.
        _ = unsafe { self.client.Stop() };
    }
}

/// Buffers for the old way, and the size of one: 100 ms.
const BUFFERS: usize = 24;
const SIZE: usize = 3200;

/// The part of Windows that knows the old way. A test has one of its own.
pub trait Waves {
    /// Whether the microphone could be opened.
    fn open(&mut self) -> bool;
    fn start(&mut self) -> bool;
    /// Everything that is on its way counts as finished.
    fn reset(&mut self);
    fn close(&mut self);

    /// # Safety
    ///
    /// The header and the buffer in it stay where they are until `forget`.
    unsafe fn prepare(&mut self, header: *mut WAVEHDR) -> bool;

    /// Fill this one next.
    ///
    /// # Safety
    ///
    /// The header is prepared, and it is not being filled.
    unsafe fn add(&mut self, header: *mut WAVEHDR) -> bool;

    /// # Safety
    ///
    /// The header is there, and nothing is filled any more.
    unsafe fn forget(&mut self, header: *mut WAVEHDR);
}

/// winmm.dll
#[derive(Default)]
pub struct Winmm(HWAVEIN);

const HEADER: u32 = size_of::<WAVEHDR>() as u32;

impl Waves for Winmm {
    fn open(&mut self) -> bool {
        let (at, how) = (Some(&raw mut self.0), CALLBACK_NULL);
        // SAFETY: the form lives until the call is over, and the handle is written into our own field.
        unsafe { waveInOpen(at, WAVE_MAPPER, &FORM, None, None, how) == 0 }
    }
    fn start(&mut self) -> bool {
        // SAFETY: the handle is open.
        unsafe { waveInStart(self.0) == 0 }
    }
    fn reset(&mut self) {
        // SAFETY: the handle is open.
        unsafe { waveInReset(self.0) };
    }
    fn close(&mut self) {
        // SAFETY: the handle is open, and nobody uses it after this.
        unsafe { waveInClose(self.0) };
    }
    unsafe fn prepare(&mut self, header: *mut WAVEHDR) -> bool {
        // SAFETY: the caller promises it.
        unsafe { waveInPrepareHeader(self.0, header, HEADER) == 0 }
    }
    unsafe fn add(&mut self, header: *mut WAVEHDR) -> bool {
        // SAFETY: the caller promises it.
        unsafe { waveInAddBuffer(self.0, header, HEADER) == 0 }
    }
    unsafe fn forget(&mut self, header: *mut WAVEHDR) {
        // SAFETY: the caller promises it.
        unsafe { waveInUnprepareHeader(self.0, header, HEADER) };
    }
}

/// A header and its buffer. Windows writes into both while we look on, so they are only touched through these pointers.
struct Piece {
    header: *mut WAVEHDR,
    buffer: *mut [u8; SIZE],
}

impl Piece {
    fn new() -> Piece {
        let buffer = Box::into_raw(Box::new([0; SIZE]));
        let header = Box::into_raw(Box::new(WAVEHDR {
            lpData: PSTR(buffer.cast()),
            dwBufferLength: SIZE as u32,
            ..WAVEHDR::default()
        }));
        Piece { header, buffer }
    }

    /// What has been written into it. None: it is still being filled.
    fn full(&self) -> Option<Vec<u8>> {
        // SAFETY: both were made in `new` and are there as long as this piece. Windows is done with them when it says so.
        unsafe {
            if (&raw const (*self.header).dwFlags).read_volatile() & WHDR_DONE == 0 {
                return None;
            }
            let size = (*self.header).dwBytesRecorded.min(SIZE as u32) as usize;
            Some(std::slice::from_raw_parts(self.buffer.cast::<u8>(), size).to_vec())
        }
    }
}

impl Drop for Piece {
    fn drop(&mut self) {
        // SAFETY: both were made in `new`, and Windows has forgotten them by now.
        unsafe {
            drop(Box::from_raw(self.header));
            drop(Box::from_raw(self.buffer));
        }
    }
}

/// The old way to the microphone, which every Windows knows. Asking on the thread of the window keeps all of its buffers in one place.
pub struct Plain {
    api: Box<dyn Waves>,
    pieces: Vec<Piece>,
    /// Which of them are being filled, in this order.
    queue: VecDeque<usize>,
    silent: f64,
}

impl Plain {
    pub fn open() -> Result<Plain, Problem> {
        Plain::of(Box::new(Winmm::default()))
    }

    /// The same with another Windows.
    pub fn of(mut api: Box<dyn Waves>) -> Result<Plain, Problem> {
        if !api.open() {
            return Err(Problem::new("16 kHz microphone unavailable"));
        }
        // From here on everything is closed again when something fails
        let mut plain = Plain {
            api,
            pieces: vec![],
            queue: VecDeque::new(),
            silent: 0.0,
        };
        for n in 0..BUFFERS {
            let piece = Piece::new();
            // SAFETY: the piece stays in this list until everything is over.
            if !unsafe { plain.api.prepare(piece.header) } {
                return Err(Problem::new("waveInPrepareHeader"));
            }
            plain.pieces.push(piece);
            plain.enqueue(n)?;
        }
        if !plain.api.start() {
            return Err(Problem::new("Could not start microphone"));
        }
        Ok(plain)
    }

    fn enqueue(&mut self, n: usize) -> Result<(), Problem> {
        let header = self.pieces[n].header;
        // SAFETY: it is prepared, and it is not in the queue now, so nobody writes into it.
        let added = unsafe {
            (*header).dwBytesRecorded = 0;
            self.api.add(header)
        };
        if !added {
            return Err(Problem::new("waveInAddBuffer"));
        }
        self.queue.push_back(n);
        Ok(())
    }
}

impl Old for Plain {
    fn read(&mut self, last: bool) -> Result<Vec<u8>, Problem> {
        if last {
            self.api.reset();
        }
        let mut data = vec![];
        while let Some(&n) = self.queue.front()
            && let Some(some) = self.pieces[n].full()
        {
            self.queue.pop_front();
            data.extend(some);
            if !last {
                self.enqueue(n)?;
            }
        }
        if data.iter().any(|one| *one != 0) {
            self.silent = 0.0;
        } else {
            self.silent += data.len() as f64 / 32000.0; // nothing delivered says nothing
        }
        Ok(data)
    }

    fn silent(&self) -> f64 {
        self.silent
    }
}

impl Drop for Plain {
    fn drop(&mut self) {
        self.api.reset();
        for piece in &self.pieces {
            // SAFETY: it was prepared, and after the reset nothing is filled any more.
            unsafe { self.api.forget(piece.header) };
        }
        self.api.close();
    }
}
