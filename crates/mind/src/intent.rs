//! What a request or an answer amounts to: whether it is risky, what a yes has to name, and how a correction changes
//! what was asked before.

use std::sync::LazyLock;

use xenode_py::{Re, Str, re, re::escape};

use crate::mind;

/// What cannot be taken back, costs money, opens a door or leaves the user without an ear. A plain “yes” is not enough for it.
pub const ACTS: &[&[&str]] = &[
    &[
        "pay",
        r"pay(?!pal\b)|pay now|make (?:a |the )?payment|transfer (?:the )?(?:money|funds|\W?\d)|donate|bezahlen|payer|pagar",
    ],
    &[
        "buy",
        "buy|purchase|place (?:the |my |your )?order|order now|complete (?:the |my |your )?(?:order|purchase|booking)|check ?out now|subscribe|book now|reserve now|place (?:a |my )?bid|renew now|upgrade now|start (?:my |your )?(?:free )?trial|kaufen|(?:zahlungs|kosten)pflichtig bestellen|acheter|valider la commande|comprar",
    ],
    &[
        "delete",
        r"(?:delete|remove|erase)\b.*\b(?:permanently|for good|forever)|permanently (?:delete|remove|erase)|shift ?\+ ?delete|empty (?:the )?(?:recycle bin|trash|bin)|uninstall|format (?:the |this )?(?:disk|drive|[a-z]:)|factory reset|(?:delete|close|deactivate) (?:my |your |the )?account|reset this pc|endgültig löschen|papierkorb leeren|supprimer définitivement|vider la corbeille|eliminar (?:definitiva|permanente)mente|vaciar (?:la )?papelera",
    ],
    &[
        "publish",
        r"publish|post(?: (?:it|this|now|publicly|comment|reply))?(?=\W*$)|go live|tweet|veröffentlichen|publier|publicar",
    ],
    &[
        "allow",
        "allow|authori[sz]e|grant(?: access)?|install|run anyway|keep anyway|zulassen|erlauben|installieren|autoriser|permitir|instalar",
    ],
    &["export", "export (?:my |the |all )?(?:logins?|passwords?)"],
    &[
        "deaf",
        "shut ?down|restart (?:the |this |my )?(?:pc|computer|windows)|sign out of windows|log ?off|hibernate|restart now|(?:update|install) and (?:restart|shut down)|airplane mode|turn off (?:the )?(?:wi-?fi|bluetooth)",
    ],
];

pub const ANSWER: &[(&str, &str)] = &[
    ("shut down", "shut (?:it )?down|shutdown"),
    ("sign out", "(?:sign|log)(?: me)? ?(?:out|off)"),
    ("sleep", "sleep|hibernate"),
    ("turn off", "turn (?:it )?off"),
    ("turn on", "turn (?:it )?on"),
    ("pay", "pay"),
    ("buy", "buy"),
    ("delete", "delete"),
    (
        "forget everything",
        "forget (?:it all|all|everything)|delete",
    ),
    ("publish", "publish|post"),
    ("allow", "allow|install|agree"),
    ("export", "export"),
    ("deaf", "restart|shut|sign|log|turn|sleep|hibernate|do it"),
];

pub static LOSING: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:don['’]?t save|replace|erase|sign out|log out|accept|agree|close without|unsubscribe|leave (?:the )?(?:group|channel|team|server|chat)|(?:block|report) (?:this )?(?:user|contact|person|sender|number|account)|clear (?:all|everything|history|data|browsing data|chat)|cancel (?:the |my |your )?(?:subscription|order|booking|reservation|appointment|membership|plan)|(?:move|put) (?:it |this )?(?:in)?to (?:the )?(?:recycle bin|trash|bin)|nicht speichern|ersetzen|abmelden|ne pas enregistrer|remplacer|no guardar|reemplazar)\b",
        "i",
    )
});

/// Where somebody wants to go: “go to Downloads”. "" for anything else.
pub fn destination(text: &str) -> String {
    re!(
        r"(?:(?:please|can you|could you) )?(?:(?:open|launch|start) [^,\n]+?(?:, | and then | and | then ))?(?:go to|navigate to|switch to|go into|open folder|open the folder)\s+(?:the )?([^\n,]+?)(?: folder)?[.!?]*",
        "i"
    )
    .full(text.bare())
    .map_or(String::new(), |m| m[1].strip(" \"'").casefold())
}

