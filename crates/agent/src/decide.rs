//! What the user decides: something is sent, paid, deleted, posted or allowed. It is done at once when they have asked for it. With the setting
//! “ask first” they are asked each time.

use crate::{
    Eyes, Next, Step,
    ask::{act_of, asked_for},
    end,
    words::{
        DRAFT, GOES_OUT, GRANTS, HANDS_IN, LOST, MESSAGE, PUBLIC, RECEIVER, SEEKS, SEND, SENDING,
        SPEAKS, YES,
    },
};
use xenode_hands::{Done, Outcome};
use xenode_lines::listed::{
    BROWSERS, FIELDS, PRESS, WRITING, addressed, fits, heading, public, recipient,
};
use xenode_mind::{
    intent::{act, strong},
    mind::{agreed, bare},
    privacy::masked,
    rows::{BUTTON, MENU, Row, SPLIT, TEXT},
};
use xenode_py::{Re, Str, re, re::escape};

impl Eyes {
    /// The text that a button answers: what stands just above it.
    pub(crate) fn said(&self, row: Option<&Row>) -> String {
        let rows = &self.t.rows;
        let place = row.map_or(0, |row| {
            (0..rows.len())
                .filter(|&n| rows[n].title == row.title)
                .min_by_key(|&n| (rows[n].rect[1] - row.rect[1]).abs())
                .unwrap_or(0)
        });
        let above: Vec<&str> = rows[place.saturating_sub(6)..place]
            .iter()
            .filter(|r| r.kind == TEXT)
            .map(|r| &*r.title)
            .collect();
        above.join(" ").tail(-200).to_owned()
    }

    pub(crate) fn only_look(&mut self, doing: &str) -> Step {
        self.refuse(format!(
            "{doing}: refused, you were only to look whether the result is there"
        ))
    }

    /// Whether the person decides about this: it sends, pays, deletes, publishes or permits something, or something would be lost. “How to delete a
    /// post” is the title of a page: whoever opens it deletes nothing.
    pub(crate) fn risky(&self, name: &str, row: Option<&Row>) -> bool {
        if let Some(row) = row
            && row.title.words().len() > 2
            && self.leads(&self.t.win, row).is_some()
        {
            return false;
        }
        let kind = row.map_or(BUTTON, |row| row.kind);
        if FIELDS.contains(&kind) {
            return false; // a click into “Send a message” sends nothing
        }
        let mut name = name.to_owned();
        if ![BUTTON, SPLIT, MENU].contains(&kind) && name.words().len() > 4 {
            // A line that reads out a mail or a chat is no order, unless it begins like one
            let text = re!(r"^(?:yes|ok|please)\W+", "i").sub("", &name);
            name = text.words().first().map_or("", |one| one).to_owned();
        }
        strong(&name)
            || self.loses(&name, row)
            || PUBLIC.starts(&name)
                && self
                    .typed
                    .iter()
                    .any(|(field, _)| WRITING.has(field) || MESSAGE.has(field))
    }

    /// Whether this button would throw something away, or permit something, that the task does not speak of.
    pub(crate) fn loses(&self, name: &str, row: Option<&Row>) -> bool {
        let said = self.said(row);
        if let Some(grant) = GRANTS.matches(name)
            && !Re::of(&format!(r"\b{}", escape(&grant[0])), "i").has(&self.task)
        {
            return !re!("cookie", "i").has(&format!("{name}{said}"));
        }
        let yes = YES.starts(name);
        let plain = re!(r"(?:yes|ok(?:ay)?|confirm|ja|oui|s[ií])\b", "i");
        if yes && plain.starts(name) && !["", "ask", "allow"].contains(&act(&said)) {
            return true; // “Yes” to “Do you want to pay 20 dollars?”
        }
        LOST.iter()
            .any(|words| (words.has(name) || yes && words.has(&said)) && !words.has(&self.task))
    }

    /// What the question to the person says about it. They cannot check what they are not told.
    fn about(&self, name: &str, row: Option<&Row>) -> String {
        if self.loses(name, row) {
            return self.said(row);
        }
        let rows = public(&self.t.rows);
        let filled: Vec<String> = rows
            .iter()
            .filter(|r| r.is(FIELDS) && !r.value().is_empty() && !SEEKS.has(&r.title))
            .map(|r| masked(&format!("{}: {}", r.title, r.value().squash()), false))
            .collect();
        filled.join("; ").head(240).to_owned()
    }

