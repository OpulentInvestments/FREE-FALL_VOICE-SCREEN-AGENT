//! Both ways to the microphone on an invented Windows: what is asked of it, and what is made of its sound. No real device is touched.
#![cfg(windows)]

use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    ffi::c_void,
    rc::Rc,
};
use windows::{
    Win32::{
        Foundation::{E_NOTIMPL, HANDLE},
        Media::Audio::{
            AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_E_DEVICE_INVALIDATED, AUDCLNT_SHAREMODE,
            AUDIO_EFFECT, AUDIO_EFFECT_STATE, AUDIO_STREAM_CATEGORY, AudioClientProperties,
            DEVICE_STATE, EDataFlow, ERole,
            Endpoints::{
                IAudioEndpointVolume, IAudioEndpointVolume_Impl, IAudioEndpointVolumeCallback,
            },
            IAudioCaptureClient, IAudioCaptureClient_Impl, IAudioClient_Impl, IAudioClient2,
            IAudioClient2_Impl, IAudioEffectsChangedNotificationClient, IAudioEffectsManager,
            IAudioEffectsManager_Impl, IMMDevice, IMMDevice_Impl, IMMDeviceCollection,
            IMMDeviceEnumerator, IMMDeviceEnumerator_Impl, IMMNotificationClient, WAVEFORMATEX,
            WAVEHDR, WHDR_DONE,
        },
        System::Com::{CLSCTX, CoTaskMemAlloc, STGM, StructuredStorage::PROPVARIANT},
        UI::Shell::PropertiesSystem::IPropertyStore,
    },
    core::{BOOL, GUID, HRESULT, IUnknown, Interface, PCWSTR, PWSTR, Ref, Result, implement},
};
use xenode_sound::{
    Problem,
    microphone::{Kind, Old, Way},
    ways::{Plain, Stream, Waves},
};

/// Takes the sound of the loudspeaker out, and takes noise away.
const ECHO: GUID = GUID::from_u128(0x6f64adbe_8211_11e2_8c70_2c27d7f001fa);
const NOISE: GUID = GUID::from_u128(0x6f64adbf_8211_11e2_8c70_2c27d7f001fa);

#[derive(Default)]
struct Pc {
    /// Everything that is asked of it, in order.
    log: RefCell<Vec<String>>,
    /// Pieces of sound, and whether Windows calls them silent.
    packets: RefCell<VecDeque<(Vec<i16>, bool)>>,
    /// What Windows does with the sound. None: it is too old to say that.
    effects: RefCell<Option<Vec<(GUID, i32)>>>,
    muted: Cell<bool>,
    /// This call fails.
    fails: Cell<&'static str>,
    /// So many of its objects are in use.
    open: Cell<i32>,
}

impl Pc {
    fn note(&self, name: &str, more: impl std::fmt::Display) -> Result<()> {
        self.log.borrow_mut().push(format!("{name}{more}"));
        if self.fails.get() == name {
            return Err(AUDCLNT_E_DEVICE_INVALIDATED.into());
        }
        Ok(())
    }
}

/// One of its objects. It is counted.
struct Of(Rc<Pc>);

impl Of {
    fn new(pc: &Rc<Pc>) -> Of {
        pc.open.set(pc.open.get() + 1);
        Of(pc.clone())
    }
}

impl std::ops::Deref for Of {
    type Target = Rc<Pc>;
    fn deref(&self) -> &Rc<Pc> {
        &self.0
    }
}

impl Drop for Of {
    fn drop(&mut self) {
        self.0.open.set(self.0.open.get() - 1);
    }
}

fn give(object: IUnknown, iid: *const GUID, out: *mut *mut c_void) -> Result<()> {
    // SAFETY: the caller hands over a name and a place for the object.
    unsafe { object.query(iid, out).ok() }
}

#[implement(IMMDeviceEnumerator)]
struct Devices(Of);

impl IMMDeviceEnumerator_Impl for Devices_Impl {
    fn EnumAudioEndpoints(&self, _: EDataFlow, _: DEVICE_STATE) -> Result<IMMDeviceCollection> {
        Err(E_NOTIMPL.into())
    }
    fn GetDefaultAudioEndpoint(&self, flow: EDataFlow, role: ERole) -> Result<IMMDevice> {
        self.0.note("device", format!(" {} {}", flow.0, role.0))?;
        Ok(Device(Of::new(&self.0)).into())
    }
    fn GetDevice(&self, _: &PCWSTR) -> Result<IMMDevice> {
        Err(E_NOTIMPL.into())
    }
    fn RegisterEndpointNotificationCallback(&self, _: Ref<IMMNotificationClient>) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn UnregisterEndpointNotificationCallback(&self, _: Ref<IMMNotificationClient>) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
}

