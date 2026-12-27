"""What has to stay on this PC, in what is said and in what stands on the screen, and what app and site names mean."""

import random

from common import made, phrases, spoiled, tested

WANTED = {
    "cloud.withheld": 5000, "cloud._numbers": 1500, "cloud._spelled": 1200, "cloud.valued": 1500, "cloud._runs": 900,
    "cloud_drive.secret": 1500, "cloud_drive.tells": 2500, "cloud_drive.veiled": 2500, "cloud_drive.bare": 700, "cloud_drive.theirs": 1500,
    "cloud_drive.speaks": 1200, "cloud_drive.masked": 1800, "cloud_drive.without_codes": 900, "cloud_drive.codes": 700, "cloud_drive.hidden": 1200,
    "cloud_drive.safe_context": 1500, "cloud_drive.named_apps": 900,
    "launcher.normalize": 700, "launcher.resolve_url": 900, "launcher.valid_https": 500, "launcher.search_url": 500,
}  # fmt: skip


def more(notes):
    from ffdrive import cloud, cloud_drive, launcher, spelling

    dice = random.Random(9)
    names = "password|passwort|Contraseña|one-time code|OTP|PIN|CVV|card number|Verification code|API key|user name|e-mail|Forgot password?|New password|Search|Message|recovery key|Kennwort|Card holder|zip code|promo code|Codice|பாஸ்வேர்ட்|कोड|Name|Subject|IBAN|Secret question".split("|")
    values = "tiger77|T1ger!24|4 8 2 9 1 7|482917|4111 1111 1111 1111|378282246310005|sk-abcdefghijklmnop1234|AIzaSyA1234567890abcdef|2024|12:45|3.50|$59|hunter2|blue bird|123-45-6789|0049 151 2345678|12/27|ghp_abcdef1234567890abcdef|ending in 4242|•••• 4242|x9$Kq2|G-482917|room 204|a3f5c9d1e7b24680a3f5c9d1e7b24680|one two three four five|alpha bravo seven kilo".split("|")
    frames = "{n}|{n}: {v}|{n} {v}|my {n} is {v}|{v}|your {n} is {v}. Do not share it|{v} is your {n}|{n} {v} | Save|field {n} #3 = \"{v}\"|text {v} #7|enter {v}|The {n} was {v}|call me at {v}|flight {v} at noon|{n} field|show the {n}|reset my {n}|what is my {n}|{n} = {v}, user omar|open {v}|it says {v}".split("|")
    lines = [frame.replace("{n}", dice.choice(names)).replace("{v}", dice.choice(values)) for frame in frames for _ in range(55)]
    lines += made(cloud, 16) + made(cloud_drive, 16) + phrases()
    lines = [line for line in dict.fromkeys(lines) if line.strip()]
    for line in lines:
        cloud.withheld(line), cloud._numbers(line), cloud._spelled(line), cloud.valued(line), cloud._runs(line)
        for function in ("secret", "tells", "veiled", "bare", "theirs", "speaks"):
            getattr(cloud_drive, function)(line)
        cloud_drive.masked(line), cloud_drive.masked(line, True), cloud_drive.named_apps(line)
    before = ["my password is", "the code is", "my pin", "type", "the number is", "and then", "my card number is 4111", "open the", "password:", "what is my password"]
    for _ in range(900):
        cloud.withheld(dice.choice([*values, *phrases()[:200]]), dice.choice(before))
    spelled = [*spelling.WORDS, *spelling.DIGITS, "capital", "at sign", "dash", "double", "four", "eight", "2:30 p.m.", "times", "the", "room"]
    for _ in range(700):
        cloud.withheld(" ".join(dice.choice(spelled) for _ in range(dice.randint(2, 8))))
    for _ in range(700):
        some = [dice.choice(lines) for _ in range(dice.randint(1, 8))]
        cloud_drive.without_codes(some)
        cloud_drive.safe_context("\n".join(some))
    roles = ["AXStaticText", "AXTextField", "AXTextArea", "AXComboBox", "AXCell", "AXGroup", "AXButton", "AXLink", "AXIncrementor"]
    for _ in range(900):
        entries = [
            dict(title=dice.choice([dice.choice(names), dice.choice(values), dice.choice(lines)[:60], ""]), rect=(dice.randrange(0, 700, 20), dice.randrange(0, 200, 12), dice.choice([40, 120, 300]), dice.choice([14, 20, 40])), role=dice.choice(roles), locked=dice.random() < 0.1)
            for _ in range(dice.randint(1, 7))
        ]
        cloud_drive.hidden(entries), cloud_drive.hidden(entries, words=False), cloud_drive.codes(entries)
    # names of apps and sites, with a Start menu of our own
    launcher._start_apps = dict(paint="paint-id", **{"snipping tool": "snip-id", "claude": "claude-id", "obs studio": "obs-id", "youtube music": "ytm-id", "photos": "photos-id"})
    launcher._closed_apps.clear()
    launcher._closed_apps.update({"windows powershell": "ps-id", "windows powershell ise": "psi-id", "command prompt": "cmd-id", "registry editor": "reg-id", "windows terminal": "wt-id"})
    launcher._asked.append(1)
    start, closed = dict(launcher._start_apps), dict(launcher._closed_apps)
    asked = [*launcher.APPS, *launcher.SITES, *start, *closed, *launcher.APP_ALIASES, "cmd", "power shell", "powershell", "terminal", "claude app", "obs studio app", "paint app", "the calculator", "my browser", "nothing like that", "", "regedit", "ab", "command line"]
    for allowed in ([], ["windows powershell"], ["command prompt", "registry editor"]):
        launcher._allowed.clear()
        launcher._allowed.update(allowed)
        for name in asked:
            for given in (name, f"The {name}", f"{name} app"):
                notes.add("launcher.resolve_app", [given, allowed, list(start.items()), list(closed.items())], launcher.resolve_app(given))
                notes.add("launcher.closed_app", [given, list(start.items()), list(closed.items())], launcher.closed_app(given))
    launcher._allowed.clear()
    urls = [url for url, _ in launcher.SITES.values()] + "youtube.com|www.youtube.com/music|http://example.com/a b|https://example.com|https://user:pw@example.com|https://localhost/x|https://10.0.0.1|https://[::1]/|https://printer.local|example.org/path?q=1#top|HTTPS://Example.COM/|ftp://example.com|https://exa mple.com|https://example.com/<x>|foo|a.b|https://|https://@example.com|https://:@example.com|https://ex℀mple.com|https://münchen.de/ü|reddit.com|mail.google.com|gmail.com/|github.com/torvalds/linux|https://example.com:99999/|https://example.com:x/|https://a[b.com|music.youtube.com/watch".split("|")
    for url in urls:
        for given in (url, url.removeprefix("https://"), url + "/", f'"{url}"', "the " + url):
            launcher.resolve_url(given), launcher.valid_https(given), launcher.normalize(given)
    for name in asked:
        launcher.resolve_url(name), launcher.normalize(f"  the {name} app. ")
    for engine in [*launcher.SEARCH, *launcher.SEARCH_ALIASES, "Google website", "nowhere"]:
        for words in ("train times to Chennai", "50% off & more/less", "பாட்டு", " ", "a+b=c?", "ü ß"):
            launcher.search_url(engine, words)
