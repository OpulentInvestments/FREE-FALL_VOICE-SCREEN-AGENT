//! A file from a server, piece by piece. Whoever asks for it checks what has come: here it is only seen to that it is not too much, that nobody
//! waits for ever, and that the way is encrypted from its beginning to its end.

use crate::{exchange::agent, http, line::Line};
use std::{
    io::{self, ErrorKind},
    time::Duration,
};
use xenode_py::url::Url;

/// Seconds for each step of the way.
const WAIT: Duration = Duration::from_secs(15);
/// A server may say so many times that the file lies somewhere else.
const MOVES: usize = 5;

/// Whether nobody on the way can read or change what comes from there. Without encryption that is only true on this PC.
pub fn safe(address: &str) -> bool {
    Url::split(address).is_some_and(|url| {
        let host = url.hostname();
        let here = matches!(host.as_str(), "localhost" | "127.0.0.1" | "::1");
        !host.is_empty()
            && !url.has_user()
            && url.port().is_ok_and(|port| port != Some(0))
            && (url.scheme == "https" || url.scheme == "http" && here)
    })
}

/// The address of something that is named beside another one: “b.exe” beside “https://example.com/a/new.json”.
pub fn beside(address: &str, name: &str) -> Option<String> {
    if Url::split(name).is_some_and(|url| !url.scheme.is_empty()) {
        return Some(name.to_owned());
    }
    let mut url = Url::split(address)?;
    (url.query, url.fragment) = (String::new(), String::new());
    if name.starts_with("//") {
        return None;
    }
    if let Some(name) = name.strip_prefix('/') {
        url.path = format!("/{name}");
    } else {
        let folder = url.path.rfind('/').map_or("", |at| &url.path[..at]);
        url.path = format!("{folder}/{name}");
    }
    Some(url.join())
}

/// Give everything that lies at this address to `take`. An error when that is more than `most` bytes.
pub fn fetch(
    address: &str,
    most: u64,
    take: &mut dyn FnMut(&[u8]) -> io::Result<()>,
) -> io::Result<()> {
    let mut address = address.to_owned();
    for _ in 0..=MOVES {
        if !safe(&address) {
            return Err(ErrorKind::PermissionDenied.into());
        }
        let url = Url::split(&address).ok_or(ErrorKind::InvalidInput)?;
        let mut line = Line::connect(&url.netloc, url.scheme == "https", WAIT)?;
        let mut path = if url.path.is_empty() {
            "/".to_owned()
        } else {
            url.path.replace(' ', "%20")
        };
        if !url.query.is_empty() {
            path += &format!("?{}", url.query);
        }
        let agent = agent();
        let headers = [
            ("Accept", "*/*"),
            ("User-Agent", agent.as_str()),
            ("Connection", "close"),
        ];
        http::ask(&mut line, "GET", &url.netloc, &path, &headers, None)?;
        let mut reply = http::answer(&mut line, false)?;
        if matches!(reply.status, 301 | 302 | 303 | 307 | 308) {
            let to = reply.header("location").ok_or(ErrorKind::InvalidData)?;
            address = beside(&address, to).ok_or(ErrorKind::InvalidData)?;
            continue;
        }
        if reply.status != 200 {
            return Err(ErrorKind::NotFound.into());
        }
        let mut size = 0;
        while let Some(piece) = reply.some(&mut line)? {
            size += piece.len() as u64;
            if size > most {
                return Err(ErrorKind::FileTooLarge.into());
            }
            take(&piece)?;
        }
        return Ok(());
    }
    Err(ErrorKind::InvalidData.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_safe_way_will_do() {
        for good in [
            "https://example.com/new.json",
            "http://127.0.0.1:8080/new.json",
            "http://localhost/x",
        ] {
            assert!(safe(good), "{good}");
        }
        for bad in [
            "http://example.com/new.json",
            "http://192.168.0.7/new.json",
            "https://somebody@example.com/x",
            "file:///new.json",
            "https:///x",
            "example.com",
            "",
        ] {
            assert!(!safe(bad), "{bad}");
        }
    }

    #[test]
    fn a_name_lies_beside_an_address() {
        let of = |name: &str| beside("https://example.com/a/new.json?x=1#y", name);
        assert_eq!(
            of("b c.exe").as_deref(),
            Some("https://example.com/a/b c.exe")
        );
        assert_eq!(of("/b.exe").as_deref(), Some("https://example.com/b.exe"));
        assert_eq!(
            of("https://other.example/b.exe").as_deref(),
            Some("https://other.example/b.exe")
        );
        assert_eq!(of("//other.example/b.exe"), None);
        assert_eq!(
            beside("https://example.com", "b.exe").as_deref(),
            Some("https://example.com/b.exe")
        );
    }
}