#[implement(IMMDevice)]
struct Device(Of);

impl IMMDevice_Impl for Device_Impl {
    fn Activate(
        &self,
        iid: *const GUID,
        context: CLSCTX,
        _: *const PROPVARIANT,
        out: *mut *mut c_void,
    ) -> Result<()> {
        // SAFETY: the caller hands over a name.
        if unsafe { *iid } == IAudioClient2::IID {
            self.0.note("client", format!(" {}", context.0))?;
            give(Client(Of::new(&self.0)).into(), iid, out)
        } else {
            self.0.note("volume", format!(" {}", context.0))?;
            give(Volume(Of::new(&self.0)).into(), iid, out)
        }
    }
    fn OpenPropertyStore(&self, _: STGM) -> Result<IPropertyStore> {
        Err(E_NOTIMPL.into())
    }
    fn GetId(&self) -> Result<PWSTR> {
        Err(E_NOTIMPL.into())
    }
    fn GetState(&self) -> Result<DEVICE_STATE> {
        Err(E_NOTIMPL.into())
    }
}

#[implement(IAudioClient2)]
struct Client(Of);

impl IAudioClient_Impl for Client_Impl {
    fn Initialize(
        &self,
        mode: AUDCLNT_SHAREMODE,
        flags: u32,
        keeps: i64,
        period: i64,
        form: *const WAVEFORMATEX,
        session: *const GUID,
    ) -> Result<()> {
        // SAFETY: the caller hands over a form. Its numbers are not always at even places, so they are copied.
        let one = unsafe { form.read_unaligned() };
        let numbers = [
            u32::from(one.wFormatTag),
            u32::from(one.nChannels),
            one.nSamplesPerSec,
            one.nAvgBytesPerSec,
            u32::from(one.nBlockAlign),
            u32::from(one.wBitsPerSample),
            u32::from(one.cbSize),
        ];
        let form = format!(
            " {} {flags:x} {keeps} {period} {numbers:?} {}",
            mode.0,
            session.is_null()
        );
        self.0.note("form", form)
    }
    fn GetBufferSize(&self) -> Result<u32> {
        Err(E_NOTIMPL.into())
    }
    fn GetStreamLatency(&self) -> Result<i64> {
        Err(E_NOTIMPL.into())
    }
    fn GetCurrentPadding(&self) -> Result<u32> {
        Err(E_NOTIMPL.into())
    }
    fn IsFormatSupported(
        &self,
        _: AUDCLNT_SHAREMODE,
        _: *const WAVEFORMATEX,
        _: *mut *mut WAVEFORMATEX,
    ) -> HRESULT {
        E_NOTIMPL
    }
    fn GetMixFormat(&self) -> Result<*mut WAVEFORMATEX> {
        Err(E_NOTIMPL.into())
    }
    fn GetDevicePeriod(&self, _: *mut i64, _: *mut i64) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn Start(&self) -> Result<()> {
        self.0.note("start", "")
    }
    fn Stop(&self) -> Result<()> {
        self.0.note("stop", "")
    }
    fn Reset(&self) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn SetEventHandle(&self, _: HANDLE) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn GetService(&self, iid: *const GUID, out: *mut *mut c_void) -> Result<()> {
        // SAFETY: the caller hands over a name.
        if unsafe { *iid } == IAudioCaptureClient::IID {
            self.0.note("taker", "")?;
            return give(Taker(Of::new(&self.0)).into(), iid, out);
        }
        if self.0.effects.borrow().is_none() {
            return Err(E_NOTIMPL.into());
        }
        give(Effects(Of::new(&self.0)).into(), iid, out)
    }
}

impl IAudioClient2_Impl for Client_Impl {
    fn IsOffloadCapable(&self, _: AUDIO_STREAM_CATEGORY) -> Result<BOOL> {
        Err(E_NOTIMPL.into())
    }
    fn SetClientProperties(&self, wanted: *const AudioClientProperties) -> Result<()> {
        // SAFETY: the caller hands them over.
        let one = unsafe { *wanted };
        let (size, offload) = (one.cbSize, one.bIsOffload.0);
        let what = format!(" {size} {offload} {} {}", one.eCategory.0, one.Options.0);
        self.0.note("properties", what)
    }
    fn GetBufferSizeLimits(
        &self,
        _: *const WAVEFORMATEX,
        _: BOOL,
        _: *mut i64,
        _: *mut i64,
    ) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
}

#[implement(IAudioCaptureClient)]
struct Taker(Of);

