//! The ear process as the desk really starts it: a program of its own, sound through its standard input, one line for everything that it tells. The
//! ear in here is an invented one, and so is the sound: no microphone is opened.

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    if std::env::args().nth(1).as_deref() == Some(xenode_desk::hearing::EAR) {
        return real::listen();
    }
    real::test();
}

#[cfg(windows)]
mod real {
    use serde_json::json;
    use std::{
        io::{Read, stdin},
        sync::mpsc::{Receiver, channel},
        time::{Duration, Instant},
    };
    use windows::{
        Win32::{
            Foundation::{CloseHandle, WAIT_OBJECT_0},
            System::Threading::{
                OpenEventW, OpenProcess, PROCESS_SYNCHRONIZE, SYNCHRONIZATION_SYNCHRONIZE,
                WaitForSingleObject,
            },
        },
        core::HSTRING,
    };
    use xenode_desk::{
        ear::KEEP,
        hearing::{Process, Signs},
        listener::sign,
        world::{Ear, Heard},
    };

    /// Samples that make the invented ear do something else than listen.
    const DIES: i16 = 1111;
    const HANGS: i16 = 2222;
    const LOOKS: i16 = 3333;

    // ---- the invented ear

    fn up(name: &str) -> bool {
        // SAFETY: plain calls, and the handle is closed again.
        unsafe {
            let Ok(event) = OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, false, &HSTRING::from(name))
            else {
                return false;
            };
            let up = WaitForSingleObject(event, 0) == WAIT_OBJECT_0;
            _ = CloseHandle(event);
            up
        }
    }

    pub fn listen() {
        let how: Vec<String> = std::env::args().skip(2).collect();
        let named = |name: &str| {
            let n = how.iter().position(|one| one == name);
            n.map_or("", |n| how[n + 1].as_str())
        };
        println!("{}", json!({"event": "ready", "how": how}));
        println!("nonsense");
        let (mut frame, mut many) = ([0; 3200], 0);
        while stdin().read_exact(&mut frame).is_ok() {
            many += 1;
            match i16::from_le_bytes([frame[0], frame[1]]) {
                DIES => std::process::exit(3),
                HANGS => std::thread::sleep(Duration::from_secs(60)),
                LOOKS => println!(
                    "{}",
                    json!({"event": "signs", "asked": up(named("--asked")), "here": up(named("--here")), "own": up(named("--own"))})
                ),
                level => println!(
                    "{}",
                    json!({"event": "heard", "frames": many, "level": level})
                ),
            }
        }
    }

    // ---- the test

    fn frame(level: i16) -> Vec<u8> {
        level.to_le_bytes().repeat(1600)
    }

    struct Test {
        ear: Process,
        told: Receiver<Heard>,
    }

    impl Test {
        fn new() -> Test {
            let how: Vec<String> = [
                "77",
                "--asked",
                &sign("letters"),
                "--here",
                &sign("here"),
                "--own",
                &sign("own"),
                "--called",
                "Ada",
            ]
            .map(str::to_owned)
            .to_vec();
            let (tell, told) = channel();
            let program = std::env::current_exe().expect("a program");
            let ear = Process::start(&program, &how, move |heard| _ = tell.send(heard));
            let test = Test {
                ear: ear.expect("an ear"),
                told,
            };
            let first = test.next();
            assert_eq!(first, Heard::Event(json!({"event": "ready", "how": how})));
            assert_eq!(test.next(), Heard::Garbled);
            test
        }

        fn next(&self) -> Heard {
            let told = self.told.recv_timeout(Duration::from_secs(20));
            told.expect("something from the ear")
        }

        fn hears(&self, level: i16) -> Heard {
            assert!(self.ear.hear(frame(level)));
            self.next()
        }
    }

    fn lives(pid: u32) -> bool {
        // SAFETY: plain calls, and the handle is closed again.
        unsafe {
            let Ok(process) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else {
                return false;
            };
            let over = WaitForSingleObject(process, 5000) == WAIT_OBJECT_0;
            _ = CloseHandle(process);
            !over
        }
    }

    pub fn test() {
        let test = Test::new();
        let heard = |frames: i32, level: i16| {
            Heard::Event(json!({"event": "heard", "frames": frames, "level": level}))
        };
        assert_eq!(test.hears(5), heard(1, 5));
        // The microphone does not always give a whole frame at once
        let whole = [frame(6), frame(7)].concat();
        for some in whole.chunks(1000) {
            assert!(test.ear.hear(some.to_vec()));
        }
        assert_eq!((test.next(), test.next()), (heard(2, 6), heard(3, 7)));
        println!("ok: sound goes in, and lines come out");

        let signs = Signs::new().expect("signs");
        let seen = |letters: bool, here: bool, own: bool| {
            let told = json!({"event": "signs", "asked": letters, "here": here, "own": own});
            assert_eq!(test.hears(LOOKS), Heard::Event(told));
        };
        seen(false, false, false);
        signs.show(true, true);
        seen(true, true, false);
        signs.show(false, true);
        signs.owned();
        seen(false, true, true);
        seen(false, true, false); // that one it sees only once
        signs.show(false, false);
        seen(false, false, false);
        println!("ok: signs are there at once");

        let pid = test.ear.pid;
        test.ear.kill();
        assert_eq!(test.next(), Heard::Ended);
        assert!(!lives(pid));
        println!("ok: it is ended");

        let test = Test::new();
        assert!(test.ear.hear(frame(DIES)));
        assert_eq!(test.next(), Heard::Ended);
        println!("ok: one that dies is noticed");

        let test = Test::new();
        assert!(test.ear.hear(frame(HANGS)));
        let (began, mut given, mut longest) = (Instant::now(), 0, Duration::ZERO);
        loop {
            let since = Instant::now();
            let takes = test.ear.hear(frame(1));
            longest = longest.max(since.elapsed());
            if !takes {
                break;
            }
            given += 3200;
            assert!(given < 3 * KEEP, "nobody notices that it hangs");
        }
        assert!(given > KEEP);
        println!(
            "ok: one that hangs is noticed after {given} bytes, and holds nobody up: {longest:?} for one frame at most, {:?} for all",
            began.elapsed()
        );

        let pid = test.ear.pid;
        drop(test);
        assert!(!lives(pid));
        println!("ok: nobody is left behind");
    }
}
