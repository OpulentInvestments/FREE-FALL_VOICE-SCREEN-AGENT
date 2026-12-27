// Builds the installer:
//
//     npm run pack                       everything that lies in this repository
//     npm run pack -- --built            the same, with the program that was built last
//     npm run pack -- --large            also the speech model for the languages of India, 1.4 GB
//
// XENODE_PACK   a folder with the parts that are not in the repository, laid out as in parts.json. What is not there is left out, and the app says
//               so. Nothing else in that folder is looked at.
// XENODE_SIGN   the private key: this version is described and signed for those who have the app already. See sign.mjs.
//
// Needs Node, Rust and, once, `npm ci`. Tauri fetches NSIS when it is not on this PC yet.

import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import { createRequire } from "node:module";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { describe } from "./sign.mjs";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.dirname(HERE);
const TRIPLE = "x86_64-pc-windows-msvc";
// A folder of its own: an app that was started from the usual one would be in the way
const TARGET = path.resolve(process.env.CARGO_TARGET_DIR ?? path.join(ROOT, "target", "pack"));
const STAGE = path.join(TARGET, "parts");
const PACK = process.env.XENODE_PACK;

const told = (text) => console.log(text);
const size = (bytes) => (bytes < 1e6 ? `${Math.ceil(bytes / 1e3)} KB` : `${(bytes / 1e6).toFixed(1)} MB`);
const has = (flag) => process.argv.includes(flag);

function fail(text) {
  console.error(text);
  process.exit(1);
}

function run(program, args, more = {}) {
  const done = spawnSync(program, args, { cwd: ROOT, stdio: "inherit", maxBuffer: 1 << 28, ...more });
  if (done.error) fail(`${program}: ${done.error.message}`);
  if (done.status !== 0) fail(`${program} ended with ${done.status}.`);
  return done.stdout;
}

function hash(file) {
  const sum = createHash("sha256");
  const from = fs.openSync(file, "r");
  const piece = Buffer.alloc(1 << 20);
  for (let many; (many = fs.readSync(from, piece)) > 0; ) sum.update(piece.subarray(0, many));
  fs.closeSync(from);
  return sum.digest("hex");
}

/// All files below a folder, with slashes and from the folder on.
function below(folder, from = "") {
  if (!fs.existsSync(path.join(folder, from))) return [];
  return fs
    .readdirSync(path.join(folder, from), { withFileTypes: true })
    .flatMap((one) => {
      const name = path.posix.join(from, one.name);
      return one.isDirectory() ? below(folder, name) : [name];
    })
    .sort();
}

/// The files that a line of parts.json stands for: where they lie, and where they go.
function found(line) {
  if (typeof line !== "string") {
    const from = [line.to, ...line.from].find((name) => fs.existsSync(path.join(PACK, name)));
    return from ? [{ from, to: line.to }] : [];
  }
  if (!line.includes("*")) return fs.existsSync(path.join(PACK, line)) ? [{ from: line, to: line }] : [];
  const folder = line.slice(0, line.indexOf("*")).replace(/[^/]*$/, "");
  const letters = line.replace(/[.+?^${}()|[\]\\]/g, "\\$&").replace(/\*\*/g, "\0").replace(/\*/g, "[^/]*").replace(/\0/g, ".*");
  const wanted = new RegExp(`^${letters}$`);
  return below(path.join(PACK, folder))
    .map((name) => folder + name)
    .filter((name) => wanted.test(name))
    .map((name) => ({ from: name, to: name }));
}

/// Put a file into the installer.
function stage(from, to) {
  const place = path.join(STAGE, to);
  fs.mkdirSync(path.dirname(place), { recursive: true });
  try {
    fs.linkSync(from, place); // on the same disk nothing has to be copied
  } catch {
    fs.copyFileSync(from, place);
  }
}

const flat = (text) => text.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");

// ---- the program

