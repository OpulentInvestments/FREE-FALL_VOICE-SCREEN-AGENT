//! The languages that can be spoken, each mixed with English as people do, and the few commands in them that need no model.
//!
//! "Notepad open करो" and "YouTube తెరువు" become the English commands that the fixed rules know. Everything else is
//! understood by the model, which gets the user's own words. Which language is chosen does not matter here: the words
//! themselves tell. Tamil has a file of its own.

use std::sync::LazyLock;

use xenode_py::{Caps, Re, Str, re, re::escape, text::normal};

use crate::tamil;
pub use crate::tamil::signs;

macro_rules! some {
    ($($way:expr),* $(,)?) => {
        Re::new(&format!("(?:{})", [$($way.to_string()),*].join("|")), "i")
    };
}

/// code: (its name, how its speakers write it). They all share one ear (indic_ear.py).
pub const LANGUAGES: &[(&str, &[&str])] = &[
    ("en", &["English", "English"]),
    ("ta", &["Tamil", "தமிழ்"]),
    ("hi", &["Hindi", "हिन्दी"]),
    ("te", &["Telugu", "తెలుగు"]),
    ("kn", &["Kannada", "ಕನ್ನಡ"]),
    ("ml", &["Malayalam", "മലയാളം"]),
    ("bn", &["Bengali", "বাংলা"]),
    ("mr", &["Marathi", "मराठी"]),
    ("gu", &["Gujarati", "ગુજરાતી"]),
    ("pa", &["Punjabi", "ਪੰਜਾਬੀ"]),
    ("ur", &["Urdu", "اردو"]),
    ("or", &["Odia", "ଓଡ଼ିଆ"]),
    ("as", &["Assamese", "অসমীয়া"]),
    ("ne", &["Nepali", "नेपाली"]),
    ("bho", &["Bhojpuri", "भोजपुरी"]),
    ("mai", &["Maithili", "मैथिली"]),
    ("hne", &["Chhattisgarhi", "छत्तीसगढ़ी"]),
    ("bgc", &["Haryanvi", "हरियाणवी"]),
    ("kok", &["Konkani", "कोंकणी"]),
    ("sd", &["Sindhi", "سنڌي"]),
    ("ks", &["Kashmiri", "کٲشُر"]),
    ("doi", &["Dogri", "डोगरी"]),
    ("sa", &["Sanskrit", "संस्कृतम्"]),
    ("mni", &["Manipuri", "ꯃꯩꯇꯩꯂꯣꯟ"]),
    ("sat", &["Santali", "ᱥᱟᱱᱛᱟᱲᱤ"]),
    ("brx", &["Bodo", "बर'"]),
    ("bhb", &["Bhili", "भीली"]),
];

/// The letters of these languages with the signs that stand on them. For Python many of the signs are no part of a word.
pub const LETTERS: &str = r"\u0600-\u060b\u060e-\u061a\u0620-\u06d3\u06d5-\u06ff\u0750-\u077f\u0900-\u0963\u0966-\u0dff\u1c50-\u1c7d\uaae0-\uaaef\uaaf2-\uaaff\uabc0-\uabea\uabec-\uabff";

pub static OTHER: LazyLock<Re> = LazyLock::new(|| Re::new(&format!("[{LETTERS}]"), ""));

/// what ends a sentence there
pub const STOPS: &str = "।॥۔؟،॰᱾᱿꯫";

pub static END: LazyLock<String> = LazyLock::new(|| format!(r"(?=$|[\s,.!?{STOPS}])"));

pub static DO: LazyLock<String> = LazyLock::new(|| {
    words(
        "करो|करें|करे|कर दो|करदो|कर दे|कर दीजिए|कीजिए|कीजिये|करिए|करना|कर|చేయి|చెయ్యి|చేయండి|చెయ్యండి|చెయ్|చేయ్|చేసేయ్|చేసేయి|చేసేయండి|ಮಾಡು|ಮಾಡಿ|ಮಾಡಿರಿ|ಮಾಡಿಬಿಡು|ಮಾಡಿಬಿಡಿ|ചെയ്യൂ|ചെയ്യ്|ചെയ്യുക|ചെയ്യണം|ചെയ്യു|করো|করুন|কর|করে দাও|করে দিন|করে দে|करा|करून दे|करून द्या|કરો|કર|કરી દો|કરી આપો|કરજો|ਕਰੋ|ਕਰ|ਕਰ ਦਿਓ|ਕਰ ਦੇ|ਕਰ ਦੋ|کرو|کریں|کر دو|کر دیں|کیجیے|کرنا|କର|କରନ୍ତୁ|କରିଦିଅ|କରି ଦିଅ|କରିଦିଅନ୍ତୁ|কৰক|কৰা|কৰি দিয়া|কৰি দিয়ক|गर|गर्नुहोस्|गर्नुस्|गरिदेऊ|गर्नू",
    )
});

pub static DID: LazyLock<String> = LazyLock::new(|| {
    words(
        "करके|कर के|करकर|చేసి|ಮಾಡಿ|ചെയ്ത്|ചെയ്തിട്ട്|করে|করেই|करून|કરીને|કરી ને|ਕਰਕੇ|ਕਰ ਕੇ|کرکے|کر کے|କରି|କରିକି|কৰি|गरेर",
    )
});

/// “করে দাও” is still “do it”
pub static GIVES: LazyLock<String> =
    LazyLock::new(|| words("দাও|দিন|দে|দিও|दे|द्या|ଦିଅ|ଦିଅନ୍ତୁ|দিয়া|দিয়ক|દો|આપો|ਦਿਓ|ਦੇ|दो|दीजिए|دو|دیں"));

pub static OPENS: LazyLock<String> = LazyLock::new(|| {
    words(
        "खोलो|खोलें|खोले|खोल दो|खोलिए|खोल|తెరువు|తెరవండి|తెరవు|ತೆರೆ|ತೆರೆಯಿರಿ|ತೆಗೆ|ತೆರೆಯಿ|തുറക്കൂ|തുറക്ക്|തുറക്കുക|খোলো|খুলুন|খোল|খুলে দাও|उघड|उघडा|ખોલો|ખોલ|ਖੋਲ੍ਹੋ|ਖੋਲੋ|ਖੋਲ੍ਹ|ਖੋਲ|کھولو|کھولیں|کھول دو|ଖୋଲ|ଖୋଲନ୍ତୁ|খোলক|খোলা|खोल्नुहोस्|खोल्नुस्",
    )
});

pub static OPENED: LazyLock<String> = LazyLock::new(|| {
    words("खोलकर|खोल कर|खोलके|खोल के|తెరిచి|ತೆರೆದು|തുറന്ന്|খুলে|उघडून|ખોલીને|ਖੋਲ੍ਹ ਕੇ|ਖੋਲ ਕੇ|کھول کر|खोलेर|খুলি|ଖୋଲି")
});

pub static OBJECT: LazyLock<String> = LazyLock::new(|| {
    format!(
        r"(?:[-\s]?{})?",
        words("को|ని|ను|ಅನ್ನು|ನ್ನು|ನ|നെ|എ|টা|টি|ला|ને|ਨੂੰ|کو|କୁ|ଟା|খন|টো|लाई")
    )
});

