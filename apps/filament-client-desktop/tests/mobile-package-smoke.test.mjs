import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { chmod, cp, mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";

import { prepareAndroid } from "../tools/prepare-android.mjs";
import { runMobilePackageSmoke } from "../tools/smoke-mobile-package.mjs";

// iOS bundles require POSIX executable bits. Windows cannot create those fixtures.
const iosFixture = { skip: process.platform === "win32" && "requires POSIX file modes" };
const temporaryRoots = [];
const APK_PATH = "/data/app/~~abc==/com.filament.desktop-def==/base.apk";
const APK_DIGEST = createHash("sha256").update("bounded APK fixture").digest("hex");
const IOS_DEVICE = "11111111-2222-3333-4444-555555555555";

test.afterEach(async () => {
  await Promise.all(temporaryRoots.splice(0).map((root) => rm(root, { recursive: true })));
});

async function fixture(platform) {
  const root = await mkdtemp(path.join(os.tmpdir(), "filament-mobile-smoke-"));
  temporaryRoots.push(root);
  const packagePath =
    platform === "android"
      ? path.join(root, "filament.apk")
      : path.join(root, "Filament.app");
  if (platform === "android") {
    await writeFile(packagePath, "bounded APK fixture");
  } else {
    await mkdir(packagePath);
    await writeFile(path.join(packagePath, "Filament"), "simulator");
    await chmod(path.join(packagePath, "Filament"), 0o700);
    await writeFile(path.join(packagePath, "THIRD_PARTY_NOTICES.txt"), "notices");
    await cp(packagePath, path.join(root, "Installed.app"), { recursive: true });
  }
  return {
    packagePath,
    evidencePath: path.join(root, "evidence", `${platform}-launch.json`),
  };
}

test("Android prepares the host credential context exactly once before Tauri", async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), "filament-android-"));
  temporaryRoots.push(root);
  const file = path.join(root, "com/filament/desktop/MainActivity.kt");
  await mkdir(path.dirname(file), { recursive: true });
  const template = [
    "package com.filament.desktop",
    "class MainActivity : TauriActivity() {",
    "  override fun onCreate(savedInstanceState: Bundle?) {",
    "    enableEdgeToEdge()",
    "    super.onCreate(savedInstanceState)",
    "  }",
    "}",
  ].join("\r\n");
  await writeFile(file, template);
  await prepareAndroid(root);
  await prepareAndroid(root);
  const result = await readFile(file, "utf8");
  assert.equal(result.split("initializeNdkContext").length, 2);
  assert.ok(result.includes("Keyring.initializeNdkContext(applicationContext)\n    super.onCreate"));
  const bridge = path.join(root, "io/crates/keyring/Keyring.kt");
  const kotlin = await readFile(bridge, "utf8");
  assert.ok(kotlin.includes('System.loadLibrary("filament_client_desktop_security")'));
  assert.ok(kotlin.includes("external fun initializeNdkContext(context: Context)"));
  await writeFile(bridge, "unexpected");
  await assert.rejects(prepareAndroid(root), /unexpected Android credential bridge/u);
  await writeFile(file, template.replace("super.onCreate", "start"));
  await assert.rejects(prepareAndroid(root), /unexpected Tauri Android activity/u);
});

function androidRunner({ crash = false, processChanges = false } = {}) {
  let pidReads = 0;
  return async (file, args) => {
    assert.equal(file, "adb");
    const command = args.slice(2);
    if (command[0] === "get-state") {
      return { stdout: "device\n", stderr: "" };
    }
    if (command.join(" ") === "shell settings get global airplane_mode_on") {
      return { stdout: "1\n", stderr: "" };
    }
    if (command.includes("pm")) {
      return { stdout: `package:${APK_PATH}\n` };
    }
    if (command.includes("sha256sum")) {
      assert.equal(command[2], APK_PATH);
      return { stdout: `${APK_DIGEST}  ${APK_PATH}\n` };
    }
    if (command.includes("resolve-activity")) {
      assert.deepEqual(command, [
        "shell", "cmd", "package", "resolve-activity", "--components", "com.filament.desktop",
      ]);
      return { stdout: "com.filament.desktop/.MainActivity\n", stderr: "" };
    }
    if (command.includes("pidof")) {
      pidReads += 1;
      const pid = processChanges && pidReads === 2 ? "42" : "41";
      return { stdout: `${pid}\n`, stderr: "" };
    }
    if (command[0] === "logcat" && command[1] === "-d") {
      return {
        stdout: crash ? "FATAL EXCEPTION: main\nsecret server response" : "",
        stderr: "",
      };
    }
    return { stdout: "Success\n", stderr: "" };
  };
}

