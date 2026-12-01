#!/usr/bin/env node

import { readFileSync, writeFileSync } from "node:fs";

const root = new URL("../", import.meta.url);
const read = (filename) => readFileSync(new URL(filename, root), "utf8");
const { name, version } = JSON.parse(read("package.json"));

if (name !== "whisperbuddy" || !/^\d+\.\d+\.\d+(?:-[\w.-]+)?(?:\+[\w.-]+)?$/.test(version)) {
  throw new Error("package.json must declare a WhisperBuddy version.");
}

const files = [
  ["package-lock.json", (text) => {
    const lock = JSON.parse(text);
    if (lock.name !== name || lock.packages?.[""]?.name !== name) {
      throw new Error("package-lock.json must describe the WhisperBuddy package.");
    }
    lock.version = version;
    lock.packages[""].version = version;
    return JSON.stringify(lock, null, 2) + "\n";
  }],
  ["src-tauri/tauri.conf.json", (text) => {
    const config = JSON.parse(text);
    config.version = version;
    return JSON.stringify(config, null, 2) + "\n";
  }],
  ["src-tauri/Cargo.toml", (text) => replaceVersion(text, /^(version = )"[^"]*"/m, "Cargo.toml")],
  ["src-tauri/Cargo.lock", (text) => replaceVersion(text, /(\[\[package\]\]\r?\nname = "whisperbuddy"\r?\nversion = )"[^"]*"/, "Cargo.lock")],
];

function replaceVersion(text, pattern, filename) {
  if (!pattern.test(text)) throw new Error(`Missing WhisperBuddy version in ${filename}.`);
  return text.replace(pattern, (_, prefix) => `${prefix}"${version}"`);
}

const updates = files.map(([filename, update]) => {
  const current = read(filename);
  return [filename, current, update(current)];
});

for (const [filename, current, next] of updates) {
  if (current !== next) writeFileSync(new URL(filename, root), next);
}
console.log(`WhisperBuddy version synchronized at ${version}.`);