pub static AND: LazyLock<String> = LazyLock::new(|| {
    words(
        "और|फिर|और फिर|ఆ తర్వాత|తర్వాత|మరియు|ಮತ್ತು|ಆಮೇಲೆ|ನಂತರ|പിന്നെ|എന്നിട്ട്|আর|এবং|তারপর|आणि|मग|અને|પછી|ਅਤੇ|ਤੇ|ਫਿਰ|اور|پھر|ଓ|ଏବଂ|ତାପରେ|আৰু|তাৰপিছত|र|अनि|and|then|and then",
    )
});

pub static THIS: LazyLock<String> = LazyLock::new(|| {
    words(
        "इसे|इसको|इस|यह|ये|దీన్ని|దీనిని|ఇది|ಇದನ್ನು|ಇದು|ഇത്|ഇതിനെ|এটা|এটি|এটাকে|हे|याला|આ|આને|ਇਸਨੂੰ|ਇਸ ਨੂੰ|ਇਹ|اسے|اس کو|یہ|ଏହାକୁ|ଏଇଟା|এইটো|এইখন|यो|यसलाई|this|this window|यह window|इस window को",
    )
});

pub static YES: LazyLock<String> = LazyLock::new(|| {
    words(
        "हाँ|हां|जी|जी हाँ|जी हां|ठीक है|बिल्कुल|सही है|అవును|సరే|ఔను|అలాగే|ಹೌದು|ಸರಿ|ಆಯ್ತು|അതെ|ശരി|ആയിക്കോട്ടെ|হ্যাঁ|হ্যা|ঠিক আছে|हो|होय|ठीक आहे|बरं|હા|હાં|ઠીક છે|બરાબર|ਹਾਂ|ਹਾਂ ਜੀ|ਠੀਕ ਹੈ|ہاں|جی ہاں|جی|ٹھیک ہے|ହଁ|ଠିକ୍ ଅଛି|ଠିକ ଅଛି|হয়|हुन्छ|ठीक छ|हजुर",
    )
});

pub static SOUND: LazyLock<String> = LazyLock::new(|| {
    words(
        "volume|sound|the volume|आवाज़|आवाज|వాల్యూమ్|సౌండ్|శబ్దం|ಧ್ವನಿ|ಸೌಂಡ್|ശബ്ദം|আওয়াজ|সাউন্ড|અવાજ|ਆਵਾਜ਼|آواز|ଶବ୍ଦ|শব্দ",
    )
});

pub static SONG: LazyLock<String> = LazyLock::new(|| {
    words(
        "गाना|गाने|गीत|పాట|పాటలు|ಹಾಡು|പാട്ട്|গান|गाणं|गाणे|गाणी|ગીત|ગીતો|ਗਾਣਾ|ਗੀਤ|گانا|گانے|ଗୀତ|song|songs|music|म्यूजिक",
    )
});

pub static ONE: LazyLock<String> = LazyLock::new(|| {
    words(
        "एक|कोई|कोई भी|कोई अच्छा|एक अच्छा|ఒక|ఏదైనా|ఏదైనా ఒక|ಒಂದು|ಯಾವುದಾದರೂ|ഒരു|ഏതെങ്കിലും|একটা|কোনো|কোনো একটা|एखादं|कोणतंही|એક|કોઈ|ਇੱਕ|ਕੋਈ|ایک|کوئی|ଗୋଟେ|ଗୋଟିଏ|এটা|एउटा|कुनै|a|any|some",
    )
});

pub static PLAYS: LazyLock<String> = LazyLock::new(|| {
    format!(
        "(?:{}|play {DO})",
        words(
            "चलाओ|चला दो|बजाओ|बजा दो|लगाओ|लगा दो|పెట్టు|పెట్టండి|వేయి|వెయ్యి|ಹಾಕು|ಹಾಕಿ|വെക്കൂ|വയ്ക്കൂ|വെക്ക്|ഇടൂ|ഇട്|চালাও|বাজাও|চালান|लाव|लावा|वाजव|वाजवा|વગાડો|ચલાવો|ਚਲਾਓ|ਲਗਾਓ|ਵਜਾਓ|چلاؤ|بجاؤ|لگاؤ|ବଜାଅ|ଚଲାଅ|বজাওক|বজোৱা|बजाऊ|बजाउनुहोस्"
        ),
        DO = *DO
    )
});

pub static WRITES: LazyLock<String> = LazyLock::new(|| {
    format!(
        "(?:{}|(?:type|write|note) {DO})",
        words(
            "लिखो|लिखिए|लिखें|लिखते जाओ|लिख|రాయి|రాయండి|ಬರೆ|ಬರೆಯಿರಿ|ಬರಿ|എഴുതൂ|എഴുതുക|എഴുത്|লেখো|লিখো|লিখুন|लिही|लिहा|લખો|લખ|ਲਿਖੋ|لکھو|لکھیں|ଲେଖ|ଲେଖନ୍ତୁ|লিখক|लेख|लेख्नुहोस्"
        ),
        DO = *DO
    )
});

pub static SAYING: LazyLock<String> = LazyLock::new(|| {
    words(
        "मैं जो बोल रहा हूँ|मैं जो बोल रही हूँ|जो मैं बोल रहा हूँ|जो मैं बोल रही हूँ|मैं जो बोलूँ|मैं जो बोलूं|जो मैं बोलूँ|जो मैं बोलूं|मैं जो भी बोलूँ|मैं जो भी बोलूं|मैं जो कह रहा हूँ|मैं जो कह रही हूँ|जो मैं कह रहा हूँ|जो मैं कहूँ|मैं जो कहूँ|जो बोल रहा हूँ|जो बोलूं|నేను చెప్పేది|నేను చెప్పేదంతా|నేను చెప్తున్నది|నేను చెప్పింది|నేను మాట్లాడేది|ನಾನು ಹೇಳುವುದನ್ನು|ನಾನು ಹೇಳೋದನ್ನ|ನಾನು ಹೇಳೋದನ್ನು|ನಾನು ಹೇಳೋದು|ನಾನು ಮಾತಾಡೋದನ್ನ|ഞാൻ പറയുന്നത്|ഞാന്\u{200d} പറയുന്നത്|ഞാൻ പറയുന്നതൊക്കെ|আমি যা বলছি|আমি যা বলি|আমি যা বলব|मी जे बोलतोय|मी जे बोलतेय|मी बोलतोय ते|मी बोलतेय ते|मी जे बोलतो|मी जे सांगतो|હું જે બોલું|હું જે બોલું છું|હું જે કહું|હું બોલું|ਮੈਂ ਜੋ ਬੋਲ ਰਿਹਾ ਹਾਂ|ਮੈਂ ਜੋ ਬੋਲ ਰਹੀ ਹਾਂ|ਜੋ ਮੈਂ ਬੋਲਾਂ|ਮੈਂ ਜੋ ਬੋਲਾਂ|میں جو بول رہا ہوں|میں جو بول رہی ہوں|جو میں بول رہا ہوں|میں جو کہہ رہا ہوں|جو میں بولوں|ମୁଁ ଯାହା କହୁଛି|মই যি কৈ আছোঁ|মই যি কওঁ|म जे भन्छु|म जे बोल्छु|मैले भनेको",
    )
});

pub static THAT: LazyLock<String> = LazyLock::new(|| {
    format!(
        r"(?:[-\s,]+{})*",
        words("वो|वह|उसे|उसको|वही|सब|సో|అది|దాన్ని|ಅದನ್ನು|അത്|അതെല്ലാം|তা|সেটা|ते|તે|ਉਹ|وہ|اسے|ତାହା|সেয়া|त्यो|ని|ను")
    )
});

