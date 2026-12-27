"""What fields and buttons are called, which host an address bar shows, and the code in a message."""

import random

WANTED = {"vault.host": 1200, "vault.called": 1500, "vault.code_in": 1200}

FIELDS = "Email|E-Mail oder Telefon|User name|username|User ID|Phone number|Account name|Login|Benutzername|Nutzername|Anmeldename|Telefonnummer|Handynummer|Identifiant|Nom d'utilisateur|Téléphone|Courriel|Correo electrónico|Usuario|Teléfono|Current password|Old password|Existing password|Aktuelles Passwort|Altes Kennwort|Bisheriges Passwort|Mot de passe actuel|Ancien mot de passe|Contraseña actual|Contraseña antigua|New password|Repeat|Verification code|PIN|OTP|Enter the OTP|One-time password|onetime|6-digit number|Authenticator app|Einmalpasswort|Bestätigungscode|Sicherheitscode|Código|Card number|Card no|Card nr.|CVV|CVC|CVC2|cvv2|Postal code|Postcode|ZIP|Country|Area code|Promo code|Coupon|Discount|Voucher|Gift card|Referral|Invite code|Kartennummer|Postleitzahl|Gutschein|Carte bancaire|Numéro de carte|Numéro de la carte|Número de tarjeta|Número de la tarjeta|Cupón|Cupon|Search|Suchen|Rechercher|Buscar|Research|Security code|Card code|Prüfnummer|Prüfziffer|Código de seguridad|Expiry date|Expires|Valid thru|Valid until|MM / YY|mm/yy|Gültig bis|Ablaufdatum|Caducidad|Vencimiento|Mobile|Móvil|Phones|Email code|Search by email|Postcode finder|Newsletter|Comment|Message to Asha|Goldstein|Actually|Alter|Alte|Kold|Emailadresse|loginname|E mail|PINs|pinned|barcode|decode|promotion|cards|zipper|discover|country code|மின்னஞ்சல்|कूट|".split("|")
BUTTONS = "Sign in|Sign In|SIGN IN|Log in|Login|Log-in|Continue|Next|Anmelden|Einloggen|Weiter|Se connecter|Connexion|Continuer|Suivant|Iniciar sesión|Entrar|Acceder|Continuar|Siguiente|Verify|Confirm|Submit|Bestätigen|Überprüfen|Vérifier|Valider|Verificar|Confirmar|Sign up|Register|Join|Create account|Create my account|Create password|Save|Save changes|Change password|Update password|Set password|Reset password|Registrieren|Konto erstellen|Passwort ändern|Passwort speichern|Speichern|S'inscrire|S’inscrire|Créer un compte|Créer mon compte|Enregistrer|Registrarse|Crear cuenta|Guardar|Sign in with Example ID|Forgot password?|Help|Next →|→ Next|» Continue «|Sign in, please|Log in!|  Log   in  |Sign\u00a0in|Sign_in|Sign.in|Sign-in|Continue as Asha|Continue with a code|Nächste|Save and continue|Not now|'Next'|உள்நுழை|".split("|")
HOSTS = "example.com|www.example.com|Example.COM|login.example.co.uk|xn--bcher-kva.example|bücher.example|BÜCHER.example|www.bücher.example|straße.example|உதாரணம்.example|उदाहरण.example|例え.テスト|例え。テスト|مثال.example|παράδειγμα.example|пример.example|ПРИМЕР.example|\u0430ccounts.example.com|ex\u00adample.com|e\u0301xample.com|éxample.com|ﬁne.example|localhost|127.0.0.1|[::1]|www.|www.www.example.com|a..b|.example.com|example.com.|ü.|{long}.example|{long}ü.example|ex ample.com|exa_mple.com|".split("|")


def names(vault, text):
    """Which of the patterns say something about this name."""
    those = [vault.USER, vault.OLD, vault.CODE, vault.OTHER, vault.SEARCH, *vault.NAMES.values()]
    return "".join("1" if one.search(text) else "0" for one in those)


def more(notes):
    from ffdrive import vault

    dice = random.Random(27)
    for name in FIELDS:
        for text in (name, name.lower(), name.upper(), f"Your {name}", f"{name} *", f"{name.replace(' ', '  ')} (required)", f"{name}, {dice.choice(FIELDS)}", f"{name}{dice.choice(FIELDS)}"):
            notes.add("names", [text], names(vault, text))
    for name in BUTTONS:
        for text in (name, name.lower(), name.upper(), f"{name}…", f"{name} now", f"{name} {dice.choice(BUTTONS)}"):
            for words in (vault.SEND, vault.CHECK, vault.CREATE):
                notes.add("called", [text, [vault.SEND, vault.CHECK, vault.CREATE].index(words)], vault.called(text, words))
    for host in HOSTS:
        host = host.replace("{long}", "a" * 62)
        for form in ("{}", "https://{}", "http://{}/", "{}/login?next=/home", "https://{}:8443/x#top", "asha@{}", "https://asha:pw@{}/", " {} ", "about:{}", "edge://{}/", "file:///C:/{}", "{}:99999", "Search {}"):
            vault.host(form.format(host))
    scripts = ["abcdefghijklmnopqrstuvwxyz0123456789-", "äöüßéèçñøåæœ", "абвгдежзиклмн", "αβγδεζηθικς", "அஆஇஈஉகசடதபம்ி", "अआइईउकखगत्ि", "אבגדה", "ابتثج", "日本語例示中文", "한국어"]
    for _ in range(500):
        letters = dice.choice(scripts) + (dice.choice(scripts) if dice.random() < 0.3 else "")
        vault.host(".".join("".join(dice.choice(letters) for _ in range(dice.randint(1, 14))) for _ in range(dice.randint(1, 3))))
    words = "code|Code|CODE|pin|password|otp|OTP|passcode|login|verification|your|is|the|Example|for|expires in|minutes|at|call|order|do not share|Your code is|encode|codes|use".split("|")
    numbers = "482913|4829|482 913|482-913|48291|4829137|48291376|482913765|12|123|2027|10:30|4829.13|+91 98765 43210|1,234|G-482913|482 9137|48 29 13|٤٨٢٩١٣".split("|")
    ends = " |, |. |: |! |\n| - |? | (|) ".split("|")
    said = ["Your Example code is 482913. Do not share it.", "482913 is your Example verification code", "Use 482-913 as your one-time password", "Asha: the code was 1111\nAsha: no, the code is 2222", "Meet me at 1030 for the code review", "Your OTP for login is 4829 and expires in 10 minutes", "PIN: 4711", "The password for the door is 12345678", "code " + "x" * 59 + " 482913", "code " + "x" * 61 + " 482913", "482913 " + "x" * 50 + " code", "482913 " + "x" * 52 + " code", ""]
    for text in said + ["".join(dice.choice([*words, *words, *numbers]) + dice.choice([*ends[:1] * 6, *ends]) for _ in range(dice.randint(2, 12))) for _ in range(550)]:
        vault.code_in(text), vault.code_in(text, True)
