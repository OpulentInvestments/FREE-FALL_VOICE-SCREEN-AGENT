// The keys for new versions. An app only takes a version that was signed with the private key to the public one that was built into it.
//
//     node src-tauri/sign.mjs new FILE        makes a pair: the private key goes into FILE, the public one into src-tauri/update.pub
//     XENODE_SIGN=FILE npm run pack           describes the installer in new.json and signs that in new.json.sig
//
// The private key is asked for a password each time, unless XENODE_SIGN_PASSWORD holds it.

import { execFileSync } from "node:child_process";
import { createPrivateKey, createPublicKey, generateKeyPairSync, sign } from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const PUBLIC = path.join(HERE, "update.pub");
// The same as MARK in crates/update
const MARK = Buffer.from("a new version of the app\n");

function fail(text) {
  console.error(text);
  process.exit(1);
}

/// Ask for a word without showing it.
function password(question) {
  if (process.env.XENODE_SIGN_PASSWORD) return process.env.XENODE_SIGN_PASSWORD;
  const ask = `$one = Read-Host -AsSecureString '${question}'; [Net.NetworkCredential]::new('', $one).Password`;
  const said = execFileSync("powershell.exe", ["-NoProfile", "-Command", ask], { stdio: ["inherit", "pipe", "inherit"] });
  return said.toString("utf8").trim();
}

/// The 32 bytes of a public key, in Base64.
const plain = (key) => createPublicKey(key).export({ type: "spki", format: "der" }).subarray(-32).toString("base64");

/// Whether a file would lie in a repository, from where it may get into the world.
function published(file) {
  for (let folder = path.dirname(file); ; folder = path.dirname(folder)) {
    if (fs.existsSync(path.join(folder, ".git"))) return true;
    if (folder === path.dirname(folder)) return false;
  }
}

function pair(file) {
  if (published(file)) fail("Not there: that folder is a repository, and nobody but you may ever have this key.");
  if (fs.existsSync(file)) fail("There is a file with this name already. A key that is lost cannot be made again, so it is not written over.");
  const passphrase = password("A password for the new key");
  if (passphrase.length < 12) fail("Take a password with 12 letters or more.");
  const { privateKey } = generateKeyPairSync("ed25519");
  fs.writeFileSync(file, privateKey.export({ type: "pkcs8", format: "pem", cipher: "aes-256-cbc", passphrase }), { flag: "wx" });
  const head = fs.readFileSync(PUBLIC, "utf8").split(/\r?\n/).filter((line) => line.startsWith("#"));
  fs.writeFileSync(PUBLIC, `${[...head, plain(privateKey)].join("\n")}\n`);
  console.log(`The private key lies in ${file}. Keep a copy of it, and the password, in a safe place.`);
  console.log("Without it no app that you have given away can ever get a new version. Commit src-tauri/update.pub.");
}

/// Describe an installer and sign that. Gives both files. They belong beside the installer, at the address that the apps know.
export function describe({ setup, sum, version, product, news }) {
  const file = process.env.XENODE_SIGN;
  const pem = fs.readFileSync(file, "utf8");
  const key = createPrivateKey({ key: pem, passphrase: pem.includes("ENCRYPTED") ? password("The password of the key") : undefined });
  const known = fs.readFileSync(PUBLIC, "utf8").split(/\r?\n/).find((line) => line.trim() && !line.startsWith("#"));
  if (known !== plain(key)) fail("This key does not belong to src-tauri/update.pub. No app would take what it signs.");
  const about = { product, version, file: path.basename(setup), size: fs.statSync(setup).size, sha256: sum, news };
  const text = Buffer.from(`${JSON.stringify(about, null, 2)}\n`);
  const [to, signed] = ["new.json", "new.json.sig"].map((name) => path.join(path.dirname(setup), name));
  fs.writeFileSync(to, text);
  fs.writeFileSync(signed, `${sign(null, Buffer.concat([MARK, text]), key).toString("base64")}\n`);
  return [to, signed];
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [what, file] = process.argv.slice(2);
  if (what === "new" && file) pair(path.resolve(file));
  else fail("node src-tauri/sign.mjs new FILE");
}
