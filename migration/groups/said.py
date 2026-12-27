"""Texts from a grammar of what people say to it: in English, Tamil, Tanglish, Hindi and the other languages, as they are and as they are misheard.
Every rule that takes one text gets all of them.

    SAID=SEED:MANY PYTHON -X utf8 -B migration/record.py ROOT OUT said

Each seed makes other texts. A selection of what was once different lies in migration/fixtures/more-said.json.
"""

import contextlib
import os
import random
import re

from common import made, phrases
from rules import words

SEED, MANY = map(int, os.environ.get("SAID", "1:3000").split(":"))
SINGLE = """
mind.agreed mind.refused mind.nod mind.bare mind.tidy mind.quick mind.obvious mind.after_opening mind.only_opens mind.opening mind.keys mind.parse
intent.destination intent.sensitive intent.strong intent.act intent.read_only names.request names._norm names._sound router.parse router.polite_tail
router.reason_code browser_actions.intent browser_actions.host_in window_actions.clean window_actions.deaf window_actions.parse_clause
window_actions.others window_actions.plan window_actions.local window_actions.leaves window_actions._plain window_actions.starts_request
window_actions.unclear window_actions._named window_actions._title_parts onpage.wish onpage.clear onpage._told onpage._plain onpage.sort styles.called
styles.chosen styles.wish spoken.characters spoken.read_out spoken.told spoken.parts spoken.begins spoken.secret spoken._spelled spoken.wants
likeness.aloud likeness.bones likeness._sounds tongues.called tongues.tidy tongues.plain tongues.secret tamil.tidy tamil.plain tamil.secret tamil.signs
called.letters called._key called.wish called.problem numerals.numerals numerals.addresses spelling.characters spelling.digits cloud.withheld
cloud._numbers cloud._spelled cloud.valued cloud._runs cloud_drive.secret cloud_drive.tells cloud_drive.veiled cloud_drive.bare cloud_drive.theirs
cloud_drive.speaks cloud_drive.masked cloud_drive.safe_context cloud_drive.named_apps launcher.normalize launcher.resolve_url launcher.valid_https
""".split()
WANTED = dict.fromkeys(SINGLE, 10**9)
AFTER = words.AFTER
STATE = {**words.STATE, "window_actions.plan": words.there}
CLASSES = dict(function=lambda one: dict(name=one.__name__))