pub fn sensitive(text: &str) -> bool {
    re!(
        r"\b(?:send|submit|buy|purchase|order|pay|delete|remove|post|publish|transfer|confirm|discard|overwrite|share|senden|absenden|abschicken|löschen|kaufen|bestellen|bezahlen|veröffentlichen|envoyer|supprimer|acheter|payer|publier|enviar|eliminar|borrar|comprar|pagar|publicar)\b",
        "i"
    )
    .has(text)
}

/// Whether a button of this name is never clicked without a question: it sends, pays, buys, deletes, publishes, or ends
/// the app itself.
pub fn strong(name: &str) -> bool {
    sensitive(name) || !["", "ask", "allow"].contains(&act(name))
}

/// How much a yes has to say. "": nothing to ask. "ask": a clear yes. Else what the answer has to name, like "pay".
/// Only the part before the first full stop counts: what is written in a message says nothing about the act.
pub fn act(text: &str) -> &'static str {
    let first = text.split(". ").next().unwrap_or("");
    let head = re!(r#""([^"]*)""#).sub_with(first, 0, |m| {
        if m[1].size() <= 40 {
            m[1].into()
        } else {
            "…".into()
        }
    });
    static ACTS_: LazyLock<Vec<(&str, Re)>> = LazyLock::new(|| {
        ACTS.iter()
            .map(|act| (act[0], Re::new(&format!(r"\b(?:{})\b", act[1]), "i")))
            .collect()
    });
    if let Some((name, _)) = ACTS_.iter().find(|(_, words)| words.has(&head)) {
        return name;
    }
    if sensitive(text) || LOSING.has(&head) {
        "ask"
    } else {
        ""
    }
}

/// Whether this answer names the act: “yes, pay it”.
pub fn named(key: &str, wanted: &str) -> bool {
    let words = ANSWER
        .iter()
        .find(|(name, _)| *name == wanted)
        .map_or_else(|| escape(wanted), |(_, words)| (*words).into());
    Re::of(&format!(r"\b(?:{words})\b"), "i").has(key)
}

/// An answer without a yes that says nothing but what was asked: “shut it down”. “Turn down the music” is about something else.
pub fn only_names(key: &str, wanted: &str, question: &str) -> bool {
    const SMALL: &[&str] = &[
        "it", "that", "this", "them", "now", "please", "the", "just", "go", "ahead", "and", "do",
        "all", "of", "for", "me",
    ];
    let question = question.casefold();
    let said = re!(r"\w+").all(&question);
    named(key, wanted)
        && re!(r"\w+")
            .all(&key.casefold())
            .iter()
            .all(|word| said.contains(word) || SMALL.contains(word))
}

/// An answer that names something else than what was asked: “delete it” is no yes to sending.
pub fn differs(key: &str, wanted: &str, question: &str) -> bool {
    let verbs = re!(r"\b(send|delete|post|publish|pay|buy|install|uninstall|export|restart|shut|sign|replace|save|close|move|rename|keep)\b", "i").all(key);
    verbs
        .iter()
        .any(|verb| !Re::of(&format!(r"\b{verb}"), "i").has(question))
        && (wanted == "deaf" || !named(key, wanted))
}

/// What the answer has to name, as the user is told: “pay”, or the verb of the question, like “shut down”.
pub fn word(wanted: &str, question: &str) -> String {
    if wanted != "deaf" {
        return wanted.into();
    }
    let said = re!(
        r"\b(restart|shut ?down|sign out|log ?off|turn off|hibernate|sleep)",
        "i"
    )
    .all(question);
    said.last().map_or("do it".into(), |word| word.low())
}

/// Whether a request only wants to know something.
pub fn read_only(text: &str) -> bool {
    re!(
        r"^(?:(?:can|could|would) you |please )?(?:what(?:'s| is|\b)|which |where |how |who |why |when |describe |summari[sz]e |read |explain |tell me |is there |do you see )",
        "i"
    )
    .starts(text.bare())
}