pub static SOFT: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(
            r"^(?:{}[\s,.!]+)+",
            words(
                "hey|ok|okay|please|freefall|free fall|प्लीज|प्लीज़|कृपया|ज़रा|थोड़ा|अभी|अब|अच्छा|सुनो|దయచేసి|కొంచెం|ఇప్పుడు|ప్లీజ్|ದಯವಿಟ್ಟು|ಸ್ವಲ್ಪ|ಈಗ|ಪ್ಲೀಸ್|ദയവായി|ഒന്ന്|ഇപ്പോൾ|പ്ലീസ്|দয়া করে|একটু|এখন|প্লিজ|जरा|आता|મહેરબાની કરીને|જરા|હવે|ਕਿਰਪਾ ਕਰਕੇ|ਜ਼ਰਾ|ਹੁਣ|براہ کرم|ذرا|پلیز|اب|ଦୟାକରି|ଟିକେ|অনুগ্ৰহ কৰি|অলপ|कृपया|अलि"
            )
        ),
        "i",
    )
});

pub static LAST: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(
            r"(?:[\s,]+{})+$",
            words(
                "please|now|प्लीज|प्लीज़|ना|न|जी|यार|भाई|अभी|ప్లీజ్|అండి|రా|ಪ್ಲೀಸ್|ಅಲ್ವಾ|പ്ലീസ്|প্লিজ|তো|ना|પ્લીઝ|ને|ਜੀ|پلیز|sir|bro"
            )
        ),
        "i",
    )
});

pub const LINKING: &[(&str, &str)] = &[
    ("copy", "copy this"),
    ("cut", "cut this"),
    ("close", "close this"),
    ("minimize", "minimize this"),
    ("minimise", "minimize this"),
    ("maximize", "maximize this"),
    ("maximise", "maximize this"),
    ("select", "select all"),
    ("zoom", "zoom in"),
    ("scroll", "scroll down"),
    ("back", "go back"),
    ("reload", "refresh"),
    ("pause", "pause the music"),
    ("resume", "resume the music"),
    ("send", "yes send it"),
];

pub static ENGLISH: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(
            r"(?:{THIS}\s+)?(stop|cancel|wait|continue|undo|redo|copy|paste|cut|select(?: all)?|refresh|reload|minimi[sz]e|maximi[sz]e|mute|unmute|zoom(?: in| out)?|scroll(?: down| up)?|close|go back|back|pause|resume|send|next song|new tab){OBJECT}\s+(?:open\s+)?{DO}",
            THIS = *THIS,
            OBJECT = *OBJECT,
            DO = *DO
        ),
        "i",
    )
});

pub static GO: LazyLock<String> = LazyLock::new(|| {
    words(
        "जाओ|चलो|जाइए|వెళ్ళు|వెళ్లు|వెళ్ళండి|పో|ಹೋಗು|ಹೋಗಿ|പോകൂ|പോ|പോകുക|যাও|যান|जा|જાઓ|જા|ਜਾਓ|جاؤ|جائیں|ଯାଅ|যাওক|जाऊ|जानुहोस्",
    )
});

pub const _DOWN: &str =
    "(?:క్రిందికి|താഴേക്ക്|కిందికి|కిందకి|ಕೆಳಗೆ|ਹੇਠਾਂ|नीचे|కింద|താഴെ|নিচে|নীচে|खाली|નીચે|ਥੱਲੇ|نیچے|ତଳକୁ|তললৈ|तल)";

pub const _UP: &str =
    "(?:മുകളിലേക്ക്|മേലേക്ക്|ಮೇಲಕ್ಕೆ|ଉପରକୁ|ওপৰলৈ|పైకి|ಮೇಲೆ|উপরে|ওপরে|ਉੱਪਰ|اوپر|माथि|ऊपर|పైన|ઉપર|ਉਪਰ|वर)";

pub static BITS: LazyLock<String> = LazyLock::new(|| {
    format!(
        r"(?:\s+{})*",
        words(
            "थोड़ा|और|थोड़ा और|కొంచెం|ఇంకా|ಸ್ವಲ್ಪ|ಇನ್ನೂ|കുറച്ച്|একটু|আরও|थोडा|अजून|થોડો|ਥੋੜ੍ਹਾ|تھوڑا|اور|ଟିକେ|অলপ|अलि"
        )
    )
});

