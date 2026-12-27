//! Turning a long text into an answer and notes: what goes to the model, and what comes back. Fetching is done elsewhere.

use std::sync::LazyLock;

use xenode_mind::withheld::{PROTECTED_TEXT, valued};
use xenode_py::{
    Re, Str, re, unique,
    url::{Url, parse_qsl, urlencode},
};

pub const SITE: &str = "https://en.wikipedia.org";

pub static TRACKS: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"utm_\w+|ref_?|gclid|fbclid|msclkid|srsltid|ved|ei|sca_\w+|sxsrf|crid|sprefix|qid|sr|p[fd]_rd_\w+|content-id|dib|dib_tag|lid|otracker\w*|srno|iid|ppt|ppn|ssid|spotlight\w*|fm|qh|_encoding|psc|smid|aref|sp_\w+|store|marketplace",
        "i",
    )
});

/// So many letters of an article go to the model.
pub const ROOM: usize = 14000;

pub fn subject(topic: &str) -> String {
    re!(
        r"^(?:(?:the )?(?:topic|subject) (?:of )?|the (?=\w+ of ))",
        "i"
    )
    .sub("", topic.strip(" .?!\"'"))
    .head(200)
    .into()
}

/// Wikipedia's own way to an article by its name. Ends at a list of matches when there is no such article.
pub fn link(topic: &str) -> String {
    format!(
        "{SITE}/w/index.php?{}",
        urlencode(&[
            ("title", "Special:Search"),
            ("go", "Go"),
            ("search", &subject(topic))
        ])
    )
}

pub fn tidy(text: &str) -> String {
    let text = re!(r"(?m)^=+ (.+?) =+$").sub("\n[\\1]", text);
    let text = re!(r"[ \t\u00a0]+").sub(" ", &text);
    re!(r"\n{2,}")
        .sub("\n", &text)
        .bare()
        .head(ROOM as isize)
        .into()
}

/// Page text without the lines that look like credentials or card numbers.
pub fn safe(text: &str) -> String {
    let lines: Vec<&str> = text
        .splitlines()
        .into_iter()
        .map(|part| {
            if PROTECTED_TEXT.has(part) && valued(part) {
                "[hidden]"
            } else {
                part
            }
        })
        .collect();
    tidy(&lines.join("\n"))
}

pub fn material(text: &str, said: &str, source: &str) -> String {
    format!(
        "The user asked: \"{said}\"\nSource: {source}\n--- text ---\n{text}\n--- end of text ---"
    )
}

/// (what to say, notes as lines) from the model's answer.
pub fn digest(reply: &str) -> (String, Vec<String>) {
    let mut lines = reply
        .replace("**", "")
        .splitlines()
        .into_iter()
        .map(|line| {
            re!(r"^(?:[-*•–]|\d+[.)])\s+")
                .sub("", line.bare())
                .bare()
                .to_owned()
        })
        .filter(|line| !line.is_empty() && !re!("(?:#+ .*|notes:?|---+)", "i").is(line))
        .collect::<Vec<_>>()
        .into_iter();
    let Some(first) = lines.next() else {
        return (String::new(), vec![]);
    };
    (
        re!(r"^SAY:?\s*", "i").sub("", &first),
        lines.take(12).collect(),
    )
}

/// An address without what only tells a shop where somebody came from. A long one is no use in a note.
pub fn address(url: &str) -> String {
    let Some(mut parts) = Url::split(url) else {
        return url.into();
    };
    let query = parse_qsl(&parts.query, true);
    if parts.path == "/url"
        && parts.hostname().ends_any(&["google.com", "google.co.in"])
        && let Some((_, goal)) = query
            .iter()
            .find(|(k, v)| (k == "url" || k == "q") && v.starts_with("http"))
    {
        return address(goal);
    }
    let kept: Vec<&(String, String)> = query.iter().filter(|(k, _)| !TRACKS.is(k)).collect();
    if kept.len() < query.len() {
        parts.query = urlencode(&kept.iter().map(|(k, v)| (k, v)).collect::<Vec<_>>());
    }
    parts.path = re!("/ref=[^/]*$").sub("", &parts.path);
    parts.fragment = String::new();
    parts.join()
}