/// Whether these words belong to the question that was asked. `starts`: whether a text begins a request of its own.
pub fn followup(text: &str, question: &str, starts: impl Fn(&str) -> bool) -> bool {
    if !mind::answers(text, question).is_empty() {
        return true;
    }
    if re!(r"search (?:for|on)|look up|topic|search.*\?", "i").has(question)
        && !re!(r"\bshall i\b[^?]*\?\W*$", "i").has(question)
    {
        let place = re!(
            r"^(?:open (?:the |my |a )?(?:file explorer|file manager|notepad|calculator|settings|browser|edge|chrome|firefox|gmail|youtube|spotify|word|excel|outlook|[a-z0-9-]+\.\w+)|go (?:back|to)|close (?:this |the |my )?(?:tab|window|browser|app)|play (?:the |a )?(?:song|music)|search (?:for|on))\b",
            "i"
        );
        if re!(r"^(?:open|play|search|go|close)\s", "i").starts(text) && !place.starts(text)
            || re!(r"^(?:about|for|the topic is)\s", "i").starts(text)
        {
            return true;
        }
    }
    !starts(text)
}

/// The request with the answer to our question in it.
pub fn fill_answer(request: &str, question: &str, answer: &str) -> String {
    // Only fill the field we asked for. Keep all other follow-ups structured.
    if re!(r"[\w .'-]{1,80}").is(answer) && !sensitive(answer) {
        if question == "I could not verify a unique enabled button. Which section is it in?"
            && let Some(m) = re!(
                r"((?:click|press|invoke) (?:the )?.+? button)(?: in .+?)?[.!?]*",
                "i"
            )
            .full(request)
        {
            return format!(
                "{} in {}",
                &m[1],
                re!("^(?:in )?(?:the )?", "i").sub("", answer)
            );
        }
        if question.starts_with("Which window or control")
            && !destination(request).is_empty()
            && re!(r"^(?:actually|instead|i meant)\b", "i").starts(answer)
        {
            return correct(answer, request);
        }
    }
    format!("{request}\nYou asked: {question}\nThe user answered: {answer}")
}

/// What is wanted after “no, …”: “no, the second one” after “open the latest file”.
pub fn correct(text: &str, previous: &str) -> String {
    let m = re!(
        r"^(?:no|actually|instead|i meant|change that to|make that|scratch that)[,.: ]+(.+)",
        "i"
    )
    .matches(text);
    let instead = re!(r"\s+instead[.?!]?$", "i");
    if m.is_none() && !instead.has(text) {
        return text.into();
    }
    let replacement = instead.sub("", m.as_ref().map_or(text, |m| m.g(1)));
    let replacement = replacement.bare();
    if re!(r"(?:open|launch|go|search|look|show|switch|find|play|type|stop|cancel|close|calculate|can you|please)\b", "i").starts(replacement) {
        return replacement.into();
    }
    if !destination(previous).is_empty() {
        return re!(r"(?i)((?:go to|navigate to|switch to|go into|open (?:the )?folder) ).+$")
            .sub_with(previous, 0, |m| format!("{}{replacement}", &m[1]));
    }
    if re!(r"\blatest\b", "i").has(previous) {
        if re!(r"(?:the )?(?:second|third|first)(?: one)?[.!]?", "i").is(replacement) {
            let ordinal = re!("first|second|third", "i")
                .search(replacement)
                .map_or(String::new(), |m| m[0].into());
            return re!(r"\blatest\b", "i").sub(&format!("{ordinal} most recent"), previous);
        }
        if re!(r"(?:the )?(?:pdf|document|file|image)[.!]?", "i").is(replacement) {
            let last = replacement.words().last().copied().unwrap_or("");
            return re!(r"(?i)\blatest(?: one| file| pdf| document| image)?")
                .sub(&format!("latest {last}"), previous);
        }
    }
    let verb = re!(
        r"(?:(?:can|could|would) you |please )?(search (?:(?:youtube music|google|wikipedia|youtube) )?for|look up|open|play|calculate)\s+",
        "i"
    )
    .matches(previous);
    verb.map_or(replacement.into(), |verb| {
        format!("{} {replacement}", &verb[1])
    })
}
