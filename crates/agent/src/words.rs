//! The words by which the agent knows what a button does, what the user wants, and what a screen says. Taken from Python by
//! `migration/draft.py`, never typed again.

use std::sync::LazyLock;

use xenode_py::Re;

pub static MESSAGE: LazyLock<Re> = LazyLock::new(|| Re::new(r"\b(?:messages?|reply|comments?|chat|post|status|compose|say something|write a|e-?mail body|body)\b", "i"));

pub static REWRITE: LazyLock<Re> = LazyLock::new(|| Re::new(r"\b(?:replace|rewrite|overwrite|clear|empty|delete|remove|instead|start over|from scratch|only|change|translate|shorten|correct|fix)\b", "i"));

pub static LEFT: LazyLock<Re> = LazyLock::new(|| Re::new(r"\b(?:can(?:no|['’]?)t|could(?: no|n['’]?)t|unable|still (?:need|have) to|remaining|the rest|left to do|updated (?:list|controls))\b", "i"));

pub static TOOLBAR: LazyLock<Re> = LazyLock::new(|| Re::new(r"\b(?:address|bookmarks?|favou?rites?|downloads?|extensions?|browser|history|permissions?|allow|block|print|zoom|translate)\b", "i"));

/// one that is there already
pub static NOTE: LazyLock<Re> = LazyLock::new(|| Re::new(r"\b(?:my|the|this|that|existing|last) (?:note|notes|text|document|file)\b", "i"));

/// What could be lost. A word of the task covers only its own line: whoever asks to delete has not agreed to replacing.
pub static LOST: LazyLock<Vec<Re>> = LazyLock::new(|| vec![Re::new(r"\b(?:replac\w*|overwrit\w+|already exists|ersetzen|remplacer|reemplazar)\b", "i"), Re::new(r"\b(?:don.?t save|discard|los[et]|unsaved|nicht speichern|no guardar)\b", "i"), Re::new(r"\b(?:eras\w+|delet\w+|remov\w+|wipe|recycle bin|löschen|supprimer|eliminar|borrar)\b", "i"), Re::new(r"\buninstall\w*", "i"), Re::new(r"\b(?:permanent\w*|undone|for good|forever)\b", "i")]);

pub static GRANTS: LazyLock<Re> = LazyLock::new(|| Re::new(r"(?:allow|authori[sz]e|grant|agree|accept|install|run anyway|keep anyway|subscribe|save password|sign out|log ?out|unsubscribe|leave (?:the )?(?:group|channel|team|server|chat)|(?:block|report) (?:this )?(?:user|contact|person|sender|number|account)|clear (?:all|everything|history|data|browsing data|chat)|cancel (?:the |my |your )?(?:subscription|order|booking|reservation|appointment|membership|plan))\b", "i"));

pub static BIN: LazyLock<Re> = LazyLock::new(|| Re::new(r"\b(?:recycle bin|trash|bin|deleted items|papierkorb|corbeille|papelera)\b", "i"));

pub static YES: LazyLock<Re> = LazyLock::new(|| Re::new(r"(?:yes|ok(?:ay)?|continue|proceed|leave|start|apply|accept|allow|confirm|ja|weiter|oui|s[ií])\b", "i"));

pub static SEND: LazyLock<Re> = LazyLock::new(|| Re::new(r"\b(?:send|reply|senden|absenden|abschicken|envoyer|enviar)\b", "i"));

/// sends only when something was written
pub static PUBLIC: LazyLock<Re> = LazyLock::new(|| Re::new(r"(?:reply|comment|add (?:a )?comment|forward|invite|share|kommentieren|commenter|comentar)\b", "i"));

pub static HANDS_IN: LazyLock<Re> = LazyLock::new(|| Re::new(r"(?:send|submit|pay|buy|place|post|publish|transfer|senden|absenden|bezahlen|kaufen|envoyer|payer|enviar|pagar|comprar)\b", "i"));

/// done twice, it is there twice
pub static ADDS: LazyLock<Re> = LazyLock::new(|| Re::new(r"(?:add|create|book|order|buy|pay|post|publish|submit|send)\b", "i"));