function iosRunner(packagePath) {
  let nextPid = 100;
  return async (file, args) => {
    assert.equal(file, "xcrun");
    if (args[1] === "get_app_container") {
      return { stdout: path.join(path.dirname(packagePath), "Installed.app") };
    }
    if (args[1] === "launch") {
      nextPid += 1;
      return {
        stdout: `com.filament.desktop: ${nextPid}\n`,
        stderr: "",
      };
    }
    return { stdout: "", stderr: "" };
  };
}

test("records redacted Android install restart and reinstall evidence", async () => {
  const options = await fixture("android");
  const evidence = await runMobilePackageSmoke({
    platform: "android",
    ...options,
    device: "emulator-5554",
    observationMs: 250,
    commandRunner: androidRunner(),
    delayRunner: async () => {},
  });

  assert.deepEqual(evidence, {
    schema_version: 2,
    measured_scope: "emulator_apk",
    installed_sha256: APK_DIGEST,
    local_execution: "unqualified",
    peer_attestation: "unreviewed",
    platform: "android",
    package: "filament.apk",
    application_identifier: "com.filament.desktop",
    observation_ms: 250,
    installed_launch: true,
    restart_launch: true,
    uninstall_reinstall_launch: true,
    native_startup_fail_closed: true,
    offline_bundle_launch: true,
  });
  assert.deepEqual(JSON.parse(await readFile(options.evidencePath, "utf8")), evidence);
  assert.doesNotMatch(JSON.stringify(evidence), /emulator-5554/u);
});

test("rejects Android process replacement and crash output without echoing logs", async () => {
  const changed = await fixture("android");
  await assert.rejects(
    runMobilePackageSmoke({
      platform: "android",
      ...changed,
      device: "emulator-5554",
      observationMs: 250,
      commandRunner: androidRunner({ processChanges: true }),
      delayRunner: async () => {},
    }),
    /restarted during observation/u,
  );

  const crashed = await fixture("android");
  await assert.rejects(
    runMobilePackageSmoke({
      platform: "android",
      ...crashed,
      device: "emulator-5554",
      observationMs: 250,
      commandRunner: androidRunner({ crash: true }),
      delayRunner: async () => {},
    }),
    (error) => {
      assert.match(error.message, /native startup failure/u);
      assert.doesNotMatch(error.message, /secret server response/u);
      return true;
    },
  );
});

test("a missing Android process reports only a redacted crash category", async () => {
  const options = await fixture("android");
  const runner = androidRunner();
  await assert.rejects(runMobilePackageSmoke({
    ...options,
    platform: "android",
    device: "emulator-5554",
    observationMs: 250,
    delayRunner: async () => {},
    commandRunner: async (file, args) => {
      if (args.includes("pidof")) throw new Error("private device data");
      if (args.includes("crash")) {
        return { stdout: "UnsatisfiedLinkError: private path" };
      }
      return runner(file, args);
    },
  }), { message: "Android native library or JNI method unavailable" });
  await assert.rejects(readFile(options.evidencePath), { code: "ENOENT" });
});