    /// Before something that cannot be taken back. None: it may be done now, once.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn decide(
        &mut self,
        doing: &str,
        how: &str,
        name: &str,
        row: Option<&Row>,
        twice: bool,
        no: &str,
    ) -> Done<Option<Next>> {
        let goes = SEND.has(name) || how.ends_with(" in");
        if goes {
            let mut wrong = self.wrong_chat();
            if wrong.is_empty() {
                wrong = self.nothing_to_send();
            }
            if !wrong.is_empty() {
                return self.refuse(format!("{doing}: refused, {wrong}")).map(Some);
            }
        }
        if self.ways.asks_first {
            return self.let_them_decide(doing, how, name, row, twice, no, goes);
        }
        if goes && DRAFT.has(&self.task) {
            return self
                .refuse(format!(
                    "{doing}: refused, the user wants a draft. Leave the text there and write done"
                ))
                .map(Some);
        }
        // Only what goes to somebody: Enter in the field of a chat, or its button. “Send OTP” is something else
        let button = re!(
            r"\W*(?:send|reply|senden|envoyer|enviar)(?: (?:message|now|reply))?\W*",
            "i"
        );
        let written = how.ends_with(" in")
            || button.is(name) && self.typed.iter().any(|(field, _)| MESSAGE.has(field));
        if goes && written && !self.told_to_send()? {
            self.held_back += 1;
            if self.held_back > 1 {
                let text = self.typed.first().map_or("", |one| &one.1);
                let words = if text.is_empty() {
                    "Shall I send it?".into()
                } else {
                    format!("Shall I send “{}”?", text.head(160))
                };
                return self.asks(words).map(Some);
            }
            let line = format!(
                "{doing}: not sent. The user did not ask to send anything, they said: “{}”. When that is a command or the name of an app that was heard wrongly, take the text out of the field and do that. When it is meant for this chat, leave it in the field, write done, and say that it is typed and that “send it” sends it",
                self.words()
            );
            self.story.push(line);
            return Ok(Some(Next::Again));
        }
        if !(goes && how.ends_with(" in") || self.wished(name, row) || self.wants(name, row)?) {
            let times = self.unasked.entry(name.to_owned()).or_default();
            *times += 1;
            if *times > 1 {
                // It is needed for the task: then the user decides, and nobody tries it a third time
                let beside = row.map_or(String::new(), |row| self.said(Some(row)));
                let more = if beside.is_empty() {
                    String::new()
                } else {
                    format!(" It says: {}", beside.head(160))
                };
                return self
                    .asks(format!("Shall I press “{}”?{more}", name.head(60)))
                    .map(Some);
            }
            return self
                .refuse(format!(
                    "{doing}: refused, the user did not ask for that. When the task cannot go on without it, write ask"
                ))
                .map(Some);
        }
        if goes {
            self.sent_at = Some(self.lately.len());
        }
        let what = match row {
            Some(row) if !goes => format!("{name} {}", self.said(Some(row))),
            _ => name.to_owned(),
        };
        let place = row.cloned().or_else(|| {
            let named = |r: &&Row| r.title.head(60) == name.head(60);
            self.t.rows.iter().find(named).cloned()
        });
        self.countdown(&what, place.as_ref())?;
        doing.clone_into(&mut self.t.agreed);
        self.story.push(format!("{doing}: it was about to be done"));
        self.progress();
        Ok(None)
    }

    /// Ask the person, with everything they need to know. None: it may be done now, once.
    #[allow(clippy::too_many_arguments)]
    fn let_them_decide(
        &mut self,
        doing: &str,
        how: &str,
        name: &str,
        row: Option<&Row>,
        twice: bool,
        no: &str,
        goes: bool,
    ) -> Done<Option<Next>> {
        let what = self.question(how, name, row, twice, goes);
        if !self.allowed(&what)? {
            return end(Outcome::new("blocked", no).with("kept", true)).map(Some);
        }
        let old = self.t.win.hwnd;
        (self.t.win, self.t.rows) = self.look()?;
        if self.t.win.hwnd != old || self.question(how, name, row, twice, goes) != what {
            return self
                .refuse(format!(
                    "{doing}: not done, the screen changed while the user was thinking about it"
                ))
                .map(Some);
        }
        doing.clone_into(&mut self.t.agreed);
        self.story
            .push(format!("{doing}: the user agreed, it was about to be done"));
        self.progress();
        Ok(None)
    }

    fn question(
        &self,
        how: &str,
        name: &str,
        row: Option<&Row>,
        twice: bool,
        goes: bool,
    ) -> String {
        let chat = if goes { self.chat() } else { String::new() };
        let mut about = self.about(name, row);
        if goes
            && let Some(place) = self.writing()
            && !place.readonly
            && place.value().bare().is_empty()
        {
            about = [&*about, "The message box is empty"]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(". ");
        }
        let kind = if self.loses(name, row) && ["", "ask"].contains(&act(name)) {
            act(&self.said(row))
        } else {
            ""
        };
        let mut head = format!("{how} \"{}\"", name.head(80));
        if let Some(beside) = row.and_then(|row| row.beside.as_deref())
            && !beside.is_empty()
        {
            head += &format!(" beside \"{}\"", beside.head(60));
        }
        if twice {
            head += " again";
        }
        if !["", "ask", "deaf"].contains(&kind) {
            head += &format!(" to {kind}");
        }
        if twice && self.silent.0.iter().any(|one| one.0.0 == name) {
            head += ". The first time nothing changed on the screen";
        }
        [&*head, &chat, &about]
            .into_iter()
            .map(|part| part.strip(" ."))
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(". ")
    }

    /// Whether the user wants that something goes out to somebody: with a word like tell, send or ask, or with a yes to that question. Once
    /// something was sent, only what they have said since then counts: a command that was heard wrongly must never go to somebody as one more
    /// message.
    fn told_to_send(&mut self) -> Done<bool> {
        let later = match self.sent_at {
            Some(at) => self.lately.get(at..).unwrap_or_default().join("\n"),
            None => String::new(),
        };
        let words = if later.is_empty() {
            re!(r"(?m)^(?:You asked: .*$|The user answered:|Then the user said:)")
                .sub("", &self.task)
        } else {
            later
        };
        if asked_for("send", &words) || GOES_OUT.has(&words) {
            return Ok(true);
        }
        let asked = re!(r"(?m)^You asked: (.+)$").iter(&self.task).last();
        if asked.is_some_and(|m| re!(r"\b(?:send|reply|post|message)\b", "i").has(&m[1]))
            && agreed(&bare(&self.words()))
        {
            return Ok(true);
        }
        // A language whose words are not known here
        Ok(re!(r"[^\W\d_a-zA-ZÀ-ž]").has(&words)
            && !SPEAKS.has(&words)
            && self.wants("Send", None)?)
    }

    /// The ring beside the button: this is about to be sent. It goes out by itself. Whoever speaks meanwhile stops it.
    pub(crate) fn countdown(&mut self, name: &str, row: Option<&Row>) -> Done<()> {
        let field = row.is_some_and(|row| row.is(FIELDS));
        let kind = act_of(name).unwrap_or(if SEND.has(name) || field { "send" } else { "" });
        let words = match kind {
            _ if name == "Run" => "Running now",
            "send" => "Sending now",
            "post" => "Posting now",
            "pay" => "Paying now",
            "delete" => "Deleting now",
            _ => return Ok(()),
        };
        let mut all = xenode_hands::said([("text", words.into()), ("seconds", SENDING.into())]);
        if let Some(row) = row {
            let [x, y, w, h] = row.rect;
            let right = if field { w - 40 } else { w.min(120) / 2 };
            all.insert("x".into(), (x + right).into());
            all.insert("y".into(), (y + h.div_euclid(2)).into());
        }
        self.emit_all("ring", all);
        let until = self.now() + SENDING;
        while self.now() < until {
            if let Err(halt) = self.check() {
                self.emit("ring", [("over", true.into())]);
                return Err(halt);
            }
            self.sleep(0.03);
        }
        Ok(())
    }

    /// Something that goes out, costs money or cannot be taken back.
    pub(crate) fn allowed(&mut self, what: &str) -> Done<bool> {
        if !self.ways.asks_first {
            if self.wished(what, None) || self.wants(what, None)? {
                self.countdown(what, None)?;
                return Ok(true);
            }
            what.clone_into(&mut self.unwished);
            return Ok(false);
        }
        if self.permits(what, "Please check it first.") {
            self.sleep(0.3);
            self.check()?;
            return Ok(true);
        }
        // “no, to Priya”: these words are more than a no
        let until = self.now() + 0.5;
        while !self.desk.has_words() && self.now() < until {
            self.desk.wait(0.05);
        }
        if self.desk.has_words() {
            self.story.push(format!(
                "The user was asked: \"{}\", and did not agree. So never do exactly that. What was typed for it may still be there",
                what.head(240)
            ));
        }
        self.check()?;
        Ok(false)
    }

    // ---- to whom a message goes

    /// The message box. None in a mail: that one says in a field who gets it.
    fn writing(&self) -> Option<&Row> {
        let rows = || self.t.rows.iter().filter(|r| r.is(FIELDS));
        if rows().any(|r| RECEIVER.is(&r.title)) {
            return None;
        }
        let typed = |r: &&Row| self.typed.iter().any(|one| one.0 == r.title);
        rows()
            .find(|r| typed(r) && WRITING.has(&r.title))
            .or_else(|| rows().find(|r| WRITING.has(&r.title)))
    }

    /// (how sure, the open chat, who is meant) when a message is about to go out. A mail says it in its own field.
    fn talk(&self) -> (&'static str, String, String) {
        self.writing().map_or(Default::default(), |place| {
            addressed(&self.task, &self.t.rows, Some(place))
        })
    }

    /// (whose chat is open, who is meant) when these names have nothing in common.
    fn stranger(&self) -> Option<(String, String)> {
        let (_, there, wanted) = self.talk();
        let place = self.writing().filter(|_| there.is_empty());
        let head = place.map_or(String::new(), |place| heading(&self.t.rows, place));
        let name = if wanted.is_empty() {
            recipient(&self.task)
        } else {
            wanted.clone()
        };
        let far = !wanted.is_empty() || !fits(&name, &head);
        (!head.is_empty() && !name.is_empty() && far).then_some((head, name))
    }

    /// Why the message must not go out here, told once for each chat. After that the person decides, and hears both names.
    fn wrong_chat(&mut self) -> String {
        let (sure, there, wanted) = self.talk();
        if let Some((head, name)) = self.stranger()
            && self.warned.insert(format!("chat {head}\n{name}"))
        {
            return format!(
                "the open chat is headed \"{head}\", but the task says \"{name}\". Open the chat of the one who is meant, the name may be spelled another way there. Only if there is none, send it here"
            );
        }
        if !["other", "near"].contains(&sure) || !self.warned.insert(format!("chat {there}")) {
            return String::new();
        }
        format!(
            "the open chat is \"{there}\", but the task says \"{wanted}\". That is somebody else. Open \"{wanted}\", the name without anything more. Only if there is none, send it here"
        )
    }

    /// The message box is empty, told once for each chat. A picture or a file may go out without words.
    fn nothing_to_send(&mut self) -> String {
        let chat = self.talk().1;
        let Some(place) = self.writing() else {
            return String::new();
        };
        // This app does not tell what is in it
        if !place.value().bare().is_empty() || place.readonly {
            return String::new();
        }
        let title = place.title.head(60).to_owned();
        if !self.warned.insert(format!("empty {chat}")) {
            return String::new();
        }
        format!(
            "\"{title}\" is empty. Type the text there first. Only if something else goes out, such as a picture, send it like this"
        )
    }

    fn chat(&self) -> String {
        let (sure, there, wanted) = self.talk();
        if ["other", "near"].contains(&sure) {
            return format!("This chat is {there}, you said {wanted}");
        }
        if let Some((head, name)) = self.stranger() {
            return format!("This chat is headed {head}, you said {name}");
        }
        if !there.is_empty() {
            return format!("It goes to {there}");
        }
        if !wanted.is_empty() {
            return format!("I can't see the name {wanted} on this chat");
        }
        let head = self
            .writing()
            .map_or(String::new(), |place| heading(&self.t.rows, place));
        if head.is_empty() {
            head
        } else {
            format!("This chat is headed {head}")
        }
    }

    // ---- keys that may send or delete

    /// A reason not to press this now. None when it may be pressed.
    pub(crate) fn enter(&mut self, pressed: &str) -> Done<Option<Next>> {
        let browser = BROWSERS.contains(&&*self.t.win.exe);
        let combo = match pressed {
            "shift+delete" => "delete",
            "ctrl+d" if !browser => "delete",
            other => other,
        };
        let changes = [
            "ctrl+s",
            "ctrl+enter",
            "alt+s",
            "delete",
            "ctrl+v",
            "ctrl+x",
            "backspace",
        ];
        if self.sought && changes.contains(&combo) {
            return self.only_look(&format!("press {pressed}")).map(Some);
        }
        if !["enter", "ctrl+enter", "alt+s", "space", "delete"].contains(&combo)
            || self.calculator()
        {
            return Ok(None);
        }
        let (kind, mut place) = self.focused(0.0)?;
        let sheet = browser || ["excel.exe", "soffice.bin"].contains(&&*self.t.win.exe);
        if combo == "delete" && (kind == "field" || kind == "cell" && sheet) {
            return Ok(None); // elsewhere such a line is a mail or a file
        }
        let field = kind == "field";
        if kind.is_empty() && self.t.rows.iter().filter(|r| r.is(PRESS)).count() <= 8 {
            // A small question: Enter takes its first button, whichever that is
            place = self
                .t
                .rows
                .iter()
                .find(|r| r.is(&[BUTTON, SPLIT]) && self.risky(&r.title, Some(r)))
                .map_or(String::new(), |r| r.title.clone());
        }
        let row = self
            .t
            .rows
            .iter()
            .find(|r| !field && !place.is_empty() && r.title == place)
            .cloned();
        let button = if combo == "enter" && field {
            self.presses(&place)
        } else {
            String::new()
        };
        if ["enter", "space"].contains(&combo) {
            let weighs = if field {
                combo == "enter" && MESSAGE.has(&place) || !button.is_empty()
            } else {
                self.risky(&place, row.as_ref())
            };
            if !weighs {
                return Ok(None);
            }
        }
        if self.sought {
            return self.only_look(&format!("press {pressed}")).map(Some);
        }
        let on = if field { "in" } else { "on" };
        let (mut how, mut doing) = (
            format!("Press {}", pressed.title()),
            format!("press {pressed}"),
        );
        if !place.is_empty() {
            how += &format!(" {on}");
            doing += &format!(" {on} \"{}\"", place.head(60));
        }
        if combo == "delete" || place.is_empty() || !button.is_empty() && !MESSAGE.has(&place) {
            let mut what = how;
            if !place.is_empty() {
                what += &format!(" \"{}\"", place.head(60));
            }
            if !button.is_empty() {
                what += &format!(", that presses \"{}\"", button.head(40));
            }
            if !self.allowed(&what)? {
                return end(Outcome::new(
                    "blocked",
                    if combo == "delete" {
                        "Okay, I left it."
                    } else {
                        "Okay, I did not send it."
                    },
                ))
                .map(Some);
            }
            self.t.agreed.clone_from(&doing);
            self.story
                .push(format!("{doing}: the user agreed, it was about to be done"));
            self.progress();
        } else {
            let given = (doing.clone(), None, self.texts());
            let short = place.head(60).to_owned();
            let twice = self.given.get(&given) > 0 || self.sent.contains(&short);
            let no = "Okay, I did not send it.";
            if let Some(why) = self.decide(&doing, &how, &short, row.as_ref(), twice, no)? {
                return Ok(Some(why));
            }
            self.given.add(given, 1);
        }
        if !place.is_empty() {
            let wait = if field { 1.0 } else { 0.0 };
            if self.focused(wait)? != (kind, place) {
                self.story.pop();
                return self
                    .refuse(format!(
                        "{doing}: not done, the cursor is somewhere else now"
                    ))
                    .map(Some);
            }
        }
        Ok(None)
    }

    /// The button that Enter in this field would press as well, when that one hands the form in for good.
    fn presses(&self, place: &str) -> String {
        if SEEKS.has(place) || RECEIVER.is(place) {
            return String::new();
        }
        let rows = &self.t.rows;
        let Some(field) = rows.iter().find(|r| r.is(FIELDS) && r.title == place) else {
            return String::new();
        };
        rows.iter()
            .find(|r| {
                r.kind == BUTTON
                    && r.enabled
                    && HANDS_IN.starts(&r.title)
                    && (0..600).contains(&(r.rect[1] - field.rect[1]))
            })
            .map_or(String::new(), |r| r.title.clone())
    }

    // ---- with a yes of the user

    /// A window for commands, or one that guards passwords. One yes opens it until the app is closed.
    pub(crate) fn on_allow(&mut self) -> Step {
        let world = self.world();
        let front = world.foreground();
        let why = world.liftable(front.as_ref());
        let Some(win) = front.filter(|_| !why.is_empty()) else {
            let closed = world.protected(world.foreground().as_ref()).is_some();
            return self.refuse(if closed {
                "allow: Windows lets no program work in this window, whatever the user allows"
            } else {
                "allow: nothing here is closed to you"
            });
        };
        let name = self.name(&win);
        if !self.permits(&format!("To work in {name} I need your yes. {why}"), "") {
            self.check()?;
            return end(Outcome::done(format!("Okay, I left {name} alone.")));
        }
        self.permit_all(&win.exe);
        self.story.push(format!(
            "allow: the user said yes, {name} is open to you now"
        ));
        self.good += 1;
        Ok(Next::Again)
    }

    /// The yes for one window for commands is one for all of them.
    pub(crate) fn permit_all(&mut self, exe: &str) {
        let shells = xenode_screen::windows::SHELLS;
        if shells.contains(&exe) {
            let mut all = shells.to_vec();
            all.sort_unstable();
            all.into_iter().for_each(|one| self.permit(one));
        } else {
            self.permit(exe);
        }
    }

    pub(crate) fn permit(&mut self, exe: &str) {
        self.world().permit(exe);
        self.opened_up.push(exe.to_owned());
        self.bare.clear();
    }
}