pub static FIXED: LazyLock<Vec<(Re, &str)>> = LazyLock::new(|| {
    vec![
        (
            some![format!(
                r"dictation{OBJECT}\s+(?:(?:stop|end|off|finish) {DO}|{})",
                words(
                    "बंद करो|बंद कर दो|रोको|ఆపు|ఆపండి|ನಿಲ್ಲಿಸು|ನಿಲ್ಲಿಸಿ|നിർത്തൂ|നിർത്ത്|বন্ধ করো|থামাও|बंद कर|बंद करा|थांबव|બંધ કરો|ਬੰਦ ਕਰੋ|بند کرو|ବନ୍ଦ କର|বন্ধ কৰক|बन्द गर"
                ),
                OBJECT = *OBJECT,
                DO = *DO
            )],
            "stop dictation",
        ),
        (
            some![format!(
                r"dictation{OBJECT}\s+(?:(?:start|begin|on) {DO}|{})",
                words(
                    "शुरू करो|చాలు చేయి|మొదలుపెట్టు|ಶುರು ಮಾಡು|തുടങ്ങൂ|শুরু করো|सुरू कर|सुरू करा|શરૂ કરો|ਸ਼ੁਰੂ ਕਰੋ|شروع کرو|ଆରମ୍ଭ କର|আৰম্ভ কৰক|सुरु गर"
                ),
                OBJECT = *OBJECT,
                DO = *DO
            )],
            "start dictation",
        ),
        (
            some![format!(
                r"{SAYING}{THAT}\s+{WRITES}",
                SAYING = *SAYING,
                THAT = *THAT,
                WRITES = *WRITES
            )],
            "type what i am saying",
        ),
        (
            some![words(
                "एक मिनट|एक मिनट रुको|थोड़ा रुको|ज़रा रुको|ठहरो|इंतज़ार करो|एक सेकंड|ఒక నిమిషం|ఒక్క నిమిషం|ఆగు|ఆగండి|ఉండు|ఉండండి|ಒಂದು ನಿಮಿಷ|ತಡಿ|ತಾಳು|ಇರು|ಇರಿ|ഒരു മിനിറ്റ്|നിൽക്കൂ|നിൽക്ക്|കാത്തിരിക്കൂ|এক মিনিট|একটু দাঁড়াও|দাঁড়াও|দাঁড়ান|অপেক্ষা করো|एक मिनिट|जरा थांब|थोडं थांब|એક મિનિટ|ઊભા રહો|થોભો|રાહ જુઓ|ਇੱਕ ਮਿੰਟ|ਠਹਿਰੋ|ایک منٹ|ٹھہرو|انتظار کرو|ଗୋଟେ ମିନିଟ୍|ଟିକେ ରୁହ|ରୁହ|ଅପେକ୍ଷା କର|ৰ'ব|অলপ ৰ'ব|एक मिनेट|पर्ख|पर्खनुहोस्|एकछिन"
            )],
            "wait",
        ),
        (
            some![words(
                "रुको|रुक जाओ|रुकिए|रुक|बंद करो|बंद कर दो|बस|बस करो|रोको|रोक दो|सब बंद करो|ఆపు|ఆపండి|ఆపేయ్|ఆపెయ్యి|ఆపేయి|చాలు|ನಿಲ್ಲಿಸು|ನಿಲ್ಲಿಸಿ|ನಿಲ್ಲು|ಸಾಕು|നിർത്തൂ|നിർത്ത്|നിർത്തുക|മതി|থামো|থামুন|থাম|বন্ধ করো|বন্ধ করুন|थांब|थांबा|थांबव|थांबवा|बंद कर|बंद करा|पुरे|રોકો|રોક|બંધ કરો|બંધ કર|બસ|અટકો|ਰੁਕੋ|ਰੁਕ ਜਾਓ|ਰੋਕੋ|ਬੰਦ ਕਰੋ|ਬੱਸ|رکو|رک جاؤ|روکو|بند کرو|بس|ବନ୍ଦ କର|ବନ୍ଦ କରନ୍ତୁ|ଅଟକ|ଅଟକନ୍ତୁ|বন্ধ কৰক|বন্ধ কৰা|ৰখাওক|ৰওক|रोक|रोक्नुहोस्|बन्द गर|बन्द गर्नुहोस्|पुग्यो|रुक्नुहोस्"
            )],
            "stop",
        ),
        (
            some![words(
                "छोड़ो|छोड़ दो|रहने दो|వదిలేయ్|వదిలెయ్యి|ಬಿಡು|ಬಿಟ್ಟುಬಿಡು|വിട്ടേക്ക്|ছেড়ে দাও|বাদ দাও|सोडून दे|जाऊ दे|રહેવા દો|છોડો|ਰਹਿਣ ਦਿਓ|ਛੱਡੋ|چھوڑو|رہنے دو|ଛାଡ|এৰি দিয়ক|छोड"
            )],
            "cancel",
        ),
        (
            some![words(
                "जारी रखो|जारी रखें|चालू रखो|आगे बढ़ो|కొనసాగించు|కొనసాగించండి|ಮುಂದುವರಿಸು|ಮುಂದುವರಿಸಿ|തുടരൂ|തുടരുക|চালিয়ে যাও|চালিয়ে যান|चालू ठेव|चालू ठेवा|पुढे चालू ठेव|सुरू ठेवा|ચાલુ રાખો|ਜਾਰੀ ਰੱਖੋ|جاری رکھو|جاری رکھیں|ଜାରି ରଖ|চলাই যাওক|जारी राख|जारी राख्नुहोस्"
            )],
            "continue",
        ),
        (
            some![format!(
                r"(?:(?:{YES}|yes)[\s,]+)?{}",
                words(
                    "भेजो|भेज दो|भेजें|भेज दीजिए|పంపు|పంపండి|పంపించు|పంపించండి|ಕಳುಹಿಸು|ಕಳುಹಿಸಿ|ಕಳಿಸು|ಕಳಿಸಿ|അയക്കൂ|അയയ്ക്കൂ|അയക്ക്|পাঠাও|পাঠিয়ে দাও|পাঠান|पाठव|पाठवा|મોકલો|મોકલી દો|ਭੇਜੋ|ਭੇਜ ਦਿਓ|بھیجو|بھیج دو|ପଠାଅ|ପଠାନ୍ତୁ|পঠাওক|পঠিয়াওক|पठाऊ|पठाउनुहोस्"
                ),
                YES = *YES
            )],
            "yes send it",
        ),
        (
            some![words(
                "मत भेजो|मत भेजना|పంపకు|పంపవద్దు|పంపొద్దు|ಕಳುಹಿಸಬೇಡ|ಕಳಿಸಬೇಡ|ಕಳುಹಿಸಬೇಡಿ|അയക്കരുത്|അയക്കണ്ട|পাঠিও না|পাঠাবে না|पाठवू नको|पाठवू नकोस|મોકલશો નહીં|ન મોકલો|ਨਾ ਭੇਜੋ|مت بھیجو|ପଠାଅ ନାହିଁ|নপঠাব|नपठाऊ"
            )],
            "dont send it",
        ),
        (
            some![format!(
                r"{YES}(?:[\s,]+(?:{YES}|{DO}))*",
                YES = *YES,
                DO = *DO
            )],
            "yes",
        ),
        (
            some![words(
                "नहीं|नही|ना|नहीं नहीं|मत करो|नहीं चाहिए|వద్దు|కాదు|లేదు|చేయొద్దు|చేయవద్దు|ಬೇಡ|ಇಲ್ಲ|ಅಲ್ಲ|ಮಾಡಬೇಡ|ಬೇಡಿ|വേണ്ട|ഇല്ല|അല്ല|ചെയ്യരുത്|না|লাগবে না|করো না|না না|नाही|नको|नकोस|करू नकोस|ના|નહીં|નહિ|નથી|ਨਹੀਂ|ਨਾ|نہیں|نہ|مت کرو|ନା|ନାହିଁ|ଦରକାର ନାହିଁ|নহয়|নালাগে|নাই|होइन|छैन|पर्दैन|नगर"
            )],
            "no",
        ),
        (
            some![format!(
                "{}(?: {DO})?",
                words(
                    "फिर से|दोबारा|एक बार और|మళ్ళీ|మళ్లీ|ಮತ್ತೆ|ಇನ್ನೊಮ್ಮೆ|വീണ്ടും|ഒന്നുകൂടി|আবার|पुन्हा|परत|ફરીથી|ફરી|ਦੁਬਾਰਾ|ਫਿਰ ਤੋਂ|دوبارہ|پھر سے|ପୁଣି|আকৌ|फेरि"
                ),
                DO = *DO
            )],
            "do it again",
        ),
        (
            some![
                format!(r"{_DOWN}\s+(?:scroll(?: {DO})?|{GO})", DO = *DO, GO = *GO),
                format!("scroll {_DOWN}(?: {DO})?", DO = *DO)
            ],
            "scroll down",
        ),
        (
            some![
                format!(r"{_UP}\s+(?:scroll(?: {DO})?|{GO})", DO = *DO, GO = *GO),
                format!("scroll {_UP}(?: {DO})?", DO = *DO)
            ],
            "scroll up",
        ),
        (
            some![format!(
                r"{SOUND}{OBJECT}{BITS}\s+(?:{}|(?:up|increase|high) {DO})",
                words(
                    "बढ़ाओ|बढ़ा दो|तेज़ करो|ज़्यादा करो|పెంచు|పెంచండి|ಹೆಚ್ಚಿಸು|ಜಾಸ್ತಿ ಮಾಡು|ಜಾಸ್ತಿ ಮಾಡಿ|കൂട്ടൂ|കൂട്ട്|বাড়াও|বাড়ান|वाढव|वाढवा|વધારો|ਵਧਾਓ|بڑھاؤ|بڑھا دو|ବଢାଅ|বঢ়াওক|बढाऊ"
                ),
                SOUND = *SOUND,
                OBJECT = *OBJECT,
                BITS = *BITS,
                DO = *DO
            )],
            "volume up",
        ),
        (
            some![format!(
                r"{SOUND}{OBJECT}{BITS}\s+(?:{}|(?:down|reduce|decrease|low|less) {DO})",
                words(
                    "कम करो|कम कर दो|घटाओ|धीमा करो|తగ్గించు|తగ్గించండి|ಕಡಿಮೆ ಮಾಡು|ಕಡಿಮೆ ಮಾಡಿ|കുറയ്ക്കൂ|കുറക്കൂ|കുറയ്ക്ക്|কমাও|কমান|कमी कर|कमी करा|ઘટાડો|ઓછો કરો|ਘਟਾਓ|ਘੱਟ ਕਰੋ|کم کرو|کم کر دو|କମାଅ|কমাওক|घटाऊ|कम गर"
                ),
                SOUND = *SOUND,
                OBJECT = *OBJECT,
                BITS = *BITS,
                DO = *DO
            )],
            "volume down",
        ),
        (
            some![format!(
                "{} {SONG}(?: {PLAYS})?",
                words(
                    "अगला|अगली|తర్వాత|తర్వాతి|ಮುಂದಿನ|അടുത്ത|পরের|पुढचं|पुढचे|पुढील|આગલું|ਅਗਲਾ|اگلا|ପରବର୍ତ୍ତୀ|পিছৰ|अर्को|next"
                ),
                SONG = *SONG,
                PLAYS = *PLAYS
            )],
            "next song",
        ),
        (
            some![format!(
                "{} {SONG}(?: {PLAYS})?",
                words(
                    "पिछला|పోయిన|ముందు|ಹಿಂದಿನ|മുമ്പത്തെ|আগের|मागचं|मागील|પાછલું|ਪਿਛਲਾ|پچھلا|ପୂର୍ବ|আগৰ|अघिल्लो|previous"
                ),
                SONG = *SONG,
                PLAYS = *PLAYS
            )],
            "previous song",
        ),
        (
            some![format!(
                r"(?:{THIS} )?{SONG}{OBJECT}\s+(?:{}|(?:stop|pause) {DO})",
                words(
                    "रोको|रोक दो|बंद करो|बंद कर दो|ఆపు|ఆపండి|ನಿಲ್ಲಿಸು|ನಿಲ್ಲಿಸಿ|നിർത്തൂ|നിർത്ത്|থামাও|বন্ধ করো|थांबव|बंद कर|बंद करा|બંધ કરો|રોકો|ਬੰਦ ਕਰੋ|ਰੋਕੋ|روکو|بند کرو|ବନ୍ଦ କର|বন্ধ কৰক|रोक|बन्द गर"
                ),
                THIS = *THIS,
                SONG = *SONG,
                OBJECT = *OBJECT,
                DO = *DO
            )],
            "pause the music",
        ),
        (
            some![format!(
                r"{THIS}\s+(?:{}|close {DO})",
                words(
                    "बंद करो|बंद कर दो|मूसेय्|మూసివేయి|మూసేయ్|మూసేయి|ముయ్యి|ಮುಚ್ಚು|ಮುಚ್ಚಿ|അടയ്ക്കൂ|അടക്കൂ|അടയ്ക്ക്|বন্ধ করো|বন্ধ করুন|बंद कर|बंद करा|બંધ કરો|ਬੰਦ ਕਰੋ|بند کرو|ବନ୍ଦ କର|বন্ধ কৰক|बन्द गर"
                ),
                THIS = *THIS,
                DO = *DO
            )],
            "close this",
        ),
        (
            some![format!(
                "{} (?:{GO}|{DO})",
                words(
                    "पीछे|वापस|వెనక్కి|ಹಿಂದೆ|ಹಿಂದಕ್ಕೆ|പിന്നോട്ട്|തിരികെ|পিছনে|ফিরে|मागे|પાછળ|પાછા|ਪਿੱਛੇ|ਵਾਪਸ|پیچھے|واپس|ପଛକୁ|পিছলৈ|पछाडि|back"
                ),
                GO = *GO,
                DO = *DO
            )],
            "go back",
        ),
    ]
});

