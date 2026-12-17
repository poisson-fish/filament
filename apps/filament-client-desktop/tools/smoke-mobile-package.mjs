#!/usr/bin/env node

import { execFile } from "node:child_process";
import { lstat, mkdir, realpath, writeFile } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { promisify } from "node:util";
import { measureInstallation } from "./verify-package.mjs";

const execFileAsync = promisify(execFile);

const APP_IDENTIFIER = "com.filament.desktop";
const MAX_CAPTURE_BYTES = 64 * 1024;
const MIN_OBSERVATION_MS = 250;
const MAX_OBSERVATION_MS = 30_000;
const DEFAULT_OBSERVATION_MS = 8_000;
const COMMAND_TIMEOUT_MS = 30_000;

function parseArguments(argv) {
  const options = {};
  for (let index = 0; index < argv.length; index += 2) {
    const flag = argv[index];
    const value = argv[index + 1];
    if (!flag?.startsWith("--") || value === undefined) {
      throw new Error("arguments must be provided as --name value pairs");
    }
    if (Object.hasOwn(options, flag)) {
      throw new Error(`duplicate argument: ${flag}`);
    }
    options[flag] = value;
  }

  const allowed = new Set([
    "--platform",
    "--package",
    "--device",
    "--evidence",
    "--observation-ms",
  ]);
  for (const flag of Object.keys(options)) {
    if (!allowed.has(flag)) {
      throw new Error(`unknown argument: ${flag}`);
    }
  }
  for (const required of ["--platform", "--package", "--device", "--evidence"]) {
    if (!options[required]) {
      throw new Error(`missing required argument: ${required}`);
    }
  }

  const observationValue = options["--observation-ms"];
  if (observationValue !== undefined && !/^\d+$/u.test(observationValue)) {
    throw new Error("observation time must be an integer");
  }
  const observationMs =
    observationValue === undefined
      ? DEFAULT_OBSERVATION_MS
      : Number.parseInt(observationValue, 10);
  validateObservationTime(observationMs);

  return {
    platform: options["--platform"],
    packagePath: path.resolve(options["--package"]),
    device: options["--device"],
    evidencePath: path.resolve(options["--evidence"]),
    observationMs,
  };
}

function validateObservationTime(observationMs) {
  if (
    !Number.isSafeInteger(observationMs) ||
    observationMs < MIN_OBSERVATION_MS ||
    observationMs > MAX_OBSERVATION_MS
  ) {
    throw new Error("mobile smoke observation time is out of bounds");
  }
}

async function validatePackage(platform, packagePath) {
  const requested = path.resolve(packagePath);
  const metadata = await lstat(requested);
  if (metadata.isSymbolicLink()) {
    throw new Error("mobile smoke package must not be a symbolic link");
  }
  const expectedDirectory = platform === "ios";
  if (
    (expectedDirectory && !metadata.isDirectory()) ||
    (!expectedDirectory && !metadata.isFile())
  ) {
    throw new Error("mobile smoke package type is invalid");
  }
  const expectedExtension = platform === "ios" ? ".app" : ".apk";
  if (path.extname(requested).toLowerCase() !== expectedExtension) {
    throw new Error("mobile smoke package format is invalid");
  }
  return realpath(requested);
}

function delay(milliseconds) {
  return new Promise((resolve) => {
    setTimeout(resolve, milliseconds);
  });
}

async function defaultCommandRunner(file, args) {
  return execFileAsync(file, args, {
    encoding: "utf8",
    maxBuffer: MAX_CAPTURE_BYTES,
    timeout: COMMAND_TIMEOUT_MS,
  });
}

async function runCommand(commandRunner, stage, file, args, { allowFailure = false } = {}) {
  try {
    const result = await commandRunner(file, args);
    return {
      stdout: String(result?.stdout ?? ""),
      stderr: String(result?.stderr ?? ""),
    };
  } catch (error) {
    if (allowFailure) {
      return { stdout: "", stderr: "" };
    }
    // Never include device paths, identifiers or raw process output.
    const cause = error?.killed ? "timeout" : "command error";
    throw new Error(`mobile smoke command failed during ${stage} (${cause})`);
  }
}

function exactAndroidDevice(device) {
  if (
    device.length > 128 ||
    !/^[A-Za-z0-9._:-]+$/u.test(device) ||
    device === "bootloader" ||
    device === "offline"
  ) {
    throw new Error("Android smoke device identifier is invalid");
  }
  return device;
}

function exactIosDevice(device) {
  if (!/^[0-9A-Fa-f-]{36}$/u.test(device)) {
    throw new Error("iOS smoke device identifier is invalid");
  }
  return device;
}

function parseAndroidPid(raw) {
  const value = raw.trim();
  if (!/^[1-9]\d{0,9}$/u.test(value)) {
    throw new Error("Android package did not remain alive");
  }
  return value;
}

function parseIosPid(raw) {
  const match = raw.trim().match(/^com\.filament\.desktop:\s+([1-9]\d{0,9})$/u);
  if (!match) {
    throw new Error("iOS package did not launch");
  }
  return Number.parseInt(match[1], 10);
}

