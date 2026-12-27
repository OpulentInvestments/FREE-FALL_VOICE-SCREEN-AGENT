# The installer and new versions

The app is one program that paints its own windows. Tauri only packs it.

## Build the installer

Needs Rust with the tools for `x86_64-pc-windows-msvc`, Node, and once `npm ci`.

```powershell
npm run pack
```

The installer lies in `target\pack\release\bundle\nsis` afterwards. Its size and its SHA-256 are told at the end. `npm run pack -- --built` packs the program that was built last once more.

The build has a folder of its own, `target\pack`, because an app that runs from the usual one would be in the way. The program needs nothing else on the PC, and no path of the PC on which it was built is in it.

## What does not lie in this repository

Models, libraries of others, the bought typeface and the addresses of your servers are no part of the source. `parts.json` says which files these are, and what the app cannot do without them. Put them into a folder somewhere else, laid out as it stands there, and name it:

```powershell
$env:XENODE_PACK = "D:\parts"
npm run pack
```

- Only files that `parts.json` knows are taken. What is not there is left out. The app works without it, and says so in its last messages (Settings, Help).
- The speech model for the languages of India has 1.4 GB. `npm run pack -- --large` takes it along.
- The licences of the parts and of all crates go into the folder `licences`. When one is missing, nothing is packed.
- `packed-VERSION.txt` lists every file with its size and its SHA-256. The uninstaller takes away what stands there.
- **An installer with the typeface or with `freefall.env` is only for yourself.** The typeface may not be given away, and the addresses are those of your servers.
- Codex is not packed. It has 406 MB, and the app finds it where npm has put it. Without it the app asks the AI directly.

## What the installer does

For this user only, without an administrator:

- the program goes to `%LOCALAPPDATA%\Programs\NAME`, a sign into the Start menu, an entry into the list of apps;
- an app that runs from there is asked to close itself, and no other one. The new program is there as a whole before the old one goes;
- the things of the user in `%LOCALAPPDATA%` stay, also when the app is removed. A box on the last page throws them away as well.

| | |
| --- | --- |
| `setup.exe /S` | asks nothing |
| `setup.exe /S /AGAIN` | starts the app afterwards |
| `setup.exe /S /D=C:\some folder` | another folder. Always the last word, and without quotation marks |
| `uninstall.exe /S` | removes it, and keeps what it knows about the user |
| `uninstall.exe /S /FORGET` | throws that away too, with the keys in the Credential Manager |

Try it, on a desktop that nobody sees:

```powershell
$env:XENODE_INSTALLER = (Get-Item target\pack\release\bundle\nsis\*-setup.exe).FullName
cargo test -p xenode-desktop --test installed -- --nocapture
```

The installer has no certificate of a company. A browser that has downloaded it will warn about an unknown publisher. For a certificate see `signCommand` in the settings of Tauri.

## New versions

Without an address and a public key there are no updates: the app never asks anybody, and never mentions them.

**Once:** make a pair of keys. The private one must never get into a repository, and the tool does not write it into one. Keep a copy of it and its password in a safe place: without it, no app that you have given away can ever get a new version.

```powershell
node src-tauri\sign.mjs new E:\safe\updates.pem
```

The public one goes into `update.pub`. Commit that, and build. From then on the app knows whose signature counts.

**Where:** the address of the description, with encryption, stands in `freefall.env` (in the folder with the parts, or in the folder of the user):

```
XENODE_UPDATES=https://example.com/app/new.json
```

**Each time:** raise `version` in the `Cargo.toml` of the workspace, and pack with the key.

```powershell
$env:XENODE_SIGN = "E:\safe\updates.pem"
$env:XENODE_NEWS = "It hears you better."
npm run pack
```

Put the installer, `new.json` and `new.json.sig` to that address, the installer first.

The app looks two minutes after its start and then once a day. It checks the signature, the name of the product, and that the number is higher than its own. In a quiet moment it asks the user. After a yes it brings the installer, compares its size and its SHA-256, looks at it once more while nobody can change it, and starts it. After a no it does not ask about the same version for a week. “Update Freefall” and “Is there a new version of Freefall?” ask at once.

So a stolen server can hold back a new version, but it can neither invent one nor bring back an old one.