GRAMMAR = {
    "all": ["{en}"] * 9 + ["{ta}", "{tl}", "{hi}", "{hl}", "{ot}"] * 2 + ["{en} {ta}", "{hi} {en}"],
    # ---- English
    "en": ["{cmd}"] * 9 + ["{hey} {cmd}", "{cmd} {tail}", "{cmd} and {cmd}", "{cmd}, then {cmd}", "{cmd}. {cmd}.", "{hey} {cmd} {tail}", "{cmd} and", "{fill} {cmd}", "{say}", "{say}", "{ask}", "{cmd} and {cmd} and {cmd}", "{cmd} but {cmd}", "{cmd}. {say}"],
    "hey": ["please", "can you", "could you please", "Freefall,", "hey Freefall", "okay", "okay so", "I want you to", "no,", "no I said", "I said", "just", "now", "and then", "so", "well", "actually", "would you", "let's", "you should", "wait wait", "go ahead and", "Ada,", "will you"],
    "fill": ["uh", "um", "hmm", "ah okay", "oh", "right", "yeah yeah", "so um", "like", "you know"],
    "tail": ["please", "now", "for me", "thanks", "quickly", "again", "will you", "right now", "on the screen", "here", "a bit", "a little", "okay", "in the browser", "and wait", "if you can", "twice", "three times", "once more", "thank you"],
    "cmd": ["{open}"] * 4 + ["{win}"] * 4 + ["{tab}"] * 3 + ["{scroll}"] * 2 + ["{play}"] * 4 + ["{sound}"] * 2 + ["{click}"] * 3 + ["{write}"] * 3 + ["{search}"] * 3 + ["{key}"] * 2 + ["{send}"] * 3 + ["{keep}"] + ["{sys}"] * 2 + ["{secret}"] * 2 + ["{lang}"] + ["{number}"],
    "open": ["open {app}", "open the {app}", "open {app} and {write}", "open {app} and {play}", "open {site}", "open my {thing}", "launch {app}", "start {app}", "open {who}'s chat", "open the chat with {who}", "open {app} in {app}", "open {site} in a new tab", "bring up {app}", "show me {app}", "open the {nth} {item}", "open {file}", "open a new {item}", "open {app} on the left", "open up {app}", "run {app}", "open {site} and {search}", "open the {thing} of {app}", "open {who}", "open"],
    "win": ["close {app}", "close {it}", "close the {nth} {app} window", "switch to {app}", "go to {app}", "go back to {app}", "minimize {app}", "minimise {it}", "maximize {app}", "maximize {it}", "make {it} full screen", "restore {app}", "snap {it} to the {side}", "move {it} to the {side}", "move {app} to the other monitor", "show the desktop", "minimize everything", "hide {app}", "put away {app}", "switch windows", "go to the other {app} window", "previous window", "close all windows", "leave full screen", "make the video bigger", "shut down {app}", "quit {app}", "exit {app}", "bring {app} to the front", "switch to the {nth} {app} window", "close {it} and open {app}", "close it without saving", "go to {who}", "focus on {app}", "close {app} and {app}"],
    "tab": ["new tab", "open a new tab", "close the tab", "close this tab", "close all tabs", "close all other tabs", "close all tabs except {site}", "next tab", "previous tab", "go to the {site} tab", "switch to the {nth} tab", "reopen the closed tab", "go back", "go forward", "reload the page", "refresh", "keep only {site} and close the rest", "go to {site}", "bookmark this", "open the {nth} tab", "last tab", "duplicate the tab", "close the {site} tab", "go back to the {site} page", "remove all tabs but {site}"],
    "scroll": ["scroll {way}", "scroll {way} {amount}", "scroll to the {end}", "go {way}", "page {way}", "roll {way}", "scroll {way} in {app}", "keep scrolling {way}", "scroll {way} {count} times", "go to the {end} of the page", "a bit further {way}"],
    "play": ["play {song}", "play {song} by {who}", "play some {music}", "play {song} on {site}", "play the {nth} {clip}", "play this {clip}", "play {song} on this page", "play the {clip} called {song}", "pause", "pause the {music}", "resume", "stop the music", "next song", "skip this", "previous track", "what is playing", "who sings this", "play it again", "play {song} from the album {song}", "play a {clip} about {topic}", "play the {clip} {song}", "play something by {who}", "play the latest {clip} of {who}", "put on some {music}", "play number {n}", "play all songs on this page", "play my playlist {song}"],
    "sound": ["volume {n}", "set the volume to {n} percent", "volume up", "volume down", "louder", "quieter", "mute", "unmute", "turn the volume up by {n}", "turn it down", "make it louder", "volume {n} percent", "sound off", "turn up the volume a little", "turn off the sound", "half volume"],
    "click": ["click {name}", "click on {name}", "press the {name} button", "click the {nth} {item}", "tap {name}", "select {name}", "click the {name} link", "double click {name}", "right click {name}", "choose {name}", "pick the {nth} one", "tick {name}", "click there", "click on the {item} next to {name}", "hit {name}", "push the {name} button", "go to the {name} field", "select the {name} tab", "hover over {name}", "click {name} and {name}", "drag {name} to {name}", "press {name}"],
    "write": ["type {text}", "write {text}", "write a note about {topic}", "note {text}", "type {text} and press enter", "write {text} in {app}", "add {text} to my {thing}", "add {text}", "also add {text}", "replace {text} with {text}", "scratch that", "delete the last {item}", "new line", "write down that {text}", "start dictation", "stop dictation", "type what I am saying", "correct {who}", "spell that", "write this in {app}", "make a list of {topic}", "select all", "copy this", "paste it", "undo", "redo that", "save it", "cut the {item}"],
    "search": ["search for {topic}", "google {topic}", "search {site} for {topic}", "look up {topic}", "look up {topic} on {site}", "find {topic} on {site}", "research {topic}", "research {topic} on wikipedia", "tell me about {topic}", "tell me about {topic} from wikipedia", "search for {topic} and {topic}", "what is {topic}", "find {name} on this page", "search {topic} in {app}", "calculate {sum}", "what is {sum}", "work out {sum} in the calculator", "how much is {sum}", "translate {text} to {tongue}"],
    "key": ["press {keys}", "press {keys} {count} times", "hold {keys}", "press the {keys} key", "hit {keys}", "press {keys} twice", "release {keys}", "press {keys} and {keys}"],
    "keys": ["enter", "escape", "tab", "control s", "ctrl+shift+t", "alt f4", "windows d", "f {n}", "page down", "shift tab", "control plus", "down", "the arrow keys", "control alt delete", "backspace", "space", "windows r", "left arrow", "delete", "ctrl a", "print screen", "control shift escape", "alt tab"],
    "send": ["send {text} to {who}", "message {who} {text}", "tell {who} that {text}", "write to {who}: {text}", "reply {text}", "send {text} to {who} on {app}", "call {who}", "write an email to {who} about {topic}", "send it", "don't send it", "send the {thing} to {who}", "ask {who} {ask}", "text {who} at {phone}", "write to {mail}", "forward this to {who}", "answer {who} in {tongue}", "delete the message from {who}", "write {text} but don't send it"],
    "keep": ["remember that {text}", "forget {topic}", "what do you know about me", "when I say {text}, {cmd}", "call me {who}", "your name is {who}", "I will call you {who}", "my name is {who}", "add the word {who}", "remember my {thing} is {text}"],
    "sys": ["shut down the computer", "restart", "turn off the wifi", "turn on bluetooth", "open the {thing} settings", "lock the screen", "sign out", "log off", "sleep", "go to sleep", "put the computer to sleep", "wi-fi settings", "take a screenshot", "stop", "stop it", "wait", "hold on", "go on", "continue", "never mind", "cancel", "yes", "no", "yes {cmd}", "no, {cmd}", "okay", "the {nth} one", "emergency stop", "wake up", "help", "what can I say", "drive mode", "view mode", "install {app}", "delete {file}", "download {file}", "empty the trash", "buy {topic}", "pay {n} euros", "log me in", "sign in to {site}", "uninstall {app}", "print this"],
    "secret": ["my password is {pw}", "the password for {site} is {pw}", "my pin is {digits}", "the code is {digits}", "{digits}", "{spelled}", "my user name is {who} and my password is {pw}", "type {digits}", "enter {digits}", "my card number is {digits} {digits} {digits} {digits}", "password {pw}", "OTP {digits}", "I forgot my password", "change my password", "what is my password", "the code from {who} is {digits}", "{spelled}, {spelled}", "log in with {who} and {pw}", "use {pw} as my password", "my {thing} password is {pw}", "it's {digits}", "call {phone}"],
    "lang": ["speak {tongue}", "answer in {tongue}", "always answer in {tongue}", "write my messages in {tongue}", "from now on {tongue}", "say it in {tongue}", "reply in {tongue} on {app}", "talk like {who}", "answer shorter", "be more friendly", "{tongue} please", "translate this into {tongue}"],
    "number": ["{n}", "number {n}", "the {nth}", "{spoken}", "{spoken} percent", "at {time}", "remind me at {time}", "{spoken} and {spoken}", "from {time} to {time}", "in {spoken} minutes", "it costs {spoken} rupees", "{site} dot com", "go to {word} dot {dot}", "my email is {mail}", "on the {nth} of December", "room {spoken}"],
    "say": ["I will be home in the evening", "she told him that {text}", "that is {word}", "I think {text}", "the {item} is {word}", "and now the news at {time}", "mm-hmm", "it was {word} yesterday", "we need {topic} for {time}", "{who} said {text}", "I don't know", "this is not what I meant", "the {nth} {item} looks {word}", "we are {n} people", "there is {topic} in the {item}"],
    "ask": ["what is this", "can you see the {item}", "which of these is the cheapest", "why is it so {word}", "who wrote this", "what does this say", "how do I {cmd}", "how do I open {app}", "is there a {word} one", "when is {topic}", "where is my {thing}", "what are you doing", "what did I say", "is it {word}", "do you know {who}", "what time is it", "should I {cmd}", "did you {cmd}", "why did you {cmd}"],
    "app": ["Notepad", "Edge", "Chrome", "the browser", "YouTube Music", "WhatsApp", "the calculator", "Paint", "Excel", "Word", "file explorer", "Settings", "Spotify", "Claude", "ChatGPT", "cloud code", "Outlook", "Photos", "Zoom", "Blender", "obs studio", "command prompt", "power shell", "Visual Studio Code", "Telegram", "Teams", "the {nth} Claude", "Microsoft Edge", "Budget 2026", "my music", "task manager", "snipping tool", "Discord", "VLC", "the camera", "{word}"],
    "site": ["YouTube", "YouTube Music", "Gmail", "Google", "Wikipedia", "reddit", "reddit.com", "Google Maps", "github", "example.com", "Amazon", "Spotify", "Netflix", "whatsapp web", "Google Drive", "the news", "www.example.org/a", "Google Calendar", "bing", "yt music", "LinkedIn", "news.example.net", "Instagram", "x.com", "Twitter", "maps", "ChatGPT"],
    "thing": ["mail", "calendar", "downloads", "documents", "shopping list", "notes", "photos", "sound", "wifi", "Bluetooth", "display", "settings", "account", "desktop", "pictures", "report", "parcel", "bank", "doctor", "network", "privacy", "language"],
    "who": ["Asha", "Asha Rao", "Tom", "Tom Hill", "Priya", "Kaveen Anna", "Noor", "Meera Shah", "Ravi", "my mother", "Dr. Rao", "Omar", "Mia Falk", "Mary Ann", "Zoë", "Kevin", "amma", "the boss", "Tara Quill", "Luna", "Max", "Ada Finch", "him", "her"],
    "song": ["Midnight Rain", "Silver Lines", "Yellow", "the song {word}", "Naatu Naatu", "Blinding Lights", "two suns", "Hymn for the Weekend", "Here Comes the Sun", "This Is {who}", "Wish You Were Here", "Stand by Me", "{word} {word}", "One", "7 Rings", "Tu Mil Jaaye", "“Silver Lines”", "Second Hand News"],
    "music": ["music", "jazz", "lofi beats", "Tamil songs", "songs", "rain sounds", "piano", "music by {who}", "old songs", "{word} music", "rock and roll", "something"],
    "clip": ["song", "video", "one", "playlist", "album", "track", "movie", "episode", "film", "trailer", "podcast", "result", "clip"],
    "topic": ["black holes", "train times to Chennai", "the weather tomorrow", "a red lamp under 50 euros", "neutron stars", "salt and pepper", "how to tie a tie", "Ada Lovelace", "the revolt of 1857", "flights to Lima in November", "milk and eggs", "the meeting on {time}", "a {word} {item}", "{word}", "cats", "the capital of Peru", "St. Mary's Island", "{n} {item}s", "cheap headphones", "The Secret Garden", "history of {word}", "rock and roll"],
    "text": ["hello", "hello world", "I am late", "I will be there at {time}", "buy milk", "see you {word}", "milk, eggs and bread", "“good morning”", "thank you", "happy birthday {who}", "the {item} is {word}", "I love {word}", "yes", "how are you?", "don't wait for me", "{n} {item}s", "call me back", "{word} {word} {word}", "that is all", "please bring the {item}", "my flight lands at {time}", "it's fine"],
    "name": ["Save", "Send", "Reply", "Settings", "OK", "Cancel", "Add to cart", "Sign in", "{who}", "Search", "the search box", "New event", "Don't save", "Subscribe", "Next", "Back", "{word}", "Details", "Save and close", "Log in", "Delete", "Accept all", "Menu", "{who} {who}", "Submit", "File", "{song}", "the {nth} {item}"],
    "item": ["link", "button", "picture", "mail", "tab", "window", "file", "message", "word", "sentence", "paragraph", "line", "chat", "folder", "product", "result", "lamp", "field", "page", "photo", "document", "row", "event", "list", "icon"],
    "file": ["report.pdf", "budget 2026.xlsx", "the file {word}", "notes.txt", "the folder {word}", "photo.jpg", "the last download", "C:\\Papers", "the {word} document", "the presentation"],
    "it": ["it", "this", "that", "this window", "the window", "this app", "everything", "the current window", "this one", "that window", "all of them", "them", "the page", "the video", "the browser"],
    "nth": ["first", "second", "third", "last", "next", "previous", "2nd", "fourth", "5th", "other", "tenth", "twenty first", "same", "left", "one below"],
    "side": ["left", "right", "top", "bottom", "other screen", "middle", "corner", "second monitor", "left half", "top right"],
    "way": ["down", "up", "left", "right", "down a page", "all the way down", "further"],
    "end": ["top", "bottom", "end", "beginning", "start", "very end", "middle"],
    "amount": ["a little", "a bit", "a lot", "two pages", "slowly", "{n} times", "once", "more", "half a page", "until the end"],
    "count": ["two", "3", "five", "ten", "twenty", "{n}"],
    "n": ["1", "2", "7", "12", "25", "40", "50", "100", "270", "0", "3.5", "fifteen", "forty two", "a hundred", "15", "99", "1,250", "two"],
    "spoken": ["four hundred and twelve", "twenty twenty six", "nineteen eighty four", "a hundred and fifty", "three point five", "double four seven", "one thousand two hundred", "thirty five", "seven", "two million", "twelve oh five", "ninety nine", "oh seven", "fifty-fifty", "half past two", "one", "sixty six"],
    "sum": ["348 times 27", "12 plus 5", "640 divided by 8", "2 + 3 × 4", "15 percent of 200", "71 minus 36", "1/3", "12.5 x 4", "three times four", "1,250 plus 75", "100 - 1", "5 / 0"],
    "time": ["five", "7 pm", "2:30 p.m.", "half past eight", "seven fifteen", "Friday", "tomorrow", "10:15", "noon", "9 a.m.", "Monday at three", "24 December", "quarter past eight", "18:30", "next week"],
    "phone": ["98765 43210", "+91 98765 43210", "nine eight seven six five four three two one zero", "0049 151 2345678", "555 0100"],
    "mail": ["asha@example.com", "tom dot hill at example dot com", "anna at example dot org", "noor underscore b at example dot net"],
    "pw": ["tiger77", "blue bird 77", "capital T i g e r 7", "hunter2", "zebra", "s0mm#r!24x", "correct horse battery", "Sommer2024", "tiger seven seven", "the blue whale", "K 7 x dollar B"],
    "digits": ["482913", "4 8 2 9 1 3", "four eight two nine", "48 29 13", "4821", "double four 71", "1111", "9 0 1", "forty-eight, twenty-nine", "482 913", "7", "2026"],
    "spelled": ["kilo seven bravo hash", "Kilo, X-ray, Bravo", "h u n t e r 2", "capital K, small x, seven", "S as in Sam, O as in Oscar", "alpha bravo", "t i g e r", "B as in Bob", "dash dash 4", "x at y"],
    "tongue": ["Tamil", "Tanglish", "Hindi", "English", "Hinglish", "Telugu", "German", "Hindi in English letters", "Bengali", "Malayalam", "Klingon", "தமிழ்", "my language", "English letters"],
    "dot": ["com", "org", "co dot uk", "in", "net", "gov dot in", "xyz", "de"],
    "word": ["blue", "cheap", "Newton", "storm", "tomorrow", "wonderful", "slow", "red", "garden", "Friday", "nice", "football", "summer", "Kilo", "lunch", "river", "code", "secret", "party", "Mars", "paint", "train", "orange", "music", "note", "tap", "pass", "post"],
    # ---- Tamil, with English words in it, as people speak
    "ta": ["{ta_open}"] * 3 + ["{ta_do}"] * 4 + ["{ta_say}"] * 2 + ["{ta_open} {ta_do}", "{ta_do}, {ta_do}", "Freefall, {ta_do}", "{ta_secret}", "{ta_send}", "{ta_send}"],
    "ta_open": ["{app} open {ta_v}", "{app} திற", "{app}-ஐ open {ta_v}", "{app} open பண்ணி {ta_do}", "{app} open பண்ணி {song} போடு", "{app}-ல {topic} தேடு", "{app} open பண்ணாதே", "{app} open பண்ணிட்டியா", "{app}-ஐ close {ta_v}", "புது tab open {ta_v}", "{app} மூடு", "{app} போ", "{app}-க்கு போ", "{app} open பண்ணி நான் சொல்றதை type பண்ணு", "{site} தவிர எல்லா tab-உம் close {ta_v}", "{nth} {item} open {ta_v}"],
    "ta_v": ["பண்ணு", "பண்ணுங்க", "செய்", "பண்ணிடு", "பண்ணேன்", "செய்யுங்கள்", "பண்ணி விடு", "பண்ணலாமா", "பண்ணணும்", "பண்ணு!"],
    "ta_do": ["நிறுத்து", "கொஞ்சம் இரு", "தொடரு", "சரி", "ஆமா", "வேண்டாம்", "இல்லை", "கீழே scroll {ta_v}", "மேலே போ", "கீழே போ", "sound கூட்டு", "sound கொஞ்சம் குறை", "அடுத்த பாட்டு போடு", "இதை close {ta_v}", "பின்னாடி போ", "undo {ta_v}", "{song} போடு", "{song} play {ta_v}", "ஒரு நல்ல பாட்டு போடு", "இந்த பாட்டு போடு", "volume {n} வை", "அதை அழி", "{text}-னு type {ta_v}", "copy {ta_v}", "paste {ta_v}", "இதை save {ta_v}", "அந்த {item} click {ta_v}", "{name} click {ta_v}", "மறுபடியும் {ta_v}", "விடு", "போதும்", "dictation நிறுத்து", "பாட்டை நிறுத்து", "{nth} பாட்டு போடு", "எல்லாம் minimize {ta_v}", "enter அழுத்து", "ஒரு நிமிஷம் இரு"],
    "ta_say": ["நான் நாளைக்கு வரேன்", "சென்னையில் இன்று வானிலை எப்படி இருக்கு", "அவன் நேத்து ஊருக்கு போயிட்டான்", "இது என்ன", "எப்படி இருக்கீங்க", "அதை காட்டு", "என்ன சொன்ன", "எப்போ free ஆவ", "அவ படம் பார்த்துட்டு இருக்கா அதுக்கு வந்து", "mail பாரு", "நல்லா இருக்கு", "எல்லாருக்கும் {text} சொல்லு", "{topic} பத்தி சொல்லு", "அந்த folder-ஐ", "எப்படி {topic} மாத்துறது"],
    "ta_send": ["{who}-க்கு message அனுப்பு", "{who}-க்கு {text}-னு message {ta_v}", "{who} கிட்ட {text}-னு சொல்லு", "{who}-க்கு call {ta_v}", "அனுப்பு", "அனுப்பாதே", "{who} chat open {ta_v}", "Tanglish-ல reply {ta_v}", "எப்பவுமே {tongue}-ல பேசு"],
    "ta_secret": ["என் password {pw}", "என்னோட password வந்து {pw}", "OTP {digits}", "என் PIN {digits}", "password மறந்துட்டேன்", "என் password என்ன", "code {digits} போடு", "என் user name {who}"],
    # ---- Tanglish: the same in English letters
    "tl": ["{app} open {tl_v}", "{app} open panni {song} podu", "{tl_do}", "{tl_do}", "{tl_do}", "{who} ku message anuppu", "{who} kitta {text} nu sollu", "{app} la {topic} thedu", "inime enakku {tongue} la sollu", "{app} ah close {tl_v}", "{song} podu", "{who} ku {text} nu anuppu"],
    "tl_v": ["pannu", "pannunga", "panna", "pannidu", "seiyu", "panni"],
    "tl_do": ["niruthu", "konjam iru", "sari", "aama", "venam", "vendam", "keela scroll {tl_v}", "mela po", "sound koranju", "sound yethu", "adutha paatu podu", "indha tab ah close {tl_v}", "adhu enna sollu", "nalla irukku", "naan naalaikku varen", "pinnadi po", "undo {tl_v}", "podhum", "ithu enna", "eppadi irukka", "adha azhi", "seri da", "indha paatu podu"],
    # ---- Hindi, and Hindi in English letters
    "hi": ["{app} खोलो", "{app} open {hi_v}", "{app} खोलकर {hi_do}", "{app} open करके {song} चलाओ", "{hi_do}", "{hi_do}", "{hi_do}", "{hi_do} और {hi_do}", "{who} को message भेजो", "{who} को बोलो कि {text}", "{app} मत खोलो", "मेरा password है {pw}", "OTP है {digits}", "{app} में {topic} ढूंढो", "{topic} के बारे में बताओ", "{hi_say}", "{song} चलाओ", "{app} बंद {hi_v}", "नया tab खोलो", "मेरा PIN {digits} है", "हमेशा {tongue} में जवाब दो"],
    "hi_v": ["करो", "कर दो", "कीजिए", "कर", "करना", "मत करो", "करें", "कर दीजिए"],
    "hi_do": ["रुको", "रुक जाओ", "बंद करो", "ठीक है", "हाँ", "नहीं", "नीचे scroll {hi_v}", "ऊपर जाओ", "आवाज़ बढ़ाओ", "आवाज़ कम करो", "अगला गाना", "पिछला गाना चलाओ", "इसे बंद करो", "पीछे जाओ", "एक गाना चलाओ", "गाना बंद करो", "undo कर दो", "जो मैं बोल रहा हूँ वो type करो", "{nth} वाला खोलो", "एक मिनट रुको", "भेज दो", "मत भेजो", "volume {n} कर दो", "{name} पर click {hi_v}", "copy {hi_v}", "जारी रखो", "फिर से करो"],
    "hi_say": ["मुझे कल सुबह जल्दी उठना है", "आज मौसम कैसा है", "क्या time हुआ है", "यह क्या है", "मुझे नहीं पता", "कल मिलते हैं", "मेरे लिए Delhi का मौसम बताओ", "वो घर चला गया"],
    "hl": ["{app} kholo", "{song} chalao", "{hl_do}", "{hl_do}", "{who} ko bolo ki {text}", "{who} ko message bhejo", "{app} band karo", "{app} mein {topic} dhundo", "naya tab kholo", "{app} khol ke {hl_do}", "hamesha {tongue} mein jawab do"],
    "hl_do": ["ruko", "ruk jao", "band karo", "theek hai", "haan", "nahi", "neeche scroll karo", "upar jao", "awaaz badhao", "awaaz kam karo", "agla gaana", "ek gaana chalao", "ise band karo", "peeche jao", "bhej do", "mat bhejo", "phir se karo", "kya time hua hai", "undo kar do"],
    # ---- the other languages of India
    "ot": ["{app} తెరువు", "{app} open చేయి", "{app} open చేసి {song} పెట్టు", "ఆపు", "సరే", "వద్దు", "కిందకి scroll చేయి", "{app} ತೆರೆ", "{app} open ಮಾಡಿ", "ನಿಲ್ಲಿಸಿ", "ಬೇಡ", "ಹೌದು", "{app} തുറക്കൂ", "{app} open ചെയ്യൂ", "നിർത്തൂ", "ശരി", "വേണ്ട", "{app} open ചെയ്ത് ഒരു പാട്ട് വെക്കൂ", "{app} খোলো", "{app} open করো", "থামো", "হ্যাঁ", "না", "একটা গান চালাও", "{app} उघड", "थांब", "नको", "हो", "{app} open करून एक गाणं लाव", "{app} ખોલો", "રોકો", "હા", "ના", "{app} ਖੋਲ੍ਹੋ", "ਰੁਕੋ", "ਹਾਂ", "{app} کھولو", "رکو", "ہاں", "نہیں۔", "{app} open କର", "ବନ୍ଦ କର", "{app} open কৰক", "নালাগে", "{app} खोल्नुहोस्", "रोक", "हुन्छ", "నా password {pw}", "আমার password হলো {pw}", "میرا password {pw} ہے", "ನನ್ನ password {pw}", "{who}కి message పంపు", "{who}-কে message পাঠাও", "ᱱᱟᱣᱟ ᱠᱟᱛᱷᱟ", "ꯍꯧꯖꯤꯛ ꯀꯔꯤ"],
}  # fmt: skip