/// never a word of the other language: "YouTube मत खोलो" says not to
pub const NAME: &str = r"(?P<name>[A-Za-z0-9][A-Za-z0-9\u00c0-\u024f .+&'’_-]{0,40}?)";

pub static OPEN: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(
            r"{NAME}{OBJECT}\s+(?:(?:open|start|launch)\s+{DO}|{OPENS})",
            OBJECT = *OBJECT,
            DO = *DO,
            OPENS = *OPENS
        ),
        "i",
    )
});

pub static THEN: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(
            r"{NAME}{OBJECT}\s+(?:(?:(?:open|start|launch)\s+{DID}|{OPENED})(?!\s+{GIVES}{END})|(?:(?:open|start|launch)\s+{DO}|{OPENS})[\s,.]+{AND}){END}[\s,]*(?P<rest>.*)",
            OBJECT = *OBJECT,
            DID = *DID,
            OPENED = *OPENED,
            GIVES = *GIVES,
            END = *END,
            DO = *DO,
            OPENS = *OPENS,
            AND = *AND
        ),
        "is",
    )
});

pub static SONGS: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(
            r"(?:{ONE}\s+)*{SONG}{OBJECT}\s+{PLAYS}",
            ONE = *ONE,
            SONG = *SONG,
            OBJECT = *OBJECT,
            PLAYS = *PLAYS
        ),
        "i",
    )
});

pub static PLAY: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(
            r"(?P<song>[A-Za-z0-9][^{LETTERS}]*?)(?:[-\s]+{SONG})?{OBJECT}\s+{PLAYS}",
            SONG = *SONG,
            OBJECT = *OBJECT,
            PLAYS = *PLAYS
        ),
        "i",
    )
});

pub static QUESTIONS: LazyLock<String> = LazyLock::new(|| {
    words(
        "क्या|कैसे|कैसा|कैसी|कहाँ|कहां|कौन|कब|क्यों|कितना|कितने|ఏమిటి|ఏంటి|ఎలా|ఎక్కడ|ఎవరు|ఎప్పుడు|ఎందుకు|ఎంత|ಏನು|ಹೇಗೆ|ಎಲ್ಲಿ|ಯಾರು|ಯಾವಾಗ|ಯಾಕೆ|ಎಷ್ಟು|എന്ത്|എന്താണ്|എങ്ങനെ|എവിടെ|ആര്|എപ്പോൾ|എത്ര|কী|কি|কেমন|কীভাবে|কোথায়|কে|কখন|কেন|কত|काय|कसं|कसा|कुठे|कोण|कधी|किती|શું|કેવી|કેમ|ક્યાં|કોણ|ક્યારે|કેટલું|ਕੀ|ਕਿਵੇਂ|ਕਿੱਥੇ|ਕੌਣ|ਕਦੋਂ|کیا|کیسے|کہاں|کون|کب|کیوں|کتنا|କଣ|କ'ଣ|କେମିତି|କେଉଁଠି|କିଏ|কেনেকৈ|ক'ত|কোন|के|कसरी|कति",
    )
});

pub static VERBS: LazyLock<String> = LazyLock::new(|| {
    words(
        "दिखाओ|बताओ|पढ़ो|सुनाओ|ढूंढो|ढूँढो|खोजो|भेजो|చూపించు|చెప్పు|చదువు|వెతుకు|పంపు|ತೋರಿಸು|ಹೇಳು|ಓದು|ಹುಡುಕು|ಕಳುಹಿಸು|കാണിക്കൂ|പറയൂ|വായിക്കൂ|തിരയൂ|അയക്കൂ|দেখাও|বলো|পড়ো|খোঁজো|পাঠাও|दाखव|सांग|वाच|शोध|पाठव|બતાવો|કહો|વાંચો|શોધો|મોકલો|ਦਿਖਾਓ|ਦੱਸੋ|ਪੜ੍ਹੋ|ਲੱਭੋ|دکھاؤ|بتاؤ|پڑھو|ڈھونڈو|ଦେଖାଅ|କୁହ|ପଢ|ଖୋଜ|দেখুৱাওক|কওক|পঢ়ক|বিচাৰক|देखाऊ|भन|पढ|खोज",
    )
});