impl IAudioCaptureClient_Impl for Taker_Impl {
    fn GetBuffer(
        &self,
        data: *mut *mut u8,
        many: *mut u32,
        flags: *mut u32,
        _: *mut u64,
        _: *mut u64,
    ) -> Result<()> {
        self.0.note("get", "")?;
        let packets = self.0.packets.borrow();
        let (sound, silent) = packets.front().ok_or(E_NOTIMPL)?;
        // SAFETY: the caller hands over places for three numbers. The sound stays where it is until it is given back.
        unsafe {
            *data = sound.as_ptr().cast_mut().cast();
            *many = sound.len() as u32;
            *flags = if *silent {
                AUDCLNT_BUFFERFLAGS_SILENT.0 as u32
            } else {
                1
            };
        }
        Ok(())
    }
    fn ReleaseBuffer(&self, many: u32) -> Result<()> {
        let packet = self.0.packets.borrow_mut().pop_front();
        assert_eq!(packet.map(|one| one.0.len()), Some(many as usize));
        self.0.note("give back", "")
    }
    fn GetNextPacketSize(&self) -> Result<u32> {
        self.0.note("next", "")?;
        Ok(self.0.packets.borrow().front().map_or(0, |one| one.0.len()) as u32)
    }
}

#[implement(IAudioEffectsManager)]
struct Effects(Of);

impl IAudioEffectsManager_Impl for Effects_Impl {
    fn RegisterAudioEffectsChangedNotificationCallback(
        &self,
        _: Ref<IAudioEffectsChangedNotificationClient>,
    ) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn UnregisterAudioEffectsChangedNotificationCallback(
        &self,
        _: Ref<IAudioEffectsChangedNotificationClient>,
    ) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn GetAudioEffects(&self, effects: *mut *mut AUDIO_EFFECT, many: *mut u32) -> Result<()> {
        self.0.note("effects", "")?;
        let effects_ = self.0.effects.borrow();
        let all = effects_.as_deref().unwrap_or(&[]);
        // SAFETY: the caller hands over two places, and gives the memory back.
        unsafe {
            let there = CoTaskMemAlloc(size_of::<AUDIO_EFFECT>() * all.len().max(1));
            let there = there.cast::<AUDIO_EFFECT>();
            for (n, (id, state)) in all.iter().enumerate() {
                there.add(n).write(AUDIO_EFFECT {
                    id: *id,
                    canSetState: BOOL(0),
                    state: AUDIO_EFFECT_STATE(*state),
                });
            }
            (*effects, *many) = (there, all.len() as u32);
        }
        Ok(())
    }
    fn SetAudioEffectState(&self, _: &GUID, _: AUDIO_EFFECT_STATE) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
}

#[implement(IAudioEndpointVolume)]
struct Volume(Of);

impl IAudioEndpointVolume_Impl for Volume_Impl {
    fn RegisterControlChangeNotify(&self, _: Ref<IAudioEndpointVolumeCallback>) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn UnregisterControlChangeNotify(&self, _: Ref<IAudioEndpointVolumeCallback>) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn GetChannelCount(&self) -> Result<u32> {
        Err(E_NOTIMPL.into())
    }
    fn SetMasterVolumeLevel(&self, _: f32, _: *const GUID) -> Result<()> {
        panic!("nobody changes the microphone of the user")
    }
    fn SetMasterVolumeLevelScalar(&self, _: f32, _: *const GUID) -> Result<()> {
        panic!("nobody changes the microphone of the user")
    }
    fn GetMasterVolumeLevel(&self) -> Result<f32> {
        Err(E_NOTIMPL.into())
    }
    fn GetMasterVolumeLevelScalar(&self) -> Result<f32> {
        Err(E_NOTIMPL.into())
    }
    fn SetChannelVolumeLevel(&self, _: u32, _: f32, _: *const GUID) -> Result<()> {
        panic!("nobody changes the microphone of the user")
    }
    fn SetChannelVolumeLevelScalar(&self, _: u32, _: f32, _: *const GUID) -> Result<()> {
        panic!("nobody changes the microphone of the user")
    }
    fn GetChannelVolumeLevel(&self, _: u32) -> Result<f32> {
        Err(E_NOTIMPL.into())
    }
    fn GetChannelVolumeLevelScalar(&self, _: u32) -> Result<f32> {
        Err(E_NOTIMPL.into())
    }
    fn SetMute(&self, _: BOOL, _: *const GUID) -> Result<()> {
        panic!("nobody changes the microphone of the user")
    }
    fn GetMute(&self) -> Result<BOOL> {
        self.0.note("muted", "")?;
        Ok(self.0.muted.get().into())
    }
    fn GetVolumeStepInfo(&self, _: *mut u32, _: *mut u32) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn VolumeStepUp(&self, _: *const GUID) -> Result<()> {
        panic!("nobody changes the microphone of the user")
    }
    fn VolumeStepDown(&self, _: *const GUID) -> Result<()> {
        panic!("nobody changes the microphone of the user")
    }
    fn QueryHardwareSupport(&self) -> Result<u32> {
        Err(E_NOTIMPL.into())
    }
    fn GetVolumeRange(&self, _: *mut f32, _: *mut f32, _: *mut f32) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
}

