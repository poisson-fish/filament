import { lstat, mkdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const tauri = fileURLToPath(new URL("../src-tauri/", import.meta.url));
const beforeTauri = "    super.onCreate(savedInstanceState)";
const initialize = "    io.crates.keyring.Keyring.initializeNdkContext(applicationContext)";

async function readSource(filename) {
  const info = await lstat(filename);
  if (!info.isFile() || info.size > 16 * 1024) {
    throw new Error("expected a bounded regular Kotlin source file");
  }
  return (await readFile(filename, "utf8")).replaceAll("\r\n", "\n");
}

// Tauri regenerates the Android host. Only modify its known activity entry
// point, before the superclass starts the native runtime and opens the store.
export async function prepareAndroid(javaRoot) {
  const activity = path.join(javaRoot, "com/filament/desktop/MainActivity.kt");
  const source = await readSource(activity);
  const lines = source.split("\n");
  const index = lines.indexOf(beforeTauri);
  if (lines[0] !== "package com.filament.desktop" ||
      !lines.includes("class MainActivity : TauriActivity() {") ||
      index < 1 || index !== lines.lastIndexOf(beforeTauri)) {
    throw new Error("unexpected Tauri Android activity template");
  }
  const ready = lines[index - 1] === initialize;
  if (source.split("initializeNdkContext").length !== (ready ? 2 : 1)) {
    throw new Error("unexpected Android credential initialization");
  }

  const bridge = path.join(javaRoot, "io/crates/keyring/Keyring.kt");
  const kotlin = await readSource(path.join(tauri, "android/Keyring.kt"));
  await mkdir(path.dirname(bridge), { recursive: true });
  try {
    await writeFile(bridge, kotlin, { flag: "wx" });
  } catch (error) {
    if (error.code !== "EEXIST") throw error;
    if (await readSource(bridge) !== kotlin) {
      throw new Error("unexpected Android credential bridge, regenerate the project");
    }
  }
  if (!ready) {
    lines.splice(index, 0, initialize);
    await writeFile(activity, lines.join("\n"));
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  await prepareAndroid(path.join(tauri, "gen/android/app/src/main/java"));
}
