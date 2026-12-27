//! The bars of a browser: its tabs, and the address of the page.

use crate::{
    Seen,
    tree::{self, DESCRIPTION, Entry, SELECTED, VALUE, Walk},
};
use xenode_mind::{rows::Rect, window::Window};
use xenode_py::{Str, re};

/// One tab, as the browser tells it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tab {
    pub title: String,
    pub rect: Rect,
    pub active: bool,
    /// The website in it: "mail.example.com". "" when nobody says.
    pub host: String,
}

impl Tab {
    /// The title without what Edge adds to it.
    pub fn label(&self) -> &str {
        label(&self.title)
    }
}

pub fn label(title: &str) -> &str {
    re!(" - Memory usage", "i").split(title)[0]
}

/// The website in the description of a tab: “web.whatsapp.com”. "" when there is none.
pub fn host_in(text: &str) -> String {
    let text = text.bare().low();
    re!(r"(?:https?://)?(?:www\.)?((?:[\w-]+\.)+[a-z]{2,}|localhost)(?![\w.-])")
        .matches(&text)
        .map_or(String::new(), |m| m[1].to_owned())
}

/// Only what lies around the page.
const BARS: Walk = Walk {
    seconds: 1.25,
    documents: true,
    frame_only: true,
};

fn is_tab(one: &Entry) -> bool {
    one.role == "AXTab" && one.layer.is_empty() && one.enabled
}

/// The tabs of a browser, from left to right. The browser tells the website of every tab, also of one in the background.
pub fn tabs(win: &Window) -> Seen<Vec<Tab>> {
    let mut all = Vec::new();
    tree::inspect(win, BARS, &mut |one, el| {
        if is_tab(one) {
            all.push(Tab {
                title: one.title.clone(),
                rect: one.rect,
                active: tree::flag(el, SELECTED, false)? == Some(true),
                host: host_in(&tree::words(el, DESCRIPTION, false)?),
            });
        }
        Ok(false)
    })?;
    Ok(all)
}

/// Bring a tab to the front. Its place has to be the same still, and its title, or `by_host` its website: the title may have changed since.
pub fn choose_tab(
    win: &Window,
    tab: &Tab,
    by_host: bool,
    guard: &mut dyn FnMut() -> bool,
) -> Seen<bool> {
    let mut chosen = false;
    tree::inspect(win, BARS, &mut |one, el| {
        if !is_tab(one) || one.rect != tab.rect {
            return Ok(false);
        }
        let same = if by_host {
            host_in(&tree::words(el, DESCRIPTION, false)?) == tab.host
                && (!tab.host.is_empty() || one.title == tab.title)
        } else {
            label(&one.title) == tab.label()
        };
        chosen = same && guard() && tree::choose(el)?;
        Ok(chosen)
    })?;
    Ok(chosen)
}

/// The address of the page in front. `focused`: only when the cursor is in the address bar. None when this browser does not tell it.
pub fn address(win: &Window, focused: bool) -> Option<String> {
    let how = Walk {
        seconds: 0.6,
        documents: true,
        frame_only: false,
    };
    let mut found = None;
    let told = tree::inspect(win, how, &mut |one, el| {
        let bar = one.layer.is_empty()
            && one.role == "AXTextField"
            && one.title == "Address and search bar";
        if bar && (!focused || tree::flag(el, tree::FOCUSED, false)? == Some(true)) {
            found = Some(tree::words(el, VALUE, false)?);
        }
        Ok(bar)
    });
    told.ok().and(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_website_is_known_by_its_address() {
        assert_eq!(host_in("https://www.example.com/a?b"), "example.com");
        assert_eq!(host_in(" mail.example.org "), "mail.example.org");
        assert_eq!(host_in("localhost:3000"), "localhost");
        assert_eq!(host_in("Asha writes example."), "");
        assert_eq!(host_in("example.com.evil-"), "");
    }

    #[test]
    fn edge_adds_the_memory_to_a_title() {
        assert_eq!(label("Shop - Memory usage - 80 MB"), "Shop");
        assert_eq!(label("Shop"), "Shop");
    }
}