HEARD = "tab tap|tab tablet|tabs tests|scroll roll|scroll role|scroll skrull|Claude cloud|Claude clod|ChatGPT charger PT|ChatGPT chat gpt|Notepad note pad|YouTube you tube|WhatsApp whats app|WhatsApp what's up|play pray|play place|pause pass|pause post|volume column|open often|open Open AI|close clothes|close clause|window widow|new tab Newton|new tab UTAB|next necks|send sand|press breast|Excel exel|Edge age|mute moot|stop top|to two|to too|for four|write right|wait weight|Freefall free fall|Asha Asher|Asha Usha|Kaveen Kevin|Meera Mira|Shah sha|song sung|the a|minimize minimise|type tight|reply apply|page paige|mail male|search church|file while|and end|this the|select collect|percent person|enter centre".split("|")
SIGNS = ["", "", "", ".", ".", "?", "!", ",", "...", " .", "。", "۔", "।"]


class Speaker:
    def __init__(self, seed):
        self.dice = random.Random(seed)

    def one(self, name, deep=0):
        ways = GRAMMAR[name]
        text = self.dice.choice(ways if deep < 7 else [w for w in ways if "{" not in w] or ["it"])
        return re.sub(r"\{(\w+)\}", lambda m: self.one(m[1], deep + 1), text)

    def misheard(self, text):
        dice = self.dice
        for _ in range(dice.choice((1, 1, 1, 2, 3))):
            way = dice.randrange(16)
            words_ = text.split(" ")
            at = dice.randrange(len(text) + 1)
            n = dice.randrange(len(words_))
            if way < 4:
                right, wrong = dice.choice(HEARD).split(" ", 1)
                if dice.random() < 0.7:
                    known = [one.split(" ", 1) for one in HEARD if re.search(rf"\b{re.escape(one.split(' ', 1)[0])}\b", text, re.I)]
                    right, wrong = dice.choice(known) if known else (right, wrong)
                text = re.sub(rf"\b{re.escape(right)}\b", lambda m: wrong, text, count=1, flags=re.I)
            elif way == 4:
                text = text[:at] + text[at + 1 :]
            elif way == 5:
                text = text[:at] + dice.choice("aeiounstrhlk ") + text[at:]
            elif way == 6:
                words_[n] = words_[n] + dice.choice([" ", ", ", ". "]) + words_[n]
                text = " ".join(words_)
            elif way == 7:
                text = " ".join(words_[:n] + words_[n + 1 :])
            elif way == 8:
                words_.insert(n, self.one("fill"))
                text = " ".join(words_)
            elif way == 9:
                text = " ".join(words_[: n + 1])  # it was cut off
            elif way == 10:
                words_[n] += dice.choice([".", ",", "?", " -", ":"])
                text = " ".join(words_)
            elif way == 11:
                text = "".join(words_[: n + 1]) + " " + " ".join(words_[n + 1 :])
            elif way == 12:
                text = text.upper() if dice.random() < 0.4 else text.lower()
            elif way == 13:
                text = text.capitalize()
            elif way == 14:
                text = dice.choice(["  ", "\n", "\t", "“", "'", "’", "- "]).join([text[:at], text[at:]])
            else:
                dice.shuffle(words_)
                text = " ".join(words_)
        return text

    def text(self):
        text = self.one("all")
        if self.dice.random() < 0.35:
            text = self.misheard(text)
        if self.dice.random() < 0.4:
            text = text[:1].upper() + text[1:] + self.dice.choice(SIGNS)
        return text