/// The text of a page with [link N] behind the names of its links. `links`: [(number, name)] in the order of the page.
pub fn marked(text: &str, links: &[(usize, String)], room: usize) -> String {
    let (mut out, mut at) = (vec![], 0);
    for line in text.splitlines() {
        let mut line = line.squash();
        if line.is_empty() {
            continue;
        }
        let size = line.size();
        if size >= 4 {
            let fits = |name: &str| {
                name == line
                    || size >= 10 && name.starts_with(&line)
                    || size >= 18 && name.contains(&line)
                    || name.size() >= 14 && line.contains(name)
            };
            if let Some(n) = (at..(at + 60).min(links.len())).find(|&n| fits(&links[n].1)) {
                line = format!("{line} [link {}]", links[n].0);
                at = n + 1;
            }
        }
        out.push(line);
    }
    out.join("\n").head(room as isize).into()
}

/// A text with marks around what the user has before them. Of a very long one only the part around that is kept: the last
/// answer of a chat stands at its end. `seen`: the texts on the screen now.
pub fn around(text: &str, seen: &[String], room: usize) -> String {
    // Counted in characters, as the limits are.
    let letters: Vec<char> = text.chars().collect();
    let cut = |a: usize, b: usize| {
        letters[a.min(letters.len())..b.min(letters.len())]
            .iter()
            .collect::<String>()
    };
    let count = |byte: usize| text[..byte].chars().count();
    let mut places = vec![];
    for piece in unique(seen.iter().map(|one| one.squash())) {
        let start = piece.head(80);
        if piece.size() < 12 {
            continue;
        }
        if let Some(at) = text.find(start) {
            let next = at + text[at..].chars().next().map_or(1, char::len_utf8);
            // what stands there twice tells nothing
            if text.get(next..).is_none_or(|rest| !rest.contains(start)) {
                let at = count(at);
                places.push((at, at + piece.size()));
            }
        }
    }
    places.sort_unstable();
    let mut groups: Vec<(usize, usize, usize)> = vec![];
    for (start, end) in places {
        match groups.last_mut() {
            Some(last) if (start as i64) - (last.1 as i64) < 4000 => {
                *last = (last.0, end.max(last.1), last.2 + end - start)
            }
            _ => groups.push((start, end, end - start)),
        }
    }
    // not the list of other chats at the side
    let mut best: Option<(usize, usize, usize)> = None;
    for one in groups {
        if best.is_none_or(|b| one.2 > b.2) {
            best = Some(one);
        }
    }
    let Some((start, end, _)) = best else {
        return cut(0, room);
    };
    let line_from = |from: usize| {
        letters
            .iter()
            .skip(from)
            .position(|c| *c == '\n')
            .map(|n| from + n)
    };
    let all = letters.len();
    let mut start = letters[..start.min(all)]
        .iter()
        .rposition(|c| *c == '\n')
        .map_or(0, |n| n + 1);
    let mut end = line_from(end).unwrap_or(all);
    let mut shown: Vec<char> = letters.clone();
    if all > room {
        let half = room.saturating_sub(end - start) as i64;
        let first = (start as i64 - half.div_euclid(2))
            .min((all - room) as i64)
            .max(0) as usize;
        let first = if first > 0 {
            line_from(first).map_or(0, |n| n + 1)
        } else {
            0
        };
        shown = letters[first.min(all)..(first + room).min(all)].to_vec();
        start = start.saturating_sub(first);
        end = room.min(end.saturating_sub(first));
    }
    let part = |a: usize, b: usize| {
        shown[a.min(shown.len())..b.min(shown.len()).max(a.min(shown.len()))]
            .iter()
            .collect::<String>()
    };
    format!(
        "{}⟦on the screen now⟧\n{}\n⟦end of the screen⟧{}",
        part(0, start),
        part(start, end),
        part(end, shown.len())
    )
}

/// How research looks in a note.
pub fn notes(title: &str, lines: &[String]) -> String {
    let lines: Vec<String> = lines.iter().map(|line| format!("• {line}")).collect();
    format!("{title}\n{}", lines.join("\n"))
}
