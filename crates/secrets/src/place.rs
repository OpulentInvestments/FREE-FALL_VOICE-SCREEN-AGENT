//! Where something belongs: the origin of a page, and who owns it.

use windows::{
    Win32::System::Com::{CreateUri, Uri_CREATE_ALLOW_RELATIVE},
    core::HSTRING,
};
use xenode_py::{Str, re, url::Url};

/// “https://host[:port]” of an address as the page's own document names it, or "" when a secret may not go there.
///
/// Encrypted pages, and pages of this PC itself. Exactly one spelling, so that comparing is comparing texts.
pub fn origin(address: &str) -> String {
    let Some((url, port)) = Url::split(address).and_then(|url| {
        let port = url.port().ok()?;
        Some((url, port))
    }) else {
        return String::new();
    };
    let host = url.hostname();
    let local =
        matches!(host.as_str(), "localhost" | "127.0.0.1" | "::1") || host.ends_with(".localhost");
    if url.scheme != "https" && !(url.scheme == "http" && local) {
        return String::new();
    }
    if url.netloc.contains('@') || !re!(r"[a-z0-9]([a-z0-9.-]*[a-z0-9])?|::1").is(&host) {
        return String::new(); // the document names hosts in plain letters (xn--…). Anything else did not come from it
    }
    let host = if host.contains(':') {
        format!("[{host}]")
    } else {
        host
    };
    let usual = if url.scheme == "https" { 443 } else { 80 };
    match port.filter(|port| *port != 0 && *port != usual) {
        Some(port) => format!("{}://{host}:{port}", url.scheme),
        None => format!("{}://{host}", url.scheme),
    }
}

/// The part of a host name that somebody can register, as Windows knows it, or "".
pub fn domain(address: &str) -> String {
    if origin(address).is_empty() {
        return String::new();
    }
    // SAFETY: the text lives until the call is over.
    let found = unsafe { CreateUri(&HSTRING::from(address), Uri_CREATE_ALLOW_RELATIVE, None) };
    // SAFETY: a plain question to an object that is there.
    let name = found.and_then(|uri| unsafe { uri.GetDomain() });
    name.map(|name| name.to_string().bare().to_owned())
        .unwrap_or_default()
}