pub static WANTS_: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(
            r"(?:^|[\s,.])(?:{DO}|{OPENS}|{PLAYS}|{WRITES}|{VERBS}|{QUESTIONS}){END}",
            DO = *DO,
            OPENS = *OPENS,
            PLAYS = *PLAYS,
            WRITES = *WRITES,
            VERBS = *VERBS,
            QUESTIONS = *QUESTIONS,
            END = *END
        ),
        "i",
    )
});

pub static GOES_ON_: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(
            r"(?:^|\s)(?:{DID}|{OPENED}|{AND}|{})[\s.,…]*$",
            words("लेकिन|मगर|कि|మరియు|కానీ|అంటే|ಆದರೆ|പക്ഷേ|কিন্তু|पण|પણ|ਪਰ|لیکن|କିନ୍ତୁ|तर"),
            DID = *DID,
            OPENED = *OPENED,
            AND = *AND
        ),
        "",
    )
});

pub static MY: LazyLock<String> = LazyLock::new(|| {
    words(
        "मेरा|मेरी|मेरे|నా|ನನ್ನ|എന്റെ|আমার|माझा|माझी|माझं|મારો|મારી|મારું|ਮੇਰਾ|ਮੇਰੀ|میرا|میری|ମୋର|ମୋ|মোৰ|मेरो|my|the",
    )
});

pub static IS: LazyLock<String> = LazyLock::new(|| {
    words(
        "है|हैं|यह है|ये है|వచ్చి|ఉంది|ఇది|అంటే|ಆಗಿದೆ|ಇದು|ಅಂದ್ರೆ|ആണ്|ഇതാണ്|হলো|হল|হচ্ছে|आहे|છે|ਹੈ|ہے|ଅଟେ|ହେଉଛି|হ'ল|हो|is",
    )
});

pub static PUTS: LazyLock<String> = LazyLock::new(|| {
    words(
        "डालो|डाल दो|लिखो|పెట్టు|రాయి|ಹಾಕು|ಬರೆ|ഇടൂ|എഴുതൂ|দাও|লেখো|टाक|टाका|लिही|નાખો|લખો|ਪਾਓ|ਲਿਖੋ|ڈالو|لکھو|ଦିଅ|ଲେଖ|দিয়ক|লিখক|हाल|लेख",
    )
});

pub static KIND: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:pass ?(?:word|code|phrase)|pin(?: number| code)?|otp|(?:verification |security )?code|cvv|card number)\b",
        "i",
    )
});

pub static DEEDS: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:re-?set|change|forgot|forget|save|show|update|delete|remove|open|copy|paste|manager|generate|create|new|settings?|send|resend)\b",
        "i",
    )
});