function rejectMobileCrashLog(raw) {
  if (
    /FATAL EXCEPTION|Fatal signal|panicked at|hardened Tauri runtime failed|platform credential store is unavailable/iu.test(
      raw,
    )
  ) {
    throw new Error("mobile package reported a native startup failure");
  }
}

async function observeAndroid({
  device,
  verifyInstalled,
  observationMs,
  commandRunner,
  delayRunner,
}) {
  const adb = (stage, args, options) =>
    runCommand(commandRunner, stage, "adb", ["-s", device, ...args], options);

  await verifyInstalled();
  await adb("log reset", ["logcat", "-c"]);
  await adb("package stop", ["shell", "am", "force-stop", APP_IDENTIFIER]);
  const resolved = await adb("activity resolution", [
    "shell",
    "cmd",
    "package",
    "resolve-activity",
    // --brief also prints resolution metadata. Accept only the component.
    "--components",
    APP_IDENTIFIER,
  ]);
  const component = resolved.stdout.trim();
  if (
    component.length > 256 ||
    !/^com\.filament\.desktop\/[.A-Za-z_][.A-Za-z0-9_]*$/u.test(component)
  ) {
    throw new Error("Android package activity is invalid");
  }

  await adb("package launch", ["shell", "am", "start", "-W", "-n", component]);
  const inspect = async (stage) => {
    try {
      const result = await adb(stage, ["shell", "pidof", "-s", APP_IDENTIFIER]);
      return parseAndroidPid(result.stdout);
    } catch (error) {
      // A process that died during startup cannot pass PID verification.
      // Report only fixed categories from the bounded crash buffer.
      const crash = await adb("startup diagnosis", [
        "logcat", "-b", "crash", "-d", "-t", "60", "-v", "brief",
      ], { allowFailure: true });
      if (/android context was not initialized|platform credential store is unavailable/iu.test(crash.stdout)) {
        throw new Error("Android credential initialization failed");
      }
      if (/UnsatisfiedLinkError|No implementation found|dlopen failed/iu.test(crash.stdout)) {
        throw new Error("Android native library or JNI method unavailable");
      }
      rejectMobileCrashLog(crash.stdout);
      throw error;
    }
  };
  const initialPid = await inspect("initial process inspection");
  await delayRunner(observationMs);
  const observedPid = await inspect("process observation");
  if (observedPid !== initialPid) {
    throw new Error("Android package restarted during observation");
  }
  const logs = await adb("bounded crash-log inspection", [
    "logcat",
    "-d",
    "-v",
    "brief",
    "--pid",
    initialPid,
  ]);
  rejectMobileCrashLog(`${logs.stdout}\n${logs.stderr}`);
  await verifyInstalled();
  return initialPid;
}

async function smokeAndroid({
  packagePath,
  expected,
  device,
  observationMs,
  commandRunner,
  delayRunner,
}) {
  if (!["linux", "darwin"].includes(process.platform) && commandRunner === defaultCommandRunner) {
    throw new Error("Android package smoke requires a Linux or macOS host");
  }
  const serial = exactAndroidDevice(device);
  // The probe toggles airplane mode and uninstalls the app. Never run it on a phone.
  if (!/^emulator-[0-9]{4,5}$/u.test(serial)) {
    throw new Error("Android smoke requires a disposable emulator");
  }
  const adb = (stage, args, options) =>
    runCommand(commandRunner, stage, "adb", ["-s", serial, ...args], options);
  const verifyInstalled = async () => {
    const location = await adb("APK location", ["shell", "pm", "path", APP_IDENTIFIER]);
    // Only the single, directly installed smoke APK is in scope. Never send
    // arbitrary device output back through adb shell.
    const match = /^package:(\/data\/app\/(?:~~[A-Za-z0-9_=-]{1,128}\/)?com\.filament\.desktop-[A-Za-z0-9_=-]{1,128}\/base\.apk)$/u
      .exec(location.stdout.trim());
    if (!match) throw new Error("unexpected Android installation layout");
    const digest = await adb("APK measurement", ["shell", "sha256sum", match[1]]);
    const fields = digest.stdout.trim().split(/[ \t]+/u);
    if (fields.length !== 2 || fields[0] !== expected || fields[1] !== match[1]) {
      throw new Error("installed APK differs from the build reference");
    }
  };
  const observe = () => observeAndroid({
    device: serial, verifyInstalled, observationMs, commandRunner, delayRunner,
  });

  const state = await adb("device readiness", ["get-state"]);
  if (state.stdout.trim() !== "device") {
    throw new Error("Android smoke device is unavailable");
  }
  await adb("offline policy", ["shell", "cmd", "connectivity", "airplane-mode", "enable"]);
  const airplaneMode = await adb("offline policy verification", [
    "shell",
    "settings",
    "get",
    "global",
    "airplane_mode_on",
  ]);
  if (airplaneMode.stdout.trim() !== "1") {
    throw new Error("Android smoke device did not enter airplane mode");
  }

  await adb("stale package removal", ["uninstall", APP_IDENTIFIER], { allowFailure: true });
  await adb("package installation", ["install", "--no-streaming", packagePath]);
  await observe();
  await observe();

  await adb("package uninstall", ["uninstall", APP_IDENTIFIER]);
  await adb("package reinstallation", ["install", "--no-streaming", packagePath]);
  await observe();
  await adb("final package stop", ["shell", "am", "force-stop", APP_IDENTIFIER]);
}