test("records redacted iOS install restart and reinstall evidence", iosFixture, async () => {
  const options = await fixture("ios");
  const runner = iosRunner(options.packagePath);
  const alive = new Set();
  const events = [];
  const evidence = await runMobilePackageSmoke({
    platform: "ios",
    ...options,
    device: IOS_DEVICE,
    observationMs: 250,
    commandRunner: async (file, args) => {
      const result = await runner(file, args);
      if (args[1] === "launch") {
        assert.equal(alive.size, 0);
        alive.add(Number(result.stdout.split(": ")[1]));
        events.push("launch");
      } else if (args[1] === "terminate") {
        assert.equal(alive.size, 1);
        alive.clear();
        events.push("terminate");
      }
      return result;
    },
    delayRunner: async () => {},
    processAlive: (pid) => alive.has(pid),
  });

  assert.deepEqual(events, ["launch", "terminate", "launch", "terminate", "launch", "terminate"]);
  assert.equal(evidence.platform, "ios");
  assert.equal(evidence.package, "Filament.app");
  assert.equal(evidence.uninstall_reinstall_launch, true);
  assert.doesNotMatch(JSON.stringify(evidence), /11111111/u);
});

test("rejects a stuck iOS process and redacts a launch timeout", iosFixture, async () => {
  for (const timeout of [false, true]) {
    const options = await fixture("ios");
    const runner = iosRunner(options.packagePath);
    let launches = 0;
    await assert.rejects(
      runMobilePackageSmoke({
        ...options,
        platform: "ios",
        device: IOS_DEVICE,
        observationMs: 250,
        commandRunner: async (file, args) => {
          if (args[1] === "launch") {
            launches += 1;
            if (timeout) throw Object.assign(new Error(IOS_DEVICE), { killed: true });
          }
          return runner(file, args);
        },
        delayRunner: async () => {},
        processAlive: () => true,
      }),
      { message: timeout
        ? "mobile smoke command failed during initial launch (timeout)"
        : "iOS package did not terminate after observation" },
    );
    assert.equal(launches, 1);
    await assert.rejects(readFile(options.evidencePath), { code: "ENOENT" });
  }
});

test("rejects an iOS package that exits during observation", iosFixture, async () => {
  const options = await fixture("ios");
  await assert.rejects(
    runMobilePackageSmoke({
      platform: "ios",
      ...options,
      device: IOS_DEVICE,
      observationMs: 250,
      commandRunner: iosRunner(options.packagePath),
      delayRunner: async () => {},
      processAlive: () => false,
    }),
    /exited during observation/u,
  );
});

test("rejects APK replacement at reinstall and hostile device paths without reflecting them", async () => {
  for (const invalidPath of [false, true]) {
    const options = await fixture("android");
    let measurements = 0;
    const runner = androidRunner();
    await assert.rejects(
      runMobilePackageSmoke({
        ...options,
        platform: "android",
        device: "emulator-5554",
        observationMs: 250,
        delayRunner: async () => {},
        commandRunner: async (file, args) => {
          if (invalidPath && args.includes("pm")) return { stdout: `package:${APK_PATH};id` };
          if (args.includes("sha256sum") && ++measurements === 5) {
            return { stdout: `${"0".repeat(64)}  ${APK_PATH}` };
          }
          return runner(file, args);
        },
      }),
      invalidPath ? /unexpected Android installation layout$/u : /differs from the build reference$/u,
    );
    assert.equal(measurements, invalidPath ? 0 : 5);
    await assert.rejects(readFile(options.evidencePath), { code: "ENOENT" });
  }
});

test("rejects a modified installed iOS app without leaking the container path", iosFixture, async () => {
  const options = await fixture("ios");
  await writeFile(path.join(path.dirname(options.packagePath), "Installed.app", "Filament"), "modified");
  await assert.rejects(
    runMobilePackageSmoke({
      ...options,
      platform: "ios",
      device: IOS_DEVICE,
      observationMs: 250,
      commandRunner: iosRunner(options.packagePath),
      delayRunner: async () => {},
    }),
    { message: "installed iOS app could not be matched to the build reference" },
  );
  await assert.rejects(readFile(options.evidencePath), { code: "ENOENT" });
});

test("Android smoke refuses physical and network devices before any adb command", async () => {
  const inputs = await fixture("android");
  for (const device of ["physical-phone", "127.0.0.1:5555"]) {
    await assert.rejects(runMobilePackageSmoke({
      ...inputs,
      platform: "android",
      device,
      commandRunner: () => assert.fail("must not touch a physical device"),
    }), /disposable emulator/u);
  }
});
