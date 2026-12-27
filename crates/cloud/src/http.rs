//! As much of HTTP as is needed: one question and one answer over a line, which can be used again afterwards.

use crate::line::Line;
use std::io::{self, ErrorKind};

/// Lines of a head, and all of it.
const HEAD: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Body {
    /// So many bytes are left.
    Whole(u64),
    /// In pieces: so much is left of this one.
    Pieces(u64),
    /// Until the other side hangs up.
    Open,
    Over,
}

pub struct Reply {
    pub status: u16,
    headers: Vec<(String, String)>,
    body: Body,
    /// What was read of the body and not taken yet.
    text: Vec<u8>,
    /// The line cannot be used again.
    pub closes: bool,
}

/// A line of a head. A value never begins a line of its own.
fn named(name: &str, value: &str) -> String {
    let value: String = value.chars().filter(|one| !one.is_control()).collect();
    format!("{name}: {value}\r\n")
}

/// The greeting of a line that stays open.
pub fn greet(line: &mut Line, host: &str, path: &str, headers: &[(&str, &str)]) -> io::Result<()> {
    let mut text = format!("GET {path} HTTP/1.1\r\nHost: {host}\r\n");
    for (name, value) in headers {
        text += &named(name, value);
    }
    line.send((text + "\r\n").as_bytes())
}

pub fn ask(
    line: &mut Line,
    how: &str,
    host: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: Option<&[u8]>,
) -> io::Result<()> {
    let mut text =
        format!("{how} {path} HTTP/1.1\r\nHost: {host}\r\nAccept-Encoding: identity\r\n");
    for (name, value) in headers {
        text += &named(name, value);
    }
    if let Some(body) = body {
        text += &format!("Content-Length: {}\r\n", body.len());
    }
    text += "\r\n";
    let mut all = text.into_bytes();
    all.extend_from_slice(body.unwrap_or_default());
    line.send(&all)
}

pub fn answer(line: &mut Line, head_only: bool) -> io::Result<Reply> {
    let wrong = || io::Error::from(ErrorKind::InvalidData);
    loop {
        let first = String::from_utf8_lossy(&line.line(HEAD)?).into_owned();
        let status = first
            .strip_prefix("HTTP/1.")
            .and_then(|rest| rest.get(2..5)?.parse::<u16>().ok())
            .ok_or_else(wrong)?;
        let old = first.starts_with("HTTP/1.0");
        let (mut headers, mut size) = (Vec::new(), 0);
        loop {
            let one = line.line(HEAD)?;
            if one.is_empty() {
                break;
            }
            size += one.len();
            if size > HEAD {
                return Err(wrong());
            }
            let one = String::from_utf8_lossy(&one).into_owned();
            if let Some((name, value)) = one.split_once(':') {
                headers.push((name.trim().to_lowercase(), value.trim().to_owned()));
            }
        }
        if status / 100 == 1 && status != 101 {
            continue; // “go on”: the answer itself follows
        }
        let mut reply = Reply {
            status,
            headers,
            body: Body::Over,
            text: Vec::new(),
            closes: false,
        };
        let says = |name: &str, what: &str| {
            reply
                .header(name)
                .is_some_and(|one| one.to_lowercase().contains(what))
        };
        let closes = says("connection", "close") || old && !says("connection", "keep-alive");
        let body = if head_only || matches!(status, 101 | 204 | 304) {
            Body::Over
        } else if says("transfer-encoding", "chunked") {
            Body::Pieces(0)
        } else if let Some(size) = reply.header("content-length") {
            match size.parse().map_err(|_| wrong())? {
                0 => Body::Over,
                size => Body::Whole(size),
            }
        } else {
            Body::Open
        };
        reply.closes = closes || body == Body::Open;
        reply.body = body;
        return Ok(reply);
    }
}

impl Reply {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|one| one.0 == name)
            .map(|one| one.1.as_str())
    }

    /// Whether all of it was read.
    pub fn over(&self) -> bool {
        self.body == Body::Over && self.text.is_empty()
    }

    /// Read some more of the body. False when there is none.
    fn more(&mut self, line: &mut Line) -> io::Result<bool> {
        if self.body == Body::Pieces(0) {
            let size = String::from_utf8_lossy(&line.line(1024)?).into_owned();
            let size = size.split(';').next().unwrap_or("").trim();
            let size = u64::from_str_radix(size, 16)
                .map_err(|_| io::Error::from(ErrorKind::InvalidData))?;
            if size == 0 {
                while !line.line(HEAD)?.is_empty() {}
                self.body = Body::Over;
                return Ok(false);
            }
            self.body = Body::Pieces(size);
        }
        let left = match self.body {
            Body::Over => return Ok(false),
            Body::Whole(left) | Body::Pieces(left) => left,
            Body::Open => u64::MAX,
        };
        if line.rest.is_empty() {
            match line.more() {
                Err(error)
                    if error.kind() == ErrorKind::ConnectionReset && self.body == Body::Open =>
                {
                    self.body = Body::Over;
                    return Ok(false);
                }
                other => other?,
            }
        }
        let many = (line.rest.len() as u64).min(left);
        self.text.extend(line.take(many as usize));
        self.body = match self.body {
            Body::Whole(left) if left == many => Body::Over,
            Body::Whole(left) => Body::Whole(left - many),
            Body::Pieces(left) => {
                if left == many {
                    line.line(16)?; // the end of the line behind each piece
                }
                Body::Pieces(left - many)
            }
            other => other,
        };
        Ok(true)
    }

    /// All of it, or an error when it is more than this.
    pub fn read(&mut self, line: &mut Line, most: usize) -> io::Result<Vec<u8>> {
        while self.text.len() <= most && self.more(line)? {}
        if self.text.len() > most {
            return Err(ErrorKind::FileTooLarge.into());
        }
        Ok(std::mem::take(&mut self.text))
    }

    /// As much of it as there is by now. None at its end.
    pub fn some(&mut self, line: &mut Line) -> io::Result<Option<Vec<u8>>> {
        while self.text.is_empty() {
            if !self.more(line)? {
                return Ok(None);
            }
        }
        Ok(Some(std::mem::take(&mut self.text)))
    }

    /// One line of it, as it comes. None at its end.
    pub fn line(&mut self, line: &mut Line, most: usize) -> io::Result<Option<Vec<u8>>> {
        let mut from = 0;
        loop {
            if let Some(at) = self.text[from..].iter().position(|one| *one == b'\n') {
                let after = self.text.split_off(from + at + 1);
                let mut one = std::mem::replace(&mut self.text, after);
                while matches!(one.last(), Some(b'\n' | b'\r')) {
                    one.pop();
                }
                return Ok(Some(one));
            }
            from = self.text.len();
            if from > most {
                return Err(ErrorKind::FileTooLarge.into());
            }
            if !self.more(line)? {
                return Ok((!self.text.is_empty()).then(|| std::mem::take(&mut self.text)));
            }
        }
    }
}
