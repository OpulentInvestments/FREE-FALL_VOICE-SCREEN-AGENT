//! What fields and buttons are called, and which page an address bar shows.

use std::sync::LazyLock;
use xenode_py::{Re, Str, idna, re, url::Url};

/// One file, many apps.
pub(crate) const ANYTHING: &[&str] = &[
    "applicationframehost.exe",
    "explorer.exe",
    "java.exe",
    "javaw.exe",
    "python.exe",
    "pythonw.exe",
    "rundll32.exe",
    "mshta.exe",
];
pub(crate) const BROWSERS: &[&str] = &["msedge.exe", "chrome.exe", "firefox.exe", "brave.exe"];

/// What fields and buttons are called: English, German, French, Spanish.
pub mod names {
    use super::{LazyLock, Re};

    pub static USER: LazyLock<Re> = LazyLock::new(|| {
        Re::new(
            "e-?mail|user ?name|user id|phone|account name|login|benutzer|nutzername|anmeldename|telefon|handynummer|identifiant|utilisateur|téléphone|courriel|correo|usuario|teléfono",
            "i",
        )
    });
    pub static OLD: LazyLock<Re> = LazyLock::new(|| {
        Re::new(
            r"\b(?:current|old|existing|aktuell\w*|alte[ns]?|bisherig\w*|actuel|ancien|actual|antigua)\b",
            "i",
        )
    });
    pub static CODE: LazyLock<Re> = LazyLock::new(|| {
        Re::new(
            r"\bcode\b|\bpin\b|\botp\b|one-?time|\d-digit|authenticator|einmal|bestätigungscode|sicherheitscode|código",
            "i",
        )
    });
    pub static OTHER: LazyLock<Re> = LazyLock::new(|| {
        Re::new(
            r"card|cv[cv]\b|post(?:al|code)|zip|country|area code|promo|coupon|discount|voucher|gift|referral|invit|karte|postleit|gutschein|carte|tarjeta|cup[oó]n",
            "i",
        )
    });
    pub static SEARCH: LazyLock<Re> =
        LazyLock::new(|| Re::new(r"search|\bsuch|recherch|busca", "i"));
    /// Of the buttons that go on, that send a code, and that make a new account.
    pub const SEND: &str = "sign in|log ?in|continue|next|anmelden|einloggen|weiter|se connecter|connexion|continuer|suivant|iniciar sesión|entrar|acceder|continuar|siguiente";
    pub static CHECK: LazyLock<String> = LazyLock::new(|| {
        format!(
            "{SEND}|verify|confirm|submit|bestätigen|überprüfen|vérifier|valider|verificar|confirmar"
        )
    });
    pub static CREATE: LazyLock<String> = LazyLock::new(|| {
        format!(
            "{SEND}|submit|sign up|register|join|create (?:my )?account|create password|(?:save|change|update|set|reset)(?: changes| password)?|registrieren|konto erstellen|passwort (?:ändern|speichern)|speichern|s'inscrire|créer (?:un|mon) compte|enregistrer|registrarse|crear cuenta|guardar"
        )
    });
    pub static CARD: LazyLock<Re> = LazyLock::new(|| {
        Re::new(
            r"card ?(?:number|no\b|nr)|kartennummer|numéro de (?:la )?carte|número de (?:la )?tarjeta",
            "i",
        )
    });
    pub static CVV: LazyLock<Re> = LazyLock::new(|| {
        Re::new(
            r"\bcv[vc]2?\b|security code|card code|sicherheitscode|prüf(?:nummer|ziffer)|código de seguridad",
            "i",
        )
    });
    pub static EXPIRY: LazyLock<Re> = LazyLock::new(|| {
        Re::new(
            "expir|valid (?:thru|until)|mm ?/ ?yy|gültig bis|ablauf|caducidad|vencimiento",
            "i",
        )
    });
    pub static PHONE: LazyLock<Re> =
        LazyLock::new(|| Re::new("phone|mobile|handy|telefon|téléphone|teléfono|móvil", "i"));

    /// How the field for this is called, when it has a name of its own.
    pub fn of(what: &str) -> Option<&'static Re> {
        Some(match what {
            "card" => &CARD,
            "cvv" => &CVV,
            "expiry" => &EXPIRY,
            "phone" => &PHONE,
            _ => return None,
        })
    }
}

/// Whether a button is called exactly one of these: “Sign in”, but not “Sign in with …”.
pub fn called(name: &str, words: &str) -> bool {
    let plain = re!(r"[^\w' ]+").sub(" ", &name.replace('’', "'"));
    Re::of(words, "i").is(&plain.squash())
}

/// The host of what an address bar shows. It leaves out “https://” and “www.”.
pub fn host(address: &str) -> String {
    let whole = if address.contains("://") {
        address.to_owned()
    } else {
        format!("https://{address}")
    };
    let name = Url::split(&whole).and_then(|url| idna::encode(&url.hostname()));
    let name = name.unwrap_or_default();
    name.strip_prefix("www.").unwrap_or(&name).to_owned()
}

/// The code in the text of a message, or "". Only digits close to the word. `last`: the newest one of a chat, which stands at its end.
pub fn code_in(text: &str, last: bool) -> String {
    let close = re!(
        r"\b(?:code|pin|password|otp|passcode)\b[^.!?\d]{0,60}(\d{3,4}[ -]?\d{3,4}|\d{4,8})\b|\b(\d{3,4}[ -]?\d{3,4}|\d{4,8})\b[^.!?\d]{0,50}\b(?:code|otp|pin|passcode|password)\b",
        "i"
    );
    let mut found = close.iter(text);
    let one = if last { found.last() } else { found.next() };
    one.map_or(String::new(), |one| {
        let digits = if one.g(1).is_empty() {
            one.g(2)
        } else {
            one.g(1)
        };
        re!(r"\D").sub("", digits)
    })
}

/// What speaks against writing something secret here, as it is told to the user. "" when nothing does.
pub(crate) fn warning(why: &str) -> &'static str {
    [
        (
            "isn't encrypted",
            "This page isn't encrypted, so others in the network could read it",
        ),
        (
            "comes from another website",
            "The field comes from another website than the page",
        ),
        (
            "address at the top",
            "The address at the top is not the one of this page",
        ),
        (
            "Other programs could change",
            "Other programs could change this app",
        ),
    ]
    .into_iter()
    .find(|(part, _)| why.contains(part))
    .map_or("", |one| one.1)
}
