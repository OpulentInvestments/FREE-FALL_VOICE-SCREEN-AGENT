//! An open line on which one thread listens while another one speaks. It asks now and then whether the other side is still there.

use std::{
    io::ErrorKind,
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};
use xenode_cloud::{
    exchange::agent,
    line::{Scissors, Watch},
    socket::{No, Said, Socket},
};
use xenode_py::url::Url;

/// So long nobody looks up when nothing comes.
const NAP: Duration = Duration::from_millis(200);
/// So long something may take to get out.
const OUT: Duration = Duration::from_secs(5);
/// From one “are you there” to the next.
const EVERY: Duration = Duration::from_secs(20);

/// Something to say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    Text(String),
    Bytes(Vec<u8>),
}

/// The last “are you there”: when it was asked, and what the answer has to repeat as long as that has not come.
struct Beat {
    at: Instant,
    waits: Option<[u8; 4]>,
}

pub struct Wire {
    socket: Mutex<Socket>,
    watch: Watch,
    scissors: Scissors,
    beat: Mutex<Beat>,
    /// So long the answer to “are you there” may take.
    patience: Duration,
}

/// Where a line leads to, and what is said about whoever opens it.
pub struct Way<'a> {
    /// `wss://example.com/hear`
    pub url: &'a str,
    /// Straight to this address, when it is known.
    pub address: Option<&'a str>,
    pub key: (&'a str, String),
    /// So long opening it may take.
    pub wait: Duration,
    pub patience: Duration,
}

fn own<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Wire {
    pub fn open(way: Way) -> Result<Wire, No> {
        let url = Url::split(way.url).unwrap_or_default();
        let path = match url.query.as_str() {
            "" => url.path.clone(),
            query => format!("{}?{query}", url.path),
        };
        let agent = agent();
        let headers = [(way.key.0, way.key.1.as_str()), ("User-Agent", &agent)];
        let safe = matches!(url.scheme.as_str(), "wss" | "https");
        let socket = Socket::open_at(way.address, &url.netloc, &path, safe, &headers, way.wait)?;
        Ok(Wire {
            watch: socket.watch()?,
            scissors: socket.scissors()?,
            socket: Mutex::new(socket),
            beat: Mutex::new(Beat {
                at: Instant::now(),
                waits: None,
            }),
            patience: way.patience,
        })
    }

    /// The next thing that is said. `wait`: at most so long.
    pub fn hear(&self, wait: Option<Duration>) -> Result<Said, No> {
        let end = wait.map(|wait| Instant::now() + wait);
        loop {
            {
                let mut socket = own(&self.socket);
                socket.set_wait(Duration::ZERO);
                match socket.hear() {
                    Err(No::Broken(error)) if error.kind() == ErrorKind::TimedOut => {}
                    other => return other,
                }
                self.keep_alive(&mut socket)?;
            }
            let left = end.map_or(NAP, |end| end.saturating_duration_since(Instant::now()));
            if left.is_zero() {
                return Err(No::Broken(ErrorKind::TimedOut.into()));
            }
            self.watch.comes(left.min(NAP))?;
        }
    }

    fn keep_alive(&self, socket: &mut Socket) -> Result<(), No> {
        let mut beat = own(&self.beat);
        if beat.waits.is_some_and(|mark| socket.pong() == mark) {
            beat.waits = None;
        }
        let gone = beat.at.elapsed();
        if beat.waits.is_some() {
            return if gone > self.patience {
                Err(No::Closed)
            } else {
                Ok(())
            };
        }
        if gone >= EVERY {
            socket.set_wait(OUT);
            beat.waits = Some(socket.ping()?);
            beat.at = Instant::now();
        }
        Ok(())
    }

    pub fn say(&self, message: &Message) -> Result<(), No> {
        let mut socket = own(&self.socket);
        socket.set_wait(OUT);
        match message {
            Message::Text(text) => socket.say(text),
            Message::Bytes(data) => socket.send(data),
        }
    }

    /// The number with which the other side has hung up, 0 when it said none.
    pub fn farewell(&self) -> u16 {
        own(&self.socket).farewell()
    }

    /// Hang up. Whoever listens hears that at once.
    pub fn close(&self) {
        {
            let mut socket = own(&self.socket);
            socket.set_wait(Duration::from_millis(500));
            _ = socket.bye();
        }
        self.scissors.cut();
    }
}