fn open(pc: &Rc<Pc>, kind: Kind) -> std::result::Result<Stream, Problem> {
    Stream::of(&Devices(Of::new(pc)).into(), kind)
}

#[test]
fn it_asks_windows_for_the_same_as_python() {
    let form = "form 0 88000000 20000000 0 [1, 1, 16000, 32000, 2, 16, 0] true";
    for (kind, category) in [(Kind::Ordinary, 0), (Kind::Speech, 9)] {
        let pc = Rc::<Pc>::default();
        *pc.effects.borrow_mut() = Some(vec![(NOISE, 1), (ECHO, 1)]);
        drop(open(&pc, kind).expect("a way"));
        let properties = format!("properties 16 0 {category} 0");
        let mut wanted = vec![
            "device 1 0",
            "client 23",
            "volume 23",
            &properties,
            form,
            "taker",
        ];
        if kind == Kind::Speech {
            wanted.push("effects");
        }
        wanted.extend(["start", "stop"]);
        assert_eq!(*pc.log.borrow(), wanted);
        assert_eq!(pc.open.get(), 0, "everything is given back");
    }
}

#[test]
fn the_cleaned_way_is_there_only_when_windows_takes_the_loudspeaker_out() {
    let all = [
        (Some(vec![(ECHO, 1)]), true),
        (Some(vec![(ECHO, 0)]), false),
        (Some(vec![(NOISE, 1)]), false),
        (Some(vec![]), false),
        (None, false), // a Windows that is older than that
    ];
    for (effects, there) in all {
        let pc = Rc::<Pc>::default();
        *pc.effects.borrow_mut() = effects.clone();
        let way = open(&pc, Kind::Speech);
        assert_eq!(way.is_ok(), there, "{effects:?}");
        match way {
            Ok(way) => drop(way),
            Err(problem) => assert_eq!(problem, Problem::new("no echo cancellation")),
        }
        assert_eq!(pc.open.get(), 0, "everything is given back");
        open(&pc, Kind::Ordinary).expect("the usual way does not need it");
    }
}

#[test]
fn a_device_that_goes_away_is_told() {
    for step in [
        "device",
        "client",
        "volume",
        "properties",
        "form",
        "taker",
        "start",
    ] {
        let pc = Rc::<Pc>::default();
        pc.fails.set(step);
        assert!(open(&pc, Kind::Ordinary).is_err(), "{step}");
        assert_eq!(pc.open.get(), 0, "{step}");
    }
    let pc = Rc::<Pc>::default();
    let mut way = open(&pc, Kind::Ordinary).expect("a way");
    for step in ["next", "get", "give back"] {
        pc.packets.borrow_mut().push_back((vec![1; 4], false));
        pc.fails.set(step);
        assert_eq!(way.read(), Err(Problem::new("audio 0x88890004")), "{step}");
    }
}

#[test]
fn sound_arrives_as_it_was() {
    let pc = Rc::<Pc>::default();
    let mut way = open(&pc, Kind::Ordinary).expect("a way");
    assert_eq!(way.read(), Ok(vec![]));
    let packets = [
        (vec![1, -2, 3], false),
        (vec![7; 4], true),
        (vec![-32768, 32767], false),
    ];
    pc.packets.borrow_mut().extend(packets);
    let wanted: Vec<u8> = [1, -2, 3, 0, 0, 0, 0, -32768, 32767_i16]
        .into_iter()
        .flat_map(i16::to_le_bytes)
        .collect();
    assert_eq!(
        way.read(),
        Ok(wanted),
        "what Windows calls silent is silent"
    );
    assert_eq!(way.read(), Ok(vec![]));
    assert_eq!(way.muted(), Ok(false));
    pc.muted.set(true);
    assert_eq!(way.muted(), Ok(true));
}

// ---- the old way

#[derive(Default)]
struct Old32 {
    log: RefCell<Vec<&'static str>>,
    queue: RefCell<VecDeque<*mut WAVEHDR>>,
    prepared: Cell<usize>,
    fails: Cell<&'static str>,
}