def texts(modules):
    dice, speaker, out = random.Random(SEED * 7 + 1), Speaker(SEED), {}
    fits = []
    for n, module in enumerate(modules):  # every way of every pattern, now and then
        fits += made(module, 2, seed=SEED * 100 + n)
    dice.shuffle(fits)
    known = phrases()
    while len(out) < MANY:
        way = dice.random()
        if way < 0.66 or not fits:
            text = speaker.text()
        elif way < 0.9:
            text = fits.pop()
            text = speaker.misheard(text) if dice.random() < 0.3 else text
        else:
            text = speaker.misheard(dice.choice(known))
        if text.strip() and len(text) < 400:
            out[text] = None
    return list(out)


def more(notes):
    from ffdrive import browser_actions, called, cloud, cloud_drive, intent, launcher, likeness, mind, names, numerals, onpage, router, spelling, spoken, styles, tamil, tongues, window_actions

    modules = {one.__name__.rpartition(".")[2]: one for one in (browser_actions, called, cloud, cloud_drive, intent, launcher, likeness, mind, names, numerals, onpage, router, spelling, spoken, styles, tamil, tongues, window_actions)}
    dice, said = random.Random(SEED + 5), texts(modules.values())
    given = {"mind.agreed", "mind.refused", "mind.nod"}
    for n, text in enumerate(said):
        for full in SINGLE:
            module, _, name = full.partition(".")
            act = calm(getattr(modules[module], name))
            if full == "mind.keys":
                act(re.sub(r"^\W*(?:press|hit|hold)(?: the)? ", "", text)[:60], n % 2 == 0)
            elif full == "mind.parse":
                act(text.replace(", ", "\n"), said[n - 1]) if n % 4 == 0 else None
            elif full == "mind.opening":
                act(text, n % 3 == 0, n % 3 == 1)
            elif full == "window_actions.plan":
                act(text, router.parse) if n % 2 else act(text)
            elif full == "spoken.characters":
                act(text, dice.choice(["", "password", "code", "user", "pin"]))
            elif full == "spelling.digits":
                act(text, 4 + n % 2 * 2)
            elif full == "cloud.withheld":
                act(text, dice.choice(["", "", said[n - 1], "my password is", "the code is"]))
            elif full == "cloud_drive.masked":
                act(text, n % 2 == 0)
            elif full == "launcher.valid_https":
                act("https://" + text.replace(" ", "")[:80]) if n % 5 == 0 else None
            elif full == "names._sound":
                act(names._norm(text).split(" ")[-1])
            else:
                act(mind.bare(text) if full in given else text)
    # two texts at a time
    for n in range(MANY // 2):
        a, b = dice.choice(said), dice.choice(said)
        mind.answers(a, b), intent.fill_answer(a, b, dice.choice(said)), intent.correct(a, b), names.request(a)
        spoken.answer(a, dice.choice(["password", "code", "user", "pin", "card"]), dice.choice(["What is your password?", b, ""]), dice.choice(["", "tiger 77"]))
        styles.again(a, [b], dice.choice(["", "ta-latn", "en", "hi"]))
        x, y = (speaker_word(dice, one) for one in (a, b))
        names.sounds_like(x, y), names.alike(x, y), names.alike(x, y, True), names.joined(x, y), window_actions.similarity(a, b), window_actions.similarity(x, y)
        likeness._same(x, y), likeness._nearly(x, y), called.alike(x, y), names._fit(x, b, dice.choice([names.ROW, names.TEXT, names.LINK]))
        window_actions.answered(a, 'Notepad asks: Do you want to save? Say “Save”, “Don\'t save” or “leave it open”.')
        onpage.answered(f"play {x}\nYou asked: {b}\nThe user answered: {a}")
        question = dice.choice(['Do you mean "Notepad"?', "Which window do you mean?", "Notepad asks: Save? Say “Save” or “leave it open”."])
        text = f"{a}\nYou asked: {question}\nThe user answered: {b}"
        notes.add("window_actions.continuation", [text, words.there()], window_actions.continuation(text, router.parse))
        for name in ("", "Ada", "Luna"):
            called.use(name)
            for function in ("call", "plain", "by_name", "there"):
                notes.add("called." + function, [name, a], getattr(called, function)(a))
        called.use("")


def calm(act):
    """The recorder has noted it when Python breaks off. Then nobody knows what would be right."""

    def asked(*args):
        with contextlib.suppress(ValueError):
            act(*args)

    return asked


def speaker_word(dice, text):
    """A name out of it: a word or two."""
    all_ = text.split()
    at = dice.randrange(len(all_))
    return " ".join(all_[at : at + dice.choice((1, 1, 2))])


WANTED |= dict.fromkeys("mind.answers intent.fill_answer intent.correct spoken.answer styles.again names.sounds_like names.alike names.joined window_actions.similarity likeness._same likeness._nearly called.alike names._fit window_actions.answered onpage.answered".split(), 10**9)