/// It runs on every PC with Windows 10 or 11, without anything else, and says nothing about the PC on which it was built.
function build() {
  const registry = path.join(process.env.CARGO_HOME ?? path.join(process.env.USERPROFILE, ".cargo"), "registry", "src");
  const flags = ["-Ctarget-feature=+crt-static", `--remap-path-prefix=${registry}=crates`, `--remap-path-prefix=${ROOT}=.`];
  const env = {
    ...process.env,
    CARGO_TARGET_DIR: TARGET,
    CARGO_ENCODED_RUSTFLAGS: flags.join("\x1f"),
    CARGO_PROFILE_RELEASE_LTO: "fat",
    CARGO_PROFILE_RELEASE_CODEGEN_UNITS: "1",
    CARGO_PROFILE_RELEASE_STRIP: "symbols",
  };
  run("cargo", ["build", "--release", "--locked", "-p", "xenode-desktop"], { env });
}

// ---- the parts of others

function parts(all) {
  const taken = [];
  for (const one of all) {
    if (one.large && !has("--large")) {
      told(`  ${one.part}: left out, it is large. --large takes it.`);
      continue;
    }
    const files = PACK ? one.files.map((line) => found(line)) : [];
    if (!files.length || files.some((some) => !some.length)) {
      told(`  ${one.part}: not there. ${one.without}`);
      continue;
    }
    let sum = 0;
    for (const { from, to } of files.flat()) {
      stage(path.join(PACK, from), to);
      sum += fs.statSync(path.join(PACK, from)).size;
      taken.push({ file: to, part: one.part });
    }
    for (const licence of one.licences ?? []) {
      const file = licence.files.find((name) => fs.existsSync(path.join(PACK, name)));
      const to = `licences/${flat(licence.of)}.txt`;
      if (file) stage(path.join(PACK, file), to);
      else if (licence.usual) stage(usual(licence.usual), to);
      else fail(`The licence of ${licence.of} is missing. It has to lie at ${licence.files[0]}.`);
      taken.push({ file: to, part: one.part });
    }
    told(`  ${one.part}: ${size(sum)}${one.own ? `. ${one.own}` : ""}`);
  }
  const wants = new Set(all.filter((one) => one.runtime).map((one) => one.part));
  if (taken.some((one) => wants.has(one.part))) runtime(taken);
  return taken;
}

/// The libraries of others need those of Visual C++. A new PC may not have them, so they lie beside the program.
function runtime(taken) {
  for (const name of ["vcruntime140.dll", "vcruntime140_1.dll", "msvcp140.dll", "msvcp140_1.dll", "vcomp140.dll"]) {
    const file = [path.join(PACK, name), path.join(process.env.SystemRoot, "System32", name)].find((one) => fs.existsSync(one));
    if (!file) fail(`${name} is missing. It comes with the Visual C++ Redistributable.`);
    stage(file, name);
    taken.push({ file: name, part: "Visual C++ runtime" });
  }
}

/// The usual text of a licence, as one of the crates brings it along.
function usual(name) {
  const folder = path.dirname(crates().find((one) => one.name === "sha2").manifest_path);
  const file = { "Apache-2.0": "LICENSE-APACHE" }[name];
  return path.join(folder, file);
}

let known;
/// The crates that are in the program, those of others only.
function crates() {
  if (known) return known;
  const args = ["metadata", "--format-version", "1", "--locked", "--filter-platform", TRIPLE];
  const all = JSON.parse(run("cargo", args, { stdio: ["ignore", "pipe", "inherit"] }));
  const packages = new Map(all.packages.map((one) => [one.id, one]));
  const nodes = new Map(all.resolve.nodes.map((one) => [one.id, one]));
  const own = new Set(all.workspace_members);
  const seen = new Set();
  const next = [all.packages.find((one) => one.name === "xenode-desktop").id];
  while (next.length) {
    const id = next.pop();
    if (seen.has(id)) continue;
    seen.add(id);
    for (const one of nodes.get(id).deps) if (one.dep_kinds.some((kind) => kind.kind === null)) next.push(one.pkg);
  }
  known = [...seen].filter((id) => !own.has(id)).map((id) => packages.get(id));
  return known.sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version));
}