impl Old32 {
    fn note(&self, name: &'static str) -> bool {
        self.log.borrow_mut().push(name);
        self.fails.get() != name
    }
    /// The next buffer gets this sound.
    fn fill(&self, sound: &[u8]) {
        let header = self.queue.borrow_mut().pop_front().expect("a buffer");
        // SAFETY: it is prepared, and has room for so much.
        unsafe {
            assert!(sound.len() <= (*header).dwBufferLength as usize);
            std::ptr::copy_nonoverlapping(sound.as_ptr(), (*header).lpData.0, sound.len());
            (*header).dwBytesRecorded = sound.len() as u32;
            (*header).dwFlags |= WHDR_DONE;
        }
    }
}

struct Winmm(Rc<Old32>);

impl Waves for Winmm {
    fn open(&mut self) -> bool {
        self.0.note("open")
    }
    fn start(&mut self) -> bool {
        self.0.note("start")
    }
    fn reset(&mut self) {
        self.0.note("reset");
        // SAFETY: they are prepared.
        let give = |header: *mut WAVEHDR| unsafe { (*header).dwFlags |= WHDR_DONE };
        self.0.queue.borrow_mut().drain(..).for_each(give);
    }
    fn close(&mut self) {
        self.0.note("close");
    }
    unsafe fn prepare(&mut self, _: *mut WAVEHDR) -> bool {
        self.0.prepared.set(self.0.prepared.get() + 1);
        self.0.note("prepare")
    }
    unsafe fn add(&mut self, header: *mut WAVEHDR) -> bool {
        // SAFETY: the caller hands over a header that nobody fills.
        unsafe { (*header).dwFlags &= !WHDR_DONE };
        self.0.queue.borrow_mut().push_back(header);
        self.0.note("add")
    }
    unsafe fn forget(&mut self, _: *mut WAVEHDR) {
        self.0.prepared.set(self.0.prepared.get() - 1);
    }
}

#[test]
fn how_long_there_was_no_sound_at_all() {
    let old = Rc::<Old32>::default();
    let mut mic = Plain::of(Box::new(Winmm(old.clone()))).expect("the old way");
    assert_eq!(old.queue.borrow().len(), 24);
    let zeros = |mic: &mut Plain, many: usize| {
        for _ in 0..many {
            old.fill(&[0; 3200]);
            assert_eq!(mic.read(false), Ok(vec![0; 3200]));
        }
    };
    zeros(&mut mic, 30);
    assert!((mic.silent() - 3.0).abs() < 1e-9);
    zeros(&mut mic, 80);
    assert!((mic.silent() - 11.0).abs() < 1e-9);
    assert_eq!(mic.read(false), Ok(vec![]));
    assert!(
        (mic.silent() - 11.0).abs() < 1e-9,
        "nothing delivered says nothing"
    );
    old.fill(&[vec![0; 3000], vec![1], vec![0; 199]].concat());
    assert_eq!(mic.read(false).map(|all| all.len()), Ok(3200));
    assert_eq!(mic.silent(), 0.0, "a quiet room is never quite silent");
}

#[test]
fn several_buffers_come_in_their_order_and_are_used_again() {
    let old = Rc::<Old32>::default();
    let mut mic = Plain::of(Box::new(Winmm(old.clone()))).expect("the old way");
    for n in 1..=100_u8 {
        old.fill(&[n; 3200]);
        if n % 9 == 0 {
            let all = mic.read(false).expect("sound");
            let first: Vec<u8> = all.iter().step_by(3200).copied().collect();
            assert_eq!(first, (n - 8..=n).collect::<Vec<u8>>());
        }
    }
    old.fill(&[7; 100]);
    let last = mic.read(true).expect("sound");
    assert_eq!(
        last.len(),
        3200 + 100,
        "the end, also of a buffer that is not full"
    );
    assert_eq!(mic.read(true), Ok(vec![]), "nothing is asked for any more");
    drop(mic);
    assert_eq!(
        (old.prepared.get(), old.log.borrow().last()),
        (0, Some(&"close"))
    );
}

#[test]
fn an_old_way_that_does_not_open_is_told_and_closed() {
    for (step, told) in [
        ("open", "16 kHz microphone unavailable"),
        ("prepare", "waveInPrepareHeader"),
        ("add", "waveInAddBuffer"),
        ("start", "Could not start microphone"),
    ] {
        let old = Rc::<Old32>::default();
        old.fails.set(step);
        let problem = Plain::of(Box::new(Winmm(old.clone()))).err();
        assert_eq!(problem, Some(Problem::new(told)));
        let closed = old.log.borrow().last() == Some(&"close");
        assert_eq!(closed, step != "open", "{step}");
    }
}
