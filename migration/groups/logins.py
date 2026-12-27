"""The store of the logins: what is written and read, codes of authenticators, new passwords, the file for other programs, and what belongs to
whom. All logins are invented."""

import random

WANTED = {"vault.origin": 0, "vault.domain": 0}
MOST = 3000


def more(notes):
    import json
    from base64 import b32encode
    from dataclasses import asdict

    from ffdrive import vault

    dice = random.Random(5)
    # ---- the key that comes out of words
    for words, salt in (
        ("kilo papa romeo delta echo mike", "000102030405060708090a0b0c0d0e0f"), ("Kilo  Papa Romeo\tdelta echo MIKE", "000102030405060708090a0b0c0d0e0f"),
        ("STRASSE straße Ärger ünd", "ffeeddccbbaa99887766554433221100"), ("", "00112233445566778899aabbccddeeff"), ("நான் ஒரு 6 வார்த்தை சொல்கிறேன் இங்கே", "10"),
    ):  # fmt: skip
        notes.add("vault.stretch", [words, salt], vault.stretch(words, bytes.fromhex(salt)).hex())
    # ---- codes
    seed = "1234567890" * 7
    for kind, size in (("sha1", 20), ("sha256", 32), ("sha512", 64)):
        secret = b32encode(seed[:size].encode()).decode()
        for at in (0, 29.99, 30, 59, 1111111109, 1111111111, 1234567890, 2000000000, 20000000000):
            for digits in (6, 8):
                notes.add("vault.code", [secret, at, digits, kind], vault.code(secret, at, digits, kind=kind))
    letters = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567"
    others = ["", " ", "=", "gezd gnbv gy3t qojq gezd gnbv gy3t qojq", "GEZD-GNBV-GY3T-QOJQ", "GEZDGNBVGY3TQOJQ======", "not a key!", "01890189", "ß2345678", "ÄBCDEFGH", "A", "AB", "ABC", "ABCD", "ABCDE", "ABCDEF", "ABCDEFG", "AB\u00a0CD", "K7#pQ2-b", "A=B=C=D"]
    for text in others + ["".join(dice.choice(letters) for _ in range(dice.randrange(1, 70))) for _ in range(300)]:
        for at in (45.0, 1_800_000_000 + dice.random() * 1e6):
            try:
                told = vault.code(text, at)
            except ValueError:
                told = None
            notes.add("vault.code", [text, at, 6, "sha1"], told)
    # ---- the text in the file
    signs = "abcXYZ019 _-.!\"\\/'€äßத😀\u2028\n\t\r\x01\x7f,;:{}[]"
    word = lambda most: "".join(dice.choice(signs) for _ in range(dice.randrange(most)))
    logins = []
    for n in range(120):
        one = vault.Login(dice.choice(["https://example.com", "https://login.example.com:8443", "C:\\Program Files\\App\\app.exe", word(20)]), word(8), word(20), word(30), word(12), word(30), [word(20) for _ in range(dice.randrange(3))], dice.choice([0, 1_800_000_000 + dice.random() * 1e8, 1766812345.0, 1766812345.25]), f"{dice.getrandbits(32):08x}")
        logins.append(one)
    for size in (0, 1, 2, 5, 40):
        some = dice.sample(logins, size)
        notes.add("the text in the file", [[asdict(one) for one in some]], json.dumps([asdict(one) for one in some]))
    for one in logins:
        notes.add("the text in the file", [[asdict(one)]], json.dumps([asdict(one)]))
        notes.add("vault.export", [[asdict(one)]], vault.export([one]))
    notes.add("vault.export", [[asdict(one) for one in logins[:9]]], vault.export(logins[:9]))
    notes.add("vault.export", [[]], vault.export([]))
    # ---- a new password: the numbers that chance gave, and what became of them
    for length in (4, 8, 12, 20, 64):
        for sets in (vault.SETS, vault.SETS[:3]):
            for _ in range(12):
                gave = []

                def choice(signs):
                    gave.append(dice.randrange(len(signs)))
                    return signs[gave[-1]]

                real, vault.secrets.choice = vault.secrets.choice, choice
                try:
                    made = vault.make(length, sets)
                finally:
                    vault.secrets.choice = real
                notes.add("vault.make", [length, len(sets), gave], made)
    # ---- where something belongs
    hosts = "example.com|accounts.example.com|www.example.com|example.co.uk|login.example.co.uk|asha.github.io|github.io|co.uk|com|localhost|app.localhost|localhost.evil.test|127.0.0.1|127.0.0.2|10.0.0.1|192.168.0.7|[::1]|[::2]|[2001:db8::1]|xn--ccounts-8fg.example.com|\u0430ccounts.example.com|münchen.de|example.com.|.example.com|-example.com|example-.com|exa_mple.com|a.b.c.d.example.org|example|EXAMPLE.COM|shop.example.com.au|example.in|foo.gov.in|user@example.com|user:pw@example.com|@example.com|:@example.com|example.com%2f.evil.test|example.com\\@evil.test|exa mple.com|".split("|")
    paths = ["", "/", "/login?next=/x#top", "/a b", "?q=1", "#x", "/../x", "//double"]
    ports = ["", ":443", ":80", ":8443", ":0", ":", ":99999", ":x", ":00443"]
    schemes = ["https://", "http://", "HTTPS://", "", "//", "ftp://", "file:///", "blob:https://", "data:text/html,https://", "about:", "chrome://", "edge://", "javascript:alert(1)//https://", "view-source:https://"]
    every = [scheme + host + port + path for scheme in schemes for host in hosts for port in ports for path in paths]
    some = [scheme + host for scheme in schemes[:2] for host in hosts] + dice.sample(every, 2600)
    some += ["", "about:blank", "about:srcdoc", " https://example.com", "https://example.com ", "ht\ntps://example.com", "https://[broken", "https://ex]ample.com", "https://accounts.example.com." + "a" * 190, "https:/example.com", "https:example.com", "https://"]
    for address in some:
        vault.origin(address), vault.domain(address)
