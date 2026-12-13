#!/usr/bin/env node
// Stage the pinned ONNX Runtime and local retrieval model for the Apple Silicon bundle.
// The app loads it only when running a local ONNX model.

import { createHash } from "crypto";
import { execFileSync } from "child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "fs";
import { tmpdir } from "os";
import { dirname, join } from "path";
import { fileURLToPath } from "url";
import { fetchWithRetry } from "./fetch-retry.mjs";

// Must be >= the ONNX Runtime minor version the `ort` crate targets (ort 2.0.0-rc.12 → 1.24).
const ORT_VERSION = "1.24.2";

// Microsoft also publishes the standalone C library in its macOS wheel.
const MAC_ARM64_WHEEL_URL = `https://files.pythonhosted.org/packages/23/1c/38af1cfe82c75d2b205eb5019834b0f2b0b6647ec8a20a3086168e413570/onnxruntime-${ORT_VERSION}-cp312-cp312-macosx_14_0_arm64.whl`;
const MAC_ARM64_WHEEL_SHA256 = "d8a50b422d45c0144864c0977d04ad4fa50a8a48e5153056ab1f7d06ea9fc3e2";
const MAC_ARM64_DYLIB_SHA256 = "94e1e79a7eae49dd6dec88c2ada0bf30ed2f04f02dd03abc12d7d8ebed92cdfa";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const outDir = join(root, "src-tauri", "ort");
const stampPath = join(outDir, ".version");

const sha256 = (buf) => createHash("sha256").update(buf).digest("hex");
const isCurrent = (fileName) =>
  existsSync(join(outDir, fileName)) &&
  existsSync(stampPath) &&
  readFileSync(stampPath, "utf8").trim() === ORT_VERSION &&
  sha256(readFileSync(join(outDir, fileName))) === MAC_ARM64_DYLIB_SHA256;

async function download(url, expectedSha) {
  console.log(`[fetch-onnxruntime] downloading ${url}`);
  const res = await fetchWithRetry(url);
  const buf = Buffer.from(await res.arrayBuffer());
  const actual = sha256(buf);
  if (actual !== expectedSha) {
    throw new Error(`checksum mismatch for ${url}\n  expected ${expectedSha}\n  got      ${actual}`);
  }
  return buf;
}

async function stageMac() {
  const dylib = "libonnxruntime.dylib";
  if (isCurrent(dylib)) {
    console.log(`[fetch-onnxruntime] ${dylib} ${ORT_VERSION} already staged`);
    return;
  }
  const wheel = await download(MAC_ARM64_WHEEL_URL, MAC_ARM64_WHEEL_SHA256);
  const tmp = mkdtempSync(join(tmpdir(), "whisperbuddy-ort-"));
  try {
    const wheelPath = join(tmp, "onnxruntime.whl");
    writeFileSync(wheelPath, wheel);
    const library = execFileSync("/usr/bin/unzip", [
      "-p", wheelPath, `onnxruntime/capi/libonnxruntime.${ORT_VERSION}.dylib`,
    ], { maxBuffer: 64 * 1024 * 1024 });
    if (sha256(library) !== MAC_ARM64_DYLIB_SHA256) {
      throw new Error("checksum mismatch for the extracted ONNX Runtime library");
    }
    writeFileSync(join(outDir, dylib), library);
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
  writeFileSync(stampPath, ORT_VERSION + "\n");
  console.log(`[fetch-onnxruntime] staged ${dylib} ${ORT_VERSION}`);
}

try {
  if (process.platform !== "darwin" || process.arch !== "arm64") {
    throw new Error("WhisperBuddy requiere un Mac con Apple Silicon.");
  }
  mkdirSync(outDir, { recursive: true });
  await stageMac();
  execFileSync("/bin/bash", [join(root, "scripts", "stage-e5.sh")], { stdio: "inherit" });
} catch (error) {
  console.error(`[fetch-onnxruntime] ${error.message}`);
  process.exitCode = 1;
}