/// Whose work is in the program, and under which licence. Each text stands there once.
function licences() {
  const texts = new Map();
  const lines = [];
  for (const one of crates()) {
    lines.push(`${one.name} ${one.version} · ${one.license ?? "see below"} · ${one.repository ?? one.homepage ?? "crates.io"}`);
    const folder = path.dirname(one.manifest_path);
    for (const name of fs.readdirSync(folder).filter((name) => /^(licen[cs]e|copying|copyright|notice|unlicense)/i.test(name))) {
      const file = path.join(folder, name);
      if (!fs.statSync(file).isFile()) continue;
      const text = fs.readFileSync(file, "utf8").replace(/\r/g, "").trim();
      texts.set(text, [...(texts.get(text) ?? []), `${one.name} ${one.version}`]);
    }
  }
  const line = "-".repeat(100);
  const all = [...texts].map(([text, names]) => `${line}\n${names.join(", ")}\n${line}\n\n${text}\n`);
  const head = `This app is made with the work of others. These are the ${lines.length} crates in it, and their licences.\n`;
  fs.mkdirSync(path.join(STAGE, "licences"), { recursive: true });
  fs.writeFileSync(path.join(STAGE, "licences", "rust.txt"), [head, lines.join("\n"), "", ...all].join("\n"));
  return { file: "licences/rust.txt", part: "the program" };
}

// ---- the installer

function bundle(version) {
  const resources = Object.fromEntries(below(STAGE).map((name) => [path.join(STAGE, name).replaceAll("\\", "/"), name]));
  const more = path.join(TARGET, "pack.conf.json");
  fs.writeFileSync(more, JSON.stringify({ version, bundle: { resources } }, null, 1));
  const tauri = createRequire(import.meta.url).resolve("@tauri-apps/cli/tauri.js");
  const env = { ...process.env, CARGO_TARGET_DIR: TARGET };
  run(process.execPath, [tauri, "bundle", "--bundles", "nsis", "--config", more], { env });
}

function main() {
  const about = JSON.parse(fs.readFileSync(path.join(HERE, "tauri.conf.json"), "utf8"));
  const version = /\[workspace\.package\][^[]*?\nversion = "([^"]+)"/.exec(fs.readFileSync(path.join(ROOT, "Cargo.toml"), "utf8"))[1];
  if (PACK && !fs.existsSync(PACK)) fail("XENODE_PACK names a folder that is not there.");
  if (!has("--built")) build();
  const program = path.join(TARGET, "release", "xenode-desktop.exe");
  if (!fs.existsSync(program)) fail("The program was not built yet.");

  told(`\nThe parts of ${about.productName} ${version}`);
  fs.rmSync(STAGE, { recursive: true, force: true });
  const taken = [licences(), ...parts(JSON.parse(fs.readFileSync(path.join(HERE, "parts.json"), "utf8")))];
  // The list tells the user what is there, and the one who removes the app what has to go
  const lines = taken.map(({ file, part }) => {
    const place = path.join(STAGE, file);
    return [file.replaceAll("/", "\\"), fs.statSync(place).size, hash(place), part].join("\t");
  });
  fs.writeFileSync(path.join(STAGE, `packed-${version}.txt`), `${lines.join("\r\n")}\r\n`);

  const folder = path.join(TARGET, "release", "bundle", "nsis");
  fs.rmSync(folder, { recursive: true, force: true });
  bundle(version);
  const setup = path.join(folder, fs.readdirSync(folder).find((name) => name.endsWith("-setup.exe")));
  const sum = hash(setup);
  told(`\n${setup}\n  ${size(fs.statSync(setup).size)}, the program alone ${size(fs.statSync(program).size)}\n  SHA-256 ${sum}`);
  if (process.env.XENODE_SIGN) {
    const news = process.env.XENODE_NEWS ?? "";
    for (const file of describe({ setup, sum, version, product: about.identifier, news })) told(`  ${file}`);
  }
}

main();