pub static FILL: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?<![\u0600-\u060b\u060e-\u061a\u0620-\u06d3\u06d5-\u06ff\u0750-\u077f\u0900-\u0963\u0966-\u0dff\u1c50-\u1c7d\uaae0-\uaaef\uaaf2-\uaaff\uabc0-\uabea\uabec-\uabff])(?:(?:\u0d0e\u0d28\u0d4d\u0d31\u0d46|\u0aae\u0abe\u0ab0\u0ac1\u0a82|\u092e\u0947\u0930\u093e|\u092e\u0947\u0930\u0940|\u092e\u0947\u0930\u0947|\u0ca8\u0ca8\u0ccd\u0ca8|\u0986\u09ae\u09be\u09b0|\u092e\u093e\u091d\u093e|\u092e\u093e\u091d\u0940|\u092e\u093e\u091d\u0902|\u0aae\u0abe\u0ab0\u0acb|\u0aae\u0abe\u0ab0\u0ac0|\u0a2e\u0a47\u0a30\u0a3e|\u0a2e\u0a47\u0a30\u0a40|\u0645\u06cc\u0631\u0627|\u0645\u06cc\u0631\u06cc|\u092e\u0947\u0930\u094b|\u0b2e\u0b4b\u0b30|\u09ae\u09cb\u09f0|the|\u0c28\u0c3e|\u0b2e\u0b4b|my)|(?:\u092f\u0939\s+\u0939\u0948|\u092f\u0947\s+\u0939\u0948|\u0c85\u0c82\u0ca6\u0ccd\u0cb0\u0cc6|\u0c35\u0c1a\u0c4d\u0c1a\u0c3f|\u0c86\u0c97\u0cbf\u0ca6\u0cc6|\u0d07\u0d24\u0d3e\u0d23\u0d4d|\u09b9\u099a\u09cd\u099b\u09c7|\u0b39\u0b47\u0b09\u0b1b\u0b3f|\u0c09\u0c02\u0c26\u0c3f|\u0c05\u0c02\u0c1f\u0c47|\u0939\u0948\u0902|\u0c07\u0c26\u0c3f|\u0c87\u0ca6\u0cc1|\u0d06\u0d23\u0d4d|\u09b9\u09b2\u09cb|\u0906\u0939\u0947|\u0b05\u0b1f\u0b47|\u09b9'\u09b2|\u0939\u0948|\u09b9\u09b2|\u0a9b\u0ac7|\u0a39\u0a48|\u06c1\u06d2|\u0939\u094b|is)|(?:\u0921\u093e\u0932\s+\u0926\u094b|\u0c2a\u0c46\u0c1f\u0c4d\u0c1f\u0c41|\u0d0e\u0d34\u0d41\u0d24\u0d42|\u09a6\u09bf\u09af\u09bc\u0995|\u0921\u093e\u0932\u094b|\u0932\u093f\u0916\u094b|\u0c30\u0c3e\u0c2f\u0c3f|\u0cb9\u0cbe\u0c95\u0cc1|\u09b2\u09c7\u0996\u09cb|\u091f\u093e\u0915\u093e|\u0932\u093f\u0939\u0940|\u0aa8\u0abe\u0a96\u0acb|\u0a32\u0a3f\u0a16\u0a4b|\u0688\u0627\u0644\u0648|\u0644\u06a9\u06be\u0648|\u09b2\u09bf\u0996\u0995|\u0cac\u0cb0\u0cc6|\u0d07\u0d1f\u0d42|\u09a6\u09be\u0993|\u091f\u093e\u0915|\u0ab2\u0a96\u0acb|\u0a2a\u0a3e\u0a13|\u0b26\u0b3f\u0b05|\u0b32\u0b47\u0b16|\u0939\u093e\u0932|\u0932\u0947\u0916)|type\s+(?:\u0915\u0930\u0942\u0928\s+\u0926\u094d\u092f\u093e|\u0995\u09f0\u09bf\s+\u09a6\u09bf\u09af\u09bc\u09be|\u0995\u09f0\u09bf\s+\u09a6\u09bf\u09af\u09bc\u0995|\u0915\u0930\s+\u0926\u0940\u091c\u093f\u090f|\u0b15\u0b30\u0b3f\u0b26\u0b3f\u0b05\u0b28\u0b4d\u0b24\u0b41|\u0995\u09b0\u09c7\s+\u09a6\u09be\u0993|\u0995\u09b0\u09c7\s+\u09a6\u09bf\u09a8|\u0915\u0930\u0942\u0928\s+\u0926\u0947|\u0a95\u0ab0\u0ac0\s+\u0a86\u0aaa\u0acb|\u0b15\u0b30\u0b3f\s+\u0b26\u0b3f\u0b05|\u0917\u0930\u094d\u0928\u0941\u0939\u094b\u0938\u094d|\u0c1a\u0c46\u0c2f\u0c4d\u0c2f\u0c02\u0c21\u0c3f|\u0c1a\u0c47\u0c38\u0c47\u0c2f\u0c02\u0c21\u0c3f|\u0cae\u0cbe\u0ca1\u0cbf\u0cac\u0cbf\u0ca1\u0cc1|\u0cae\u0cbe\u0ca1\u0cbf\u0cac\u0cbf\u0ca1\u0cbf|\u0995\u09b0\u09c7\s+\u09a6\u09c7|\u0a95\u0ab0\u0ac0\s+\u0aa6\u0acb|\u0a15\u0a30\s+\u0a26\u0a3f\u0a13|\u06a9\u0631\s+\u062f\u06cc\u06ba|\u0915\u0930\s+\u0926\u094b|\u0915\u0930\s+\u0926\u0947|\u0d1a\u0d46\u0d2f\u0d4d\u0d2f\u0d41\u0d15|\u0d1a\u0d46\u0d2f\u0d4d\u0d2f\u0d23\u0d02|\u0a15\u0a30\s+\u0a26\u0a47|\u0a15\u0a30\s+\u0a26\u0a4b|\u06a9\u0631\s+\u062f\u0648|\u0917\u0930\u094d\u0928\u0941\u0938\u094d|\u0915\u0940\u091c\u093f\u092f\u0947|\u0c1a\u0c46\u0c2f\u0c4d\u0c2f\u0c3f|\u0c1a\u0c47\u0c2f\u0c02\u0c21\u0c3f|\u0c1a\u0c47\u0c38\u0c47\u0c2f\u0c4d|\u0c1a\u0c47\u0c38\u0c47\u0c2f\u0c3f|\u0cae\u0cbe\u0ca1\u0cbf\u0cb0\u0cbf|\u0d1a\u0d46\u0d2f\u0d4d\u0d2f\u0d42|\u0d1a\u0d46\u0d2f\u0d4d\u0d2f\u0d4d|\u0d1a\u0d46\u0d2f\u0d4d\u0d2f\u0d41|\u0b15\u0b30\u0b28\u0b4d\u0b24\u0b41|\u0b15\u0b30\u0b3f\u0b26\u0b3f\u0b05|\u0917\u0930\u093f\u0926\u0947\u090a|\u0915\u0940\u091c\u093f\u090f|\u06a9\u06cc\u062c\u06cc\u06d2|\u0917\u0930\u094d\u0928\u0942|\u0915\u0930\u0947\u0902|\u0915\u0930\u0926\u094b|\u0915\u0930\u093f\u090f|\u0915\u0930\u0928\u093e|\u0c1a\u0c47\u0c2f\u0c3f|\u0c1a\u0c46\u0c2f\u0c4d|\u0c1a\u0c47\u0c2f\u0c4d|\u0cae\u0cbe\u0ca1\u0cc1|\u0cae\u0cbe\u0ca1\u0cbf|\u0995\u09b0\u09c1\u09a8|\u0a95\u0ab0\u0a9c\u0acb|\u06a9\u0631\u06cc\u06ba|\u06a9\u0631\u0646\u0627|\u0915\u0930\u094b|\u0915\u0930\u0947|\u0995\u09b0\u09cb|\u0915\u0930\u093e|\u0a95\u0ab0\u0acb|\u0a15\u0a30\u0a4b|\u06a9\u0631\u0648|\u0995\u09f0\u0995|\u0995\u09f0\u09be|\u0915\u0930|\u0995\u09b0|\u0a95\u0ab0|\u0a15\u0a30|\u0b15\u0b30|\u0917\u0930)|enter\s+(?:\u0915\u0930\u0942\u0928\s+\u0926\u094d\u092f\u093e|\u0995\u09f0\u09bf\s+\u09a6\u09bf\u09af\u09bc\u09be|\u0995\u09f0\u09bf\s+\u09a6\u09bf\u09af\u09bc\u0995|\u0915\u0930\s+\u0926\u0940\u091c\u093f\u090f|\u0b15\u0b30\u0b3f\u0b26\u0b3f\u0b05\u0b28\u0b4d\u0b24\u0b41|\u0995\u09b0\u09c7\s+\u09a6\u09be\u0993|\u0995\u09b0\u09c7\s+\u09a6\u09bf\u09a8|\u0915\u0930\u0942\u0928\s+\u0926\u0947|\u0a95\u0ab0\u0ac0\s+\u0a86\u0aaa\u0acb|\u0b15\u0b30\u0b3f\s+\u0b26\u0b3f\u0b05|\u0917\u0930\u094d\u0928\u0941\u0939\u094b\u0938\u094d|\u0c1a\u0c46\u0c2f\u0c4d\u0c2f\u0c02\u0c21\u0c3f|\u0c1a\u0c47\u0c38\u0c47\u0c2f\u0c02\u0c21\u0c3f|\u0cae\u0cbe\u0ca1\u0cbf\u0cac\u0cbf\u0ca1\u0cc1|\u0cae\u0cbe\u0ca1\u0cbf\u0cac\u0cbf\u0ca1\u0cbf|\u0995\u09b0\u09c7\s+\u09a6\u09c7|\u0a95\u0ab0\u0ac0\s+\u0aa6\u0acb|\u0a15\u0a30\s+\u0a26\u0a3f\u0a13|\u06a9\u0631\s+\u062f\u06cc\u06ba|\u0915\u0930\s+\u0926\u094b|\u0915\u0930\s+\u0926\u0947|\u0d1a\u0d46\u0d2f\u0d4d\u0d2f\u0d41\u0d15|\u0d1a\u0d46\u0d2f\u0d4d\u0d2f\u0d23\u0d02|\u0a15\u0a30\s+\u0a26\u0a47|\u0a15\u0a30\s+\u0a26\u0a4b|\u06a9\u0631\s+\u062f\u0648|\u0917\u0930\u094d\u0928\u0941\u0938\u094d|\u0915\u0940\u091c\u093f\u092f\u0947|\u0c1a\u0c46\u0c2f\u0c4d\u0c2f\u0c3f|\u0c1a\u0c47\u0c2f\u0c02\u0c21\u0c3f|\u0c1a\u0c47\u0c38\u0c47\u0c2f\u0c4d|\u0c1a\u0c47\u0c38\u0c47\u0c2f\u0c3f|\u0cae\u0cbe\u0ca1\u0cbf\u0cb0\u0cbf|\u0d1a\u0d46\u0d2f\u0d4d\u0d2f\u0d42|\u0d1a\u0d46\u0d2f\u0d4d\u0d2f\u0d4d|\u0d1a\u0d46\u0d2f\u0d4d\u0d2f\u0d41|\u0b15\u0b30\u0b28\u0b4d\u0b24\u0b41|\u0b15\u0b30\u0b3f\u0b26\u0b3f\u0b05|\u0917\u0930\u093f\u0926\u0947\u090a|\u0915\u0940\u091c\u093f\u090f|\u06a9\u06cc\u062c\u06cc\u06d2|\u0917\u0930\u094d\u0928\u0942|\u0915\u0930\u0947\u0902|\u0915\u0930\u0926\u094b|\u0915\u0930\u093f\u090f|\u0915\u0930\u0928\u093e|\u0c1a\u0c47\u0c2f\u0c3f|\u0c1a\u0c46\u0c2f\u0c4d|\u0c1a\u0c47\u0c2f\u0c4d|\u0cae\u0cbe\u0ca1\u0cc1|\u0cae\u0cbe\u0ca1\u0cbf|\u0995\u09b0\u09c1\u09a8|\u0a95\u0ab0\u0a9c\u0acb|\u06a9\u0631\u06cc\u06ba|\u06a9\u0631\u0646\u0627|\u0915\u0930\u094b|\u0915\u0930\u0947|\u0995\u09b0\u09cb|\u0915\u0930\u093e|\u0a95\u0ab0\u0acb|\u0a15\u0a30\u0a4b|\u06a9\u0631\u0648|\u0995\u09f0\u0995|\u0995\u09f0\u09be|\u0915\u0930|\u0995\u09b0|\u0a95\u0ab0|\u0a15\u0a30|\u0b15\u0b30|\u0917\u0930)|[-\s]?(?:\u0c85\u0ca8\u0ccd\u0ca8\u0cc1|\u0ca8\u0ccd\u0ca8\u0cc1|\u0a28\u0a42\u0a70|\u0932\u093e\u0908|\u0915\u094b|\u0c28\u0c3f|\u0c28\u0c41|\u0d28\u0d46|\u099f\u09be|\u099f\u09bf|\u0932\u093e|\u0aa8\u0ac7|\u06a9\u0648|\u0b15\u0b41|\u0b1f\u0b3e|\u0996\u09a8|\u099f\u09cb|\u0ca8|\u0d0e))(?=$|[\s,.!?\u0964\u0965\u06d4\u061f\u060c\u0970\u1c7e\u1c7f\uabeb])",
        "i",
    )
});