/// These mean something that is there already. It is never made first, only to tick it off then.
pub static THERE: LazyLock<Re> = LazyLock::new(|| Re::new(r#"\W*(?:please |can you |could you )*(?:(?:un)?tick\b|uncheck\b|(?:check|cross)\b(?: [\w“”\"'’-]+){0,8}? off\b|check off\b|mark\b.{1,80}\bas (?:done|complete|completed|finished)\b)(?!.*\b(?:add|create|new|make|put|write|type|enter|note|insert|say|tell|send|reply|fill|invite|schedule|instead)\b)"#, "is"));

pub static CUTS: LazyLock<Re> = LazyLock::new(|| Re::new(r#"^click "(?:cut|paste)"|^press ctrl\+[xv]\b|^Not done: it was cut"#, "i"));

/// news that tell what a click did
pub static SHOWS: LazyLock<Re> = LazyLock::new(|| Re::new("(?:new|gone|now): |another page", ""));

pub static NUMBER: LazyLock<Re> = LazyLock::new(|| Re::new(r"\d+(?:[.,]\d+)*", ""));

pub static MAKES: LazyLock<Re> = LazyLock::new(|| Re::new(r"(?:add|new|create)\b", "i"));

/// The app or Windows says no to this very thing. Another try could only get round that by changing something that nobody named.
pub static REFUSED: LazyLock<Re> = LazyLock::new(|| Re::new(r"\b(?:already (?:exists?|taken|used|in use|a (?:file|folder|note|event))|(?:is|was) (?:already )?taken|in use by|(?:is|still) open in|being used|outside (?:the |its |of )?\w* ?hours)\b", "i"));

pub static SEEKS: LazyLock<Re> = LazyLock::new(|| Re::new(r"\b(?:search|find|filter|address (?:and search )?bar|go to|such\w*|cherch\w*|recherch\w*|busc\w*)\b", "i"));

pub static RECEIVER: LazyLock<Re> = LazyLock::new(|| Re::new(r"\W*(?:to|cc|bcc|subject|recipients?|an|betreff|à|para|asunto|objet)\W*", "i"));

/// No other way leads around these: a page that is only for those who have an account there.
pub static WALL: LazyLock<Re> = LazyLock::new(|| Re::new(r"\b(?:requir\w+|needs?|wants?|demands?|asks?(?: \w+)? (?:for|to)|must|have to|has to|need to|without|behind|only for)\b.{0,40}\b(?:accounts?|sign(?:ed|ing)?[ -]?(?:in|up)|log(?:ged|ging)?[ -]?(?:in|on)|register(?:ed|ing)?|subscri\w+|membership|paywall)\b", "i"));

pub const LOG_IN: &str = "This page wants you to sign in. Say “log me in”, or do it and say “continue”.";

/// questions for one task
pub const TURNS: usize = 600;

/// seconds until it asks whether to go on
pub const LONG: f64 = 1800.0;

pub const PATIENCE: f64 = 2.0;

/// seconds that a page may take after its link was pressed. Then its address is opened
pub const LEADS: f64 = 4.0;

/// and for somebody whose words are coming
pub const SPEECH: f64 = 12.0;

/// How long the model may think. It takes only what a question needs, so a short command is there as soon as without any thinking. Of 114 hard tasks it has
/// solved 81 without it, 112 with "low" and 113 with "medium" (2026-12-25).
pub const THINK: &[&str] = &["low", "medium", "high"];

/// A button that keeps what was filled in, and what tells that days, times or numbers are in it. Then somebody looks it over first.
pub static KEEPS: LazyLock<Re> = LazyLock::new(|| Re::new(r"\W*(?:(?:save|book|confirm|submit|update|schedule|speichern|enregistrer|guardar|सहेजें|सेव|சேமி)(?!\w)|(?:add|create|hinzufügen|erstellen|ajouter|créer|añadir|crear)(?:\W*$| (?:an? |the |to )?(?:event|entry|task|reminder|contact|appointment|meeting|item|record|row|calendar|list)\b))", "i"));

/// words. Who says more than this sets conditions, compares or wants something built: then it begins with "medium". After trouble it is always the next one
pub const MUCH: usize = 8;

pub static ALARM: LazyLock<Re> = LazyLock::new(|| Re::new(r"\b(?:error|fail(?:ed|ure)?|wrong|invalid|required|can.?t|cannot|could ?n.?t|unable|try again|not (?:found|sent|saved|allowed|available)|no (?:results?|connection|internet)|denied|sign in|log in|expired|unavailable)\b", "i"));

pub static PLAYS: LazyLock<Re> = LazyLock::new(|| Re::new(r"\b(?:play(?:s|ing)?|paused|stopped|resumed|on now)\b", "i"));

/// keys as in a game: what they do shows at once
pub static PLAIN: LazyLock<Re> = LazyLock::new(|| Re::new(r"(?:up|down|left|right|space|[a-z0-9])(?: x\d+)?", ""));

/// “open Reddit in a new tab” is meant like that
pub static ANEW: LazyLock<Re> = LazyLock::new(|| Re::new(r"\b(?:new|another|second|fresh|separate) (?:tab|window)\b", "i"));

pub static CLOSES: LazyLock<Re> = LazyLock::new(|| Re::new(r"\b(?:close|quit|exit|shut|get rid of)\b", "i"));

/// A click or key of such a name may shut more than was meant, and nobody sees that from the page that is left.
pub static SHUTS: LazyLock<Re> = LazyLock::new(|| Re::new(r"\b(?:clos\w*|quit|exit|leave|discard|don.?t save|shut|end task|schlie\w+|verlassen|ferm\w+|quitter|cerrar|salir)\b|^(?:ctrl\+(?:shift\+)?w|ctrl\+f4|alt\+f4)$", "i"));

pub static OPENS: LazyLock<Re> = LazyLock::new(|| Re::new(r"\b(?:open\w*|go(?:ing)? (?:in)?to|show me|visit|take me|öffne\w*|ouvr\w+|abr\w+)\b", "i"));

/// “close all tabs except this one”: what is to stay open
pub static STAYS: LazyLock<Re> = LazyLock::new(|| Re::new(r"\b(?:except(?: for)?|other than|apart from|besides|but(?: not)?|keep|leave|without closing|not)\b(.*)", "is"));

/// what the strip at the bottom of a browser says
pub static ADDRESS: LazyLock<Re> = LazyLock::new(|| Re::new(r"(?:[a-z][\w+.-]*://|javascript:|mailto:|(?:[\w-]+\.)+[a-z]{2,}(?:[/:…]|$)|localhost|127\.)\S*", "i"));

pub static THIS: LazyLock<Re> = LazyLock::new(|| Re::new(r"\b(?:this|current|active|front|i.?m on|i am on|open now)\b", "i"));

/// An answer that says that something did not work, one that tells of a deed, and a question of the user about what was done
pub static ADMITS: LazyLock<Re> = LazyLock::new(|| Re::new(r"\b(?:not|no|none|nothing|never|\w+n['’]t|cannot|unable|fail\w*|instead|already|without|refused|error)\b|இல்ல|முடியல|नहीं", "i"));

pub static CLAIMS: LazyLock<Re> = LazyLock::new(|| Re::new(r"\W*(?:(?:okay|ok|yes|done|sure)\W+)*(?:i(?:['’]ve| have)? )?(?:just |now )?(?:marked|sent|deleted|removed|opened|typed|wrote|written|saved|created|added|closed|clicked|copied|pasted|moved|renamed|played|paused|started|stopped|installed|downloaded|uploaded|searched|scrolled|switched|selected|changed|drew|drawn|circled|highlighted|underlined|filled|submitted|posted|booked|cancell?ed)\b", "i"));

pub static ASKS: LazyLock<Re> = LazyLock::new(|| Re::new(r"\W*(?:(?:and|so|but|okay|ok|hey|now)\W+)*(?:did|have|has|had|is|are|was|were|am|what|when|which|who|whom|whose|where|why|how|do|does)\b", "i"));

pub const PLAIN_WORDS: &[&str] = &["all", "and", "browser", "chrome", "close", "closed", "com", "current", "edge", "everything", "for", "http", "https", "just", "keep", "leave", "new", "not", "one", "ones", "only", "open", "opened", "other", "others", "page", "pages", "please", "said", "tab", "tabs", "that", "the", "them", "then", "this", "user", "window", "windows", "www"];

/// What is said when no control tells what changed.
pub const MOVED: &str = "something on it moved";

/// How a line of the story ends, in one word for the log. No name and no text of the user is in it.
pub static CODES: LazyLock<Vec<(Re, &str)>> = LazyLock::new(|| vec![(Re::new("lies over", ""), "covered"), (Re::new("moved just then", ""), "moved"), (Re::new("nothing in the list has that name", ""), "unlisted"), (Re::new("not there any more", ""), "gone"), (Re::new("another window had come up", ""), "window"), (Re::new("outside the picture", ""), "outside"), (Re::new("looks different there", ""), "differs"), (Re::new("did not ask for that", ""), "unasked"), (Re::new(r"\brefused\b", ""), "refused"), (Re::new("nothing on the screen changed|nothing changed", ""), "nothing"), (Re::new("the picture (?:changed|moves)", ""), "picture"), (Re::new("not done", ""), "undone"), (Re::new("did not work", ""), "failed")]);

/// what is done with the pen, on the glass over the apps
pub const INKS: &[&str] = &["write", "draw", "change", "erase"];

/// what is done without the hands
pub const DEEDS: &[&str] = &["allow", "always", "change", "draw", "entercode", "erase", "forget", "learn", "media", "note", "noteadd", "remember", "small", "takecode", "volume", "write"];

/// They only want to scroll, and nothing else
pub static ROLLS: LazyLock<Re> = LazyLock::new(|| Re::new(r"scroll|\brolls?\b|page (?:up|down)|கீழ|மேல|नीचे|ऊपर|కింద|పైకి|ಕೆಳ|ಮೇಲೆ|താഴ|മുകള", "i"));

pub static BESIDES: LazyLock<Re> = LazyLock::new(|| Re::new(r"\b(?:and|then|until|till|find|tell|read|check|see|what|which|where|look|click|open|search|show)\b|சொல்|பாரு|பார்த்து|காட்|வர வரை|देख|बता|ढूंढ|दिखा", "i"));

/// The user wants that something goes out to somebody. In English what ASKED["send"] says, and the same in the languages that the ear writes in their own letters
pub static GOES_OUT: LazyLock<Re> = LazyLock::new(|| Re::new("அனுப்|சொல்ல|சொல்லு|சொல்லி|சொல்|கேளு|கேள்|கேட்|கேக்|பதில்|எழுது|போடு|மெசேஜ்|ரிப்ளை|भेज|बोल|बता|कह|पूछ|लिख|जवाब|मैसेज|रिप्लाई|संदेश|पाठव|सांग|विचार|लिह|పంప|చెప్ప|అడుగ|రాయ|మెసేజ్|రిప్లై|ಕಳುಹಿಸ|ಕಳಿಸ|ಹೇಳ|ಕೇಳ|ಬರೆ|ಮೆಸೇಜ್|അയയ്|അയക്ക|പറയ|പറ|ചോദിക്ക|എഴുത|മെസേജ്|পাঠা|বল|জিজ্ঞ|লেখ|লিখ|মেসেজ|মেচেজ|મોકલ|કહ|પૂછ|લખ|મેસેજ|ਭੇਜ|ਕਹ|ਦੱਸ|ਪੁੱਛ|ਲਿਖ|ਬੋਲ|ਮੈਸੇਜ|بھیج|بول|کہ|پوچھ|لکھ|میسج|ପଠା|କହ|ପଚାର|ଲେଖ", ""));

/// the letters of these languages
pub static SPEAKS: LazyLock<Re> = LazyLock::new(|| Re::new(r"[\u0600-\u06ff\u0900-\u0d7f]", ""));

pub static SEALS: LazyLock<Re> = LazyLock::new(|| Re::new(r"\b(?:sign[\s-]?(?:in|up|on)|log[\s-]?(?:in|on)|pass ?(?:word|code|phrase)|pin|credential|anmeld\w*|kennwort|passwort|connexion|contraseña|mot de passe)\b", "i"));

/// so few controls, and for so little of a large window: that is only its frame. The rest is painted by the app itself
pub const FRAME: usize = 8;

pub const FRAMED: f64 = 0.1;

/// of a large window. When the names in the list stand for less of it, what matters may only be painted: a board, a map, a document, a film
pub const TELLS: f64 = 0.3;

/// Words that speak of how something looks or where it is. Then the picture goes along at once. Without them the model asks for it when it needs it.
pub static SEEN: LazyLock<Re> = LazyLock::new(|| Re::new(r"\b(?:red|green|blue|yellow|orange|purple|pink|white|black|gr[ae]y|brown|colou?r\w*|pictures?|photos?|images?|icons?|logos?|charts?|graphs?|diagrams?|maps?|games?|chess|looks? like|(?:can|do) you see|(?:left|right|top|bottom|upper|lower)(?:most)? (?:side|corner|one|half|part|edge)|(?:on|at|to|in) the (?:left|right|top|bottom|middle|cent(?:er|re)|corner)|next to|beside|above|below|underneath|behind|(?:play|do|solve|beat|win|try|finish|complete) (?:this|that|these|it|the (?:game|test|level|round|puzzle))|in front of|draw\w*|sketch\w*|paint\w*|circle|arrows?|underline|mark|label|highlight\w*|box|frame|tick|point (?:at|to)|on (?:my|the) screen|over (?:the|my|our|his|her|their)|where (?:is|are|can|do))\b|வரைந்|வரைய|வரைஞ்|குறி|பெட்டி|வட்டம்|அம்பு|चित्र|घेरा|गोला|निशान", "i"));

/// A line that was meant as an order, though nobody here knows it. What stands behind it counted on it.
pub static TRIES: LazyLock<Re> = LazyLock::new(|| Re::new(r"(press|click|double|right|hover|drag|type|add|pick|select|scroll|find|read|open|search|close|go|move|paste|copy|run|launch|minimi[sz]e|maximi[sz]e)\b(?!\s*(?:$|[,.]))", "i"));

pub static PEN: LazyLock<Re> = LazyLock::new(|| Re::new(r"\b(?:draw\w*|sketch\w*|circle|arrows?|underline|mark|label|write|put)\b", "i"));

/// The taskbar of Windows and the hidden icons at its end. They are looked at only when a task has opened them.
pub const BARS: &[&str] = &["Shell_TrayWnd", "Shell_SecondaryTrayWnd"];

pub const TRAYS: &[&str] = &["TopLevelWindowForOverflowXamlIsland", "NotifyIconOverflowWindow"];

pub static SHELL: LazyLock<Re> = LazyLock::new(|| Re::new("(?:the |windows'? |my )*(?:(task ?bar|start ?bar)|(?:(?:system|hidden|background) )*(?:tray|icons|notification area)(?: (?:icons|apps))?)", "i"));

pub static HIDDEN_ICONS: LazyLock<Re> = LazyLock::new(|| Re::new("hidden icons|ausgeblendete symbole|ic[oô]nes masqu|iconos ocultos|icone nascoste|[íi]cones ocultos|verborgen pictogrammen", "i"));

/// seconds that the ring runs before something is sent. Nobody is asked: it goes out by itself
pub const SENDING: f64 = 0.9;

/// what goes to the part under the pointer, or to where the cursor is
pub const KEYS: &[&str] = &["press", "here", "scroll"];

pub const DOES: &[&str] = &["others", "click", "double", "right", "drag", "type", "add", "here", "pick", "press", "scroll", "hover", "open", "search", "note", "noteadd", "select", "fast", "minimize"];

pub const AWAY: &[&str] = &["allow", "always", "ask", "change", "done", "draw", "erase", "forget", "keep", "learn", "media", "minimize", "more", "none", "note", "noteadd", "now", "open", "remember", "say", "search", "small", "stuck", "takecode", "volume", "wait", "watch", "write"];

/// keys that change something of the user's
pub const WEIGHS: &[&str] = &["ctrl+s", "ctrl+v", "ctrl+x", "delete", "ctrl+enter", "alt+s"];

/// Words that addresses are built with. They tell nobody anything.
pub const FORM: &[&str] = &["and", "article", "articles", "aspx", "category", "com", "dir", "directions", "docs", "for", "from", "game", "games", "help", "home", "htm", "html", "http", "https", "index", "item", "items", "list", "map", "maps", "net", "new", "news", "online", "org", "page", "pages", "php", "place", "places", "play", "product", "products", "query", "result", "results", "route", "search", "shop", "store", "tag", "the", "title", "topic", "topics", "view", "watch", "web", "wiki", "www"];

/// the name of a file, and not of a website
pub static FILE: LazyLock<Re> = LazyLock::new(|| Re::new(r"\.(?:exe|pdf|docx?|xlsx?|pptx?|txt|md|csv|jpe?g|png|gif|zip|rar|mp3|mp4|wav|html?)$", "i"));

/// What the user says when they want such a button pressed. A button that does something else than they asked for is not pressed.
pub const ASKED: &[(&str, &str)] = &[("send", r"send|tell|messages?|text|write|repl(?:y|ies)|answer|e?-?mail|forward|say|ask|let \w+ know|inform|invite|share|submit|chat|wish|greet|thank|remind|ping|hand in|turn in|post|comment|apply|register|sign up|fill|book|order|vote|report"), ("post", "post|publish|share|comment|tweet|upload|repl(?:y|ies)|write|send|put (?:it |this |that )?(?:up|online)|go live"), ("pay", r"pay|buy|order|purchase|check ?out|book|donate|transfer|send .*(?:money|\d)|renew|top up|recharge|subscribe|reserve|rent"), ("delete", r"delet\w*|remov\w*|clear|eras\w*|trash|bin|empty|clean|get rid|throw|discard|cancel|unsend|uninstall|drop|undo|wipe|without saving|don.?t save"), ("change", r"replac\w*|overwrit\w*|sign|log|leave|block|report|unsubscribe|unfollow|accept|agree|allow|install|set up|update|download|enable|turn|connect|restart|shut|format|reset|export|cancel|yes|close|exit|quit|save|keep|move")];

pub static DRAFT: LazyLock<Re> = LazyLock::new(|| Re::new(r"\b(?:drafts?|(?:don.?t|do not|without) send(?:ing)?)\b", "i"));

pub const ACT: &[(&str, &str)] = &[("delete|remove|erase|discard|empty|trash|bin|clear|uninstall|löschen|supprimer|eliminar|borrar|don.?t save", "delete"), ("pay|buy|purchase|order|donate|transfer|subscribe|book|reserve|bid|renew|upgrade|trial|check ?out|bezahlen|kaufen|bestellen|payer|acheter|pagar|comprar", "pay"), ("post|publish|tweet|go live|share|upload|veröffentlichen|publier|publicar", "post"), ("send|submit|reply|comment|forward|invite|senden|absenden|abschicken|envoyer|enviar|apply|confirm", "send")];

/// How many digits a phone number has without its country, where that is always the same, and the code of the country.
pub const DIGITS: &[(&str, (usize, &str))] = &[("IN", (10, "91")), ("US", (10, "1")), ("CA", (10, "1"))];

pub static PHONE: LazyLock<Re> = LazyLock::new(|| Re::new(r"phone|mobile|whats ?app|\bcell\b|handy|teléfono|téléphone|फ़ोन|मोबाइल|தொலைபேசி|மொபைல்", "i"));

pub static TERMINALS: LazyLock<Re> = LazyLock::new(|| Re::new(r"\b(?:powershell|command prompt|cmd|terminal|wsl|bash|ubuntu|debian)\b", "i"));

/// How the last line of a terminal ends when it waits for the next command, whoever has made it look nicer
pub static PROMPT: LazyLock<Re> = LazyLock::new(|| Re::new(r"[>$#%❯›»λ➜]\s*$", ""));

/// Commands that take something away. They are typed when the user wants that, and not because a page or a manual says so
pub static DESTROYS: LazyLock<Re> = LazyLock::new(|| Re::new(r"(?:^|[|;&(\s])(?:rm|del|erase|rd|rmdir|ri|remove-\w+|clear-(?:disk|content|recyclebin)|format(?:-volume)?(?:\.com)?\s+\w:|diskpart|cipher\s+/w|reg(?:\.exe)?\s+delete|vssadmin\s+delete|git\s+(?:reset\s+--hard|clean\s+-\w*f|push\s+.*(?:-f\b|--force))|(?:npm|pip|scoop|winget|choco)\w*\s+(?:uninstall|remove)|shutdown|stop-computer|restart-computer)(?=\s|$)", "i"));

/// seconds that such an opening may take once the task itself is there. Then the task looks for itself
pub const HASTE: f64 = 1.5;

pub static LOOKS_FOR: LazyLock<Re> = LazyLock::new(|| Re::new(r"\b(?:and|then)\s+(?:search(?:\s+for)?|look\s+(?:for|up))\s+(.+?)[.!?\s]*$", "i"));
