//! Signs by their Unicode names: `\N{BULLET}`.

/// The sign with this name. Windows knows them all.
#[cfg(windows)]
pub fn named(name: &str) -> Option<char> {
    use windows::{
        Win32::Globalization::{
            U_CHAR_NAME_ALIAS, U_UNICODE_CHAR_NAME, U_ZERO_ERROR, u_charFromName,
        },
        core::PCSTR,
    };
    let text = std::ffi::CString::new(name.to_ascii_uppercase()).ok()?;
    for kind in [U_UNICODE_CHAR_NAME, U_CHAR_NAME_ALIAS] {
        let mut problem = U_ZERO_ERROR;
        // SAFETY: the name ends with a zero and lives until the call is over, and Windows writes one number.
        let found = unsafe { u_charFromName(kind, PCSTR(text.as_ptr().cast()), &mut problem) };
        if problem == U_ZERO_ERROR {
            return char::from_u32(found as u32);
        }
    }
    None
}

#[cfg(not(windows))]
pub fn named(_: &str) -> Option<char> {
    None
}