fn language(code: &str) -> Option<&'static [&'static str]> {
    LANGUAGES
        .iter()
        .find(|(one, _)| *one == code)
        .map(|(_, names)| *names)
}

/// (its name, how its speakers write it)
pub fn names(code: &str) -> Option<(&'static str, &'static str)> {
    language(code).map(|names| (names[0], names[1]))
}

/// The language of a setting, which was "english" or "tamil" at first.
pub fn code(setting: &str) -> &'static str {
    let one = match setting {
        "english" => "en",
        "tamil" => "ta",
        other => other,
    };
    LANGUAGES
        .iter()
        .find(|(code, _)| *code == one)
        .map_or("en", |(code, _)| code)
}

/// The language that somebody names: "Hindi", "हिन्दी". "" for anything else.
pub fn called(words: &str) -> &'static str {
    let words = key(words).casefold();
    LANGUAGES
        .iter()
        .find(|(_, names)| words == names[0].casefold() || words == key(names[1]).casefold())
        .map_or("", |(code, _)| code)
}

/// For comparing: one way to write each letter, without the dot below that many leave out.
pub fn key(text: &str) -> String {
    if text.is_ascii() {
        return text.into();
    }
    normal::nfc(&normal::nfd(text).replace('\u{93c}', ""))
        .replace(['\u{93c}', '\u{200c}', '\u{200d}'], "")
}

/// A list of phrases, divided by "|", as one pattern. Longer ones first.
fn words(text: &str) -> String {
    let mut all: Vec<String> = text
        .split('|')
        .filter(|one| !one.bare().is_empty())
        .map(|one| escape(&key(one.bare())).replace(r"\ ", r"\s+"))
        .collect();
    all.sort_by_key(|one| std::cmp::Reverse(one.size()));
    format!("(?:{})", all.join("|"))
}

const ENDS: &str = " .,!?…।॥۔؟،॰᱾᱿꯫";

pub fn tidy(text: &str) -> String {
    let text = key(text).squash();
    let mut text = SOFT.sub("", text.strip(ENDS));
    loop {
        let shorter = LAST.sub("", &text).rstrip(ENDS).to_owned();
        if shorter == text || shorter.is_empty() {
            return text;
        }
        text = shorter;
    }
}

/// The English command that this phrase is, or the phrase itself.
pub fn plain(text: &str) -> String {
    if text.is_ascii() {
        return text.into();
    }
    if tamil::TAMIL.has(text) {
        return tamil::plain(text);
    }
    if !OTHER.has(text) || text.size() > 400 {
        return text.into();
    }
    let (said, whole) = (tidy(text), key(text).squash());
    for alone in [whole.strip(ENDS), &said] {
        if let Some((_, english)) = FIXED.iter().find(|(pattern, _)| pattern.is(alone)) {
            return (*english).into();
        }
    }
    if let Some(m) = ENGLISH.full(&said) {
        let word = m[1].low();
        return LINKING
            .iter()
            .find(|(from, _)| *from == word)
            .map_or(word.clone(), |(_, to)| (*to).into());
    }
    if let Some(m) = OPEN.full(&said) {
        return format!("open {}", m.n("name").bare());
    }
    if let Some(m) = THEN.matches(&said) {
        let rest = m.n("rest").bare();
        let rest = if rest.is_empty() {
            String::new()
        } else {
            plain(rest)
        };
        return format!("open {} and {rest}", m.n("name").bare())
            .rbare()
            .into();
    }
    if SONGS.is(&said) {
        return "play a song".into();
    }
    if let Some(m) = PLAY.full(&said) {
        return format!("play {}", m.n("song").bare());
    }
    text.into()
}

/// A password or a code that is said in a sentence of another language, in the words by which it is kept on this PC:
/// "my password is …".
pub fn secret(text: &str) -> String {
    if tamil::TAMIL.has(text) {
        return tamil::secret(text);
    }
    let Some(kind) = OTHER.has(text).then(|| KIND.search(text)).flatten() else {
        return text.into();
    };
    let rest = key(&format!("{} \n {}", kind.before(), kind.after()))
        .replace('\n', " ")
        .squash();
    let rest = rest.strip(" .,!?।॥۔؟،॰᱾᱿꯫");
    let left = FILL.sub(" ", rest).squash();
    let left = left.strip(" .,:-।॥۔؟،॰᱾᱿꯫");
    static ASKED: LazyLock<Re> = LazyLock::new(|| {
        Re::new(
            &format!(r"(?:^|\s)(?:{}|{}|{}){}", *QUESTIONS, *VERBS, *DO, *END),
            "",
        )
    });
    if left.is_empty() || DEEDS.has(left) || ASKED.has(left) {
        return text.into();
    }
    let latin: Vec<&str> = left
        .words()
        .into_iter()
        .filter(|word| !OTHER.has(word))
        .collect();
    let latin = latin.join(" ");
    let latin = latin.strip(" .,:-");
    if re!(r"\d").has(latin) || left != rest && !latin.is_empty() {
        return format!("my {} is {latin}", &kind[0]);
    }
    if left != rest && left.words().len() < 4 {
        format!("my {} is {left}", &kind[0])
    } else {
        text.into()
    }
}

/// Several patterns, looked for in the comparable form of a text.
pub struct Any([&'static LazyLock<Re>; 2]);

impl Any {
    pub fn has(&self, text: &str) -> bool {
        let text = key(text);
        self.0.iter().any(|way| way.has(&text))
    }

    /// With the first match, for those that need to know what it was.
    pub fn search<T>(&self, text: &str, then: impl Fn(&Caps) -> T) -> Option<T> {
        let text = key(text);
        self.0
            .iter()
            .find_map(|way| way.search(&text))
            .map(|m| then(&m))
    }
}

/// something is wanted, or asked
pub static WANTS: Any = Any([&tamil::WANTS, &WANTS_]);
/// a sentence cannot end like this
pub static GOES_ON: Any = Any([&tamil::GOES_ON, &GOES_ON_]);
