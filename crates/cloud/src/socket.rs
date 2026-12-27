//! A WebSocket for texts and sound, as small as it can be.

use crate::{
    http,
    line::{Line, Scissors},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use sha1::{Digest, Sha1};
use std::{
    io::{self, ErrorKind},
    time::Duration,
};

const LARGEST: usize = 8 * 1024 * 1024;
const TEXT: u8 = 1;
const BYTES: u8 = 2;
const BYE: u8 = 8;
const PING: u8 = 9;
const PONG: u8 = 10;

/// Why there is no open line.
#[derive(Debug)]
pub enum No {
    /// There was no greeting: this address has no such line, or the key does not fit.
    Refused(u16),
    /// The other side has hung up, or it wants a new line.
    Closed,
    Broken(io::Error),
}

impl From<io::Error> for No {
    fn from(error: io::Error) -> No {
        match error.kind() {
            ErrorKind::ConnectionReset
            | ErrorKind::ConnectionAborted
            | ErrorKind::BrokenPipe
            | ErrorKind::InvalidData => No::Closed,
            _ => No::Broken(error),
        }
    }
}

/// Something that has come.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said {
    Text(String),
    Bytes(Vec<u8>),
}

pub struct Socket {
    line: Line,
    /// The first parts of something that comes in several.
    parts: Vec<u8>,
    kind: u8,
}

fn dice<const N: usize>() -> [u8; N] {
    let mut some = [0; N];
    // Without chance there is no safe line at all, so there is nothing better to do than to go on
    _ = getrandom::fill(&mut some);
    some
}

impl Socket {
    /// `host`: with its port, when that is no usual one. `path`: with what is asked for behind it.
    pub fn open(
        host: &str,
        path: &str,
        encrypted: bool,
        headers: &[(&str, &str)],
        wait: Duration,
    ) -> Result<Socket, No> {
        let mut line = Line::connect(host, encrypted, wait).map_err(No::Broken)?;
        let key = STANDARD.encode(dice::<16>());
        let mut all = vec![
            ("Upgrade", "websocket"),
            ("Connection", "Upgrade"),
            ("Sec-WebSocket-Key", &key),
            ("Sec-WebSocket-Version", "13"),
        ];
        all.extend_from_slice(headers);
        http::ask(&mut line, "GET", host, path, &all, None)?;
        let reply = http::answer(&mut line, true)?;
        if reply.status != 101 {
            return Err(No::Refused(reply.status));
        }
        let proof = Sha1::digest(format!("{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11"));
        if reply.header("sec-websocket-accept") != Some(&STANDARD.encode(proof)) {
            return Err(No::Refused(0));
        }
        Ok(Socket {
            line,
            parts: Vec::new(),
            kind: 0,
        })
    }

    pub fn scissors(&self) -> io::Result<Scissors> {
        self.line.scissors()
    }

    pub fn set_wait(&self, wait: Duration) {
        self.line.set_wait(wait);
    }

    fn put(&mut self, kind: u8, data: &[u8]) -> io::Result<()> {
        let mask = dice::<4>();
        let mut all = vec![128 | kind];
        match data.len() {
            size @ 0..126 => all.push(128 | size as u8),
            size @ 126..65536 => {
                all.push(254);
                all.extend((size as u16).to_be_bytes());
            }
            size => {
                all.push(255);
                all.extend((size as u64).to_be_bytes());
            }
        }
        all.extend(mask);
        all.extend(data.iter().enumerate().map(|(n, one)| one ^ mask[n % 4]));
        self.line.send(&all)
    }

    pub fn say(&mut self, text: &str) -> Result<(), No> {
        Ok(self.put(TEXT, text.as_bytes())?)
    }

    pub fn send(&mut self, data: &[u8]) -> Result<(), No> {
        Ok(self.put(BYTES, data)?)
    }

    /// The next piece: its kind, what is in it, and whether it is the last one. Nothing is taken away before all of it is there.
    fn frame(&mut self) -> Result<(u8, Vec<u8>, bool), No> {
        loop {
            let b = &self.line.rest;
            let number = |from: usize, to: usize| {
                b.get(from..to)
                    .map(|some| some.iter().fold(0u64, |sum, one| sum << 8 | *one as u64))
            };
            let found = match b.get(1).map(|one| one & 127) {
                None => None,
                Some(126) => number(2, 4).map(|size| (size, 4)),
                Some(127) => number(2, 10).map(|size| (size, 10)),
                Some(size) => Some((size as u64, 2)),
            };
            if let Some((size, at)) = found {
                if size > LARGEST as u64 {
                    return Err(No::Closed);
                }
                let end = at + size as usize;
                if b.len() >= end {
                    let whole = self.line.take(end);
                    return Ok((whole[0] & 15, whole[at..].to_vec(), whole[0] & 128 != 0));
                }
            }
            self.line.more()?;
        }
    }

    /// The next thing that is said. A time-out comes as `Broken`, and nothing is lost by it.
    pub fn hear(&mut self) -> Result<Said, No> {
        loop {
            let (kind, data, last) = self.frame()?;
            match kind {
                BYE => return Err(No::Closed),
                // It may have hung up right after its last words: they are here already, and must not get lost
                PING => _ = self.put(PONG, &data),
                PONG => {}
                _ => {
                    if kind != 0 {
                        (self.kind, self.parts) = (kind, Vec::new());
                    }
                    self.parts.extend(data);
                    if self.parts.len() > LARGEST {
                        return Err(No::Closed);
                    }
                    if last {
                        let whole = std::mem::take(&mut self.parts);
                        return Ok(if self.kind == BYTES {
                            Said::Bytes(whole)
                        } else {
                            Said::Text(String::from_utf8_lossy(&whole).into_owned())
                        });
                    }
                }
            }
        }
    }

    /// Answer what came while nobody asked. False when the other side has hung up meanwhile.
    pub fn alive(&mut self) -> bool {
        let usual = self.line.wait();
        self.line.set_wait(Duration::ZERO);
        let alive = loop {
            match self.frame() {
                Ok((BYE, ..)) => break false,
                Ok((PING, data, _)) => {
                    self.line.set_wait(usual);
                    if self.put(PONG, &data).is_err() {
                        break false;
                    }
                    self.line.set_wait(Duration::ZERO);
                }
                Ok(_) => {}
                Err(No::Broken(error)) if error.kind() == ErrorKind::TimedOut => break true, // that was all
                Err(_) => break false,
            }
        };
        self.line.set_wait(usual);
        alive
    }

    /// Whether the other side is still there. After the PC has slept, or in another network, a line can be dead without a sign.
    pub fn answers(&mut self, wait: Duration) -> bool {
        let (usual, mark) = (self.line.wait(), dice::<4>());
        self.line.set_wait(wait);
        let there = self.put(PING, &mark).is_ok()
            && loop {
                match self.frame() {
                    Ok((PONG, data, _)) if data == mark => break true,
                    Ok((BYE, ..)) | Err(_) => break false,
                    Ok((PING, data, _)) => _ = self.put(PONG, &data),
                    Ok(_) => {}
                }
            };
        self.line.set_wait(usual);
        there
    }

    pub fn close(mut self) {
        self.line.set_wait(Duration::from_millis(500));
        _ = self.put(BYE, &1000u16.to_be_bytes());
    }
}
