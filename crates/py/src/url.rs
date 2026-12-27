//! `urllib.parse`, as far as the app uses it.

use crate::text::{Kind, Str, decimal, normal};

const ALWAYS_SAFE: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_.-~";

/// `quote(text, safe)`
pub fn quote(text: &str, safe: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for &b in text.as_bytes() {
        let c = b as char;
        if b < 128 && (ALWAYS_SAFE.contains(c) || safe.contains(c)) {
            out.push(c);
        } else {
            out += &format!("%{b:02X}");
        }
    }
    out
}

/// `quote_plus(text)`
pub fn quote_plus(text: &str) -> String {
    quote(text, " ").replace(' ', "+")
}

/// `unquote(text)`: what is no letter afterwards becomes `�`.
pub fn unquote(text: &str) -> String {
    let bytes = text.as_bytes();
    let (mut out, mut run, mut at) = (String::new(), vec![], 0);
    let flush = |run: &mut Vec<u8>, out: &mut String| {
        out.push_str(&String::from_utf8_lossy(run));
        run.clear();
    };
    while at < bytes.len() {
        let hex = bytes
            .get(at + 1..at + 3)
            .and_then(|h| std::str::from_utf8(h).ok())
            .filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()));
        if let (b'%', Some(hex)) = (bytes[at], hex) {
            run.push(u8::from_str_radix(hex, 16).unwrap_or(b'?'));
            at += 3;
            continue;
        }
        flush(&mut run, &mut out);
        let c = text[at..].chars().next().unwrap_or(' ');
        out.push(c);
        at += c.len_utf8();
    }
    flush(&mut run, &mut out);
    out
}

/// `unquote_plus(text)`
pub fn unquote_plus(text: &str) -> String {
    unquote(&text.replace('+', " "))
}

/// `urlencode(pairs)`
pub fn urlencode<K: AsRef<str>, V: AsRef<str>>(pairs: &[(K, V)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| format!("{}={}", quote_plus(k.as_ref()), quote_plus(v.as_ref())))
        .collect::<Vec<_>>()
        .join("&")
}

/// `parse_qsl(query, keep_blank_values=blank)`
pub fn parse_qsl(query: &str, blank: bool) -> Vec<(String, String)> {
    query
        .split('&')
        .filter(|part| !part.is_empty())
        .filter_map(|part| match part.split_once('=') {
            Some((name, value)) if blank || !value.is_empty() => {
                Some((unquote_plus(name), unquote_plus(value)))
            }
            None if blank => Some((unquote_plus(part), String::new())),
            _ => None,
        })
        .collect()
}

/// `parse_qs(query)`, in the order of the names. What is empty is left out.
pub fn parse_qs(query: &str) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = vec![];
    for (name, value) in parse_qsl(query, false) {
        match out.iter_mut().find(|(k, _)| *k == name) {
            Some((_, all)) => all.push(value),
            None => out.push((name, vec![value])),
        }
    }
    out
}

/// The parts of an address: `urlsplit(url)`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Url {
    pub scheme: String,
    pub netloc: String,
    pub path: String,
    pub query: String,
    pub fragment: String,
}

impl Url {
    /// None where Python raises a ValueError.
    pub fn split(url: &str) -> Option<Url> {
        let url = url
            .trim_start_matches(|c: char| c <= ' ')
            .replace(['\t', '\r', '\n'], "");
        let mut rest = url.as_str();
        let mut out = Url::default();
        if let Some(at) = rest.find(':').filter(|&at| at > 0) {
            let head = &rest[..at];
            if rest.starts_with(|c: char| c.is_ascii_alphabetic())
                && head
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
            {
                out.scheme = head.to_ascii_lowercase();
                rest = &rest[at + 1..];
            }
        }
        if let Some(more) = rest.strip_prefix("//") {
            let end = more.find(['/', '?', '#']).unwrap_or(more.len());
            out.netloc = more[..end].into();
            rest = &more[end..];
            if out.netloc.contains('[') != out.netloc.contains(']') {
                return None;
            }
            if out.netloc.contains('[') && !bracketed(&out.netloc) {
                return None;
            }
        }
        if let Some((path, fragment)) = rest.split_once('#') {
            out.fragment = fragment.into();
            rest = path;
        }
        if let Some((path, query)) = rest.split_once('?') {
            out.query = query.into();
            rest = path;
        }
        out.path = rest.into();
        if !out.netloc.is_ascii() {
            let plain = out.netloc.replace(['@', ':', '#', '?'], "");
            let normal = normal::nfkc(&plain);
            if normal != plain && normal.contains(['/', '?', '#', '@', ':']) {
                return None;
            }
        }
        Some(out)
    }

    fn after_user(&self) -> &str {
        self.netloc.rpartition("@").2
    }

    /// `hostname`: in small letters, without the port. "" for None.
    pub fn hostname(&self) -> String {
        let info = self.after_user();
        let host = match info.split_once('[') {
            Some((_, inner)) => inner.split_once(']').map_or(inner, |(host, _)| host),
            None => info.split_once(':').map_or(info, |(host, _)| host),
        };
        match host.split_once('%') {
            Some((host, zone)) => format!("{}%{zone}", host.low()),
            None => host.low(),
        }
    }

    /// `port`: Err where Python raises a ValueError.
    pub fn port(&self) -> Result<Option<u16>, String> {
        let info = self.after_user();
        let port = match info.split_once(']') {
            Some((_, tail)) => tail.split_once(':').map(|(_, port)| port),
            None => info.split_once(':').map(|(_, port)| port),
        };
        let Some(port) = port.filter(|port| !port.is_empty()) else {
            return Ok(None);
        };
        let number = port
            .parse::<u16>()
            .ok()
            .filter(|_| port.is_ascii() && port.is_digit());
        number.map(Some).ok_or_else(|| format!("no port: {port}"))
    }

    pub fn has_user(&self) -> bool {
        self.netloc
            .rsplit_once('@')
            .is_some_and(|(user, _)| !user.is_empty() && user != ":")
    }

    /// `urlunsplit`
    pub fn join(&self) -> String {
        let mut out = String::new();
        if !self.scheme.is_empty() {
            out += &format!("{}:", self.scheme);
        }
        if !self.netloc.is_empty() {
            out += &format!("//{}", self.netloc);
            if !self.path.is_empty() && !self.path.starts_with('/') {
                out.push('/');
            }
        }
        out += &self.path;
        if !self.query.is_empty() {
            out += &format!("?{}", self.query);
        }
        if !self.fragment.is_empty() {
            out += &format!("#{}", self.fragment);
        }
        out
    }
}

/// Whether an address in brackets is one of IPv6, or of a version to come.
fn bracketed(netloc: &str) -> bool {
    let info = netloc.rpartition("@").2;
    let Some((before, inner)) = info.split_once('[') else {
        return false;
    };
    let Some((host, after)) = inner.split_once(']') else {
        return false;
    };
    if !before.is_empty() || !after.is_empty() && !after.starts_with(':') {
        return false;
    }
    if host.starts_with('v') {
        return crate::re!(r"v[a-fA-F0-9]+\..+").is(host);
    }
    host.split('%')
        .next()
        .is_some_and(|host| host.parse::<std::net::Ipv6Addr>().is_ok())
}

/// `int(text)` for a text of digits, of any script.
pub fn int(text: &str) -> Option<i64> {
    text.chars()
        .try_fold(0i64, |n, c| {
            n.checked_mul(10)?.checked_add(decimal(c)? as i64)
        })
        .filter(|_| !text.is_empty())
}