async function observeIos({
  stage,
  device,
  verifyInstalled,
  observationMs,
  commandRunner,
  delayRunner,
  processAlive,
}) {
  await verifyInstalled();
  const launched = await runCommand(commandRunner, stage, "xcrun", [
    "simctl",
    "launch",
    device,
    APP_IDENTIFIER,
  ]);
  const pid = parseIosPid(launched.stdout);
  await delayRunner(observationMs);
  if (!processAlive(pid)) {
    throw new Error("iOS package exited during observation");
  }
  await verifyInstalled();
  return pid;
}

async function smokeIos({
  packagePath,
  expected,
  device,
  observationMs,
  commandRunner,
  delayRunner,
  processAlive,
}) {
  if (process.platform !== "darwin" && commandRunner === defaultCommandRunner) {
    throw new Error("iOS package smoke requires the macOS CI host");
  }
  const udid = exactIosDevice(device);
  const simctl = (stage, args, options) =>
    runCommand(commandRunner, stage, "xcrun", ["simctl", ...args], options);
  const verifyInstalled = async () => {
    const result = await simctl("app container", ["get_app_container", udid, APP_IDENTIFIER, "app"]);
    const installed = result.stdout.trim();
    try {
      if (
        !path.isAbsolute(installed) ||
        !installed.endsWith(".app") ||
        /[\r\n]/u.test(installed) ||
        (await realpath(installed)) === packagePath ||
        (await measureInstallation("ios", installed)) !== expected
      ) {
        throw new Error();
      }
    } catch {
      // simctl paths can include simulator identifiers.
      throw new Error("installed iOS app could not be matched to the build reference");
    }
  };
  const observe = async (stage) => {
    const pid = await observeIos({
      stage, device: udid, verifyInstalled, observationMs, commandRunner, delayRunner, processAlive,
    });
    await simctl("package stop", ["terminate", udid, APP_IDENTIFIER]);
    await delayRunner(250);
    if (processAlive(pid)) {
      throw new Error("iOS package did not terminate after observation");
    }
  };

  await simctl("simulator readiness", ["bootstatus", udid, "-b"]);
  await simctl("stale package removal", ["uninstall", udid, APP_IDENTIFIER], {
    allowFailure: true,
  });
  await simctl("package installation", ["install", udid, packagePath]);
  await observe("initial launch");
  await observe("restart");

  await simctl("package uninstall", ["uninstall", udid, APP_IDENTIFIER]);
  await simctl("package reinstallation", ["install", udid, packagePath]);
  await observe("launch after reinstall");
}

export async function runMobilePackageSmoke({
  platform,
  packagePath,
  device,
  evidencePath,
  observationMs = DEFAULT_OBSERVATION_MS,
  commandRunner = defaultCommandRunner,
  delayRunner = delay,
  processAlive = (pid) => {
    try {
      process.kill(pid, 0);
      return true;
    } catch {
      return false;
    }
  },
}) {
  if (platform !== "android" && platform !== "ios") {
    throw new Error("mobile smoke platform is unsupported");
  }
  validateObservationTime(observationMs);
  const canonicalPackage = await validatePackage(platform, packagePath);
  const canonicalEvidencePath = path.resolve(evidencePath);
  const expected = await measureInstallation(platform, canonicalPackage);

  if (platform === "android") {
    await smokeAndroid({
      expected,
      packagePath: canonicalPackage,
      device,
      observationMs,
      commandRunner,
      delayRunner,
    });
  } else {
    await smokeIos({
      expected,
      packagePath: canonicalPackage,
      device,
      observationMs,
      commandRunner,
      delayRunner,
      processAlive,
    });
  }

  const evidence = {
    schema_version: 2,
    platform,
    measured_scope: platform === "ios" ? "simulator_app_bundle" : "emulator_apk",
    installed_sha256: expected,
    local_execution: "unqualified",
    peer_attestation: "unreviewed",
    package: path.basename(canonicalPackage),
    application_identifier: APP_IDENTIFIER,
    observation_ms: observationMs,
    installed_launch: true,
    restart_launch: true,
    uninstall_reinstall_launch: true,
    native_startup_fail_closed: true,
    offline_bundle_launch: true,
  };
  await mkdir(path.dirname(canonicalEvidencePath), { recursive: true });
  await writeFile(canonicalEvidencePath, `${JSON.stringify(evidence, null, 2)}\n`, {
    encoding: "utf8",
    mode: 0o600,
  });
  return evidence;
}

function isMainModule() {
  return process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href;
}

if (isMainModule()) {
  runMobilePackageSmoke(parseArguments(process.argv.slice(2))).catch((error) => {
    const message = error instanceof Error ? error.message : "mobile package smoke failed";
    process.stderr.write(`${message}\n`);
    process.exitCode = 1;
  });
}
