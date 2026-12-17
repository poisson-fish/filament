import assert from "node:assert/strict";
import { chmod, copyFile, cp, mkdir, mkdtemp, readFile, realpath, rm, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";

import { parseWindowsSocketCount, runDesktopPackageSmoke } from "../tools/smoke-desktop-package.mjs";

const temporaryRoots = [];
const platform =
  process.platform === "darwin"
    ? "macos"
    : process.platform === "win32"
      ? "windows"
      : "linux";

test.afterEach(async () => {
  // Windows can briefly retain the image lock after taskkill returns.
  // Retry only fixture removal. Persistent cleanup errors still fail the test.
  await Promise.all(temporaryRoots.splice(0).map((root) =>
    rm(root, { recursive: true, maxRetries: platform === "windows" ? 5 : 0, retryDelay: 100 }),
  ));
});

async function fixture(script) {
  const root = await mkdtemp(path.join(os.tmpdir(), "filament-desktop-smoke-"));
  temporaryRoots.push(root);
  const scriptPath = path.join(root, "fixture.mjs");
  const evidencePath = path.join(root, "evidence", "launch.json");
  await writeFile(scriptPath, script);
  const node = await realpath(process.execPath);
  const installed = path.join(root, "Installed.app");
  let reference = node;
  let executable = path.join(root, path.basename(node));
  if (platform === "macos") {
    reference = path.join(root, "Build.app");
    executable = path.join(installed, "Contents", "MacOS", "filament");
    await mkdir(path.dirname(executable), { recursive: true });
    const resources = path.join(installed, "Contents", "Resources");
    await mkdir(resources);
    await writeFile(path.join(resources, "THIRD_PARTY_NOTICES.txt"), "notices");
    // A relocated Node binary can lose its relative library paths on macOS.
    await writeFile(executable, '#!/bin/sh\nexec "$@"\n', { mode: 0o700 });
    await cp(installed, reference, { recursive: true });
  } else {
    await copyFile(node, executable);
    await chmod(executable, 0o700);
  }
  return {
    reference,
    executable,
    executableArgs: platform === "macos" ? [node, scriptPath, executable] : [scriptPath],
    evidencePath,
  };
}

test("Windows inspection accepts only a complete bounded socket count", () => {
  assert.equal(parseWindowsSocketCount("0\r\n"), 0);
  assert.equal(parseWindowsSocketCount("12\r\n"), 12);
  for (const result of ["", "0 trailing", "0\r\n1", "00", "-1", "1.5", "1".repeat(11)]) {
    assert.throws(() => parseWindowsSocketCount(result), /invalid socket count/u);
  }
});

test("records bounded evidence for a living offline process", async () => {
  const options = await fixture("setInterval(() => {}, 10_000);\n");
  const evidence = await runDesktopPackageSmoke({
    platform,
    ...options,
    observationMs: 750,
  });

  assert.match(evidence.installed_sha256, /^[0-9a-f]{64}$/u);
  assert.deepEqual(evidence, {
    schema_version: 2,
    measured_scope: platform === "macos" ? "app_bundle" : "launch_file",
    installed_sha256: evidence.installed_sha256,
    local_execution: "unqualified",
    peer_attestation: "unreviewed",
    platform,
    executable: path.basename(options.executable),
    observation_ms: 750,
    process_alive: true,
    network_socket_count: 0,
    stdout_bytes: 0,
    stderr_bytes: 0,
    offline_bundle_launch: true,
  });
  assert.deepEqual(JSON.parse(await readFile(options.evidencePath, "utf8")), evidence);
});

test("rejects a package process that exits during startup", async () => {
  const options = await fixture("process.exit(0);\n");
  // Exercise the early-exit path without relying on Node cold-start time
  // on a busy Mac. The measured executable is the same shell fixture.
  if (platform === "macos") options.executableArgs = ["/usr/bin/true"];
  await assert.rejects(
    runDesktopPackageSmoke({
      platform,
      ...options,
      observationMs: 750,
    }),
    /exited before the offline launch observation completed/u,
  );
});

test("rejects a package process that opens a network socket", async () => {
  const options = await fixture(`
    import net from "node:net";
    const server = net.createServer();
    server.listen(0, "127.0.0.1", () => {
      net.connect(server.address().port, "127.0.0.1");
    });
    setInterval(() => {}, 10_000);
  `);
  await assert.rejects(
    runDesktopPackageSmoke({
      platform,
      ...options,
      observationMs: 1_500,
    }),
    /opened a network socket during offline launch/u,
  );
});

test("rejects output floods without including process output in the error", async () => {
  const options = await fixture(
    'process.stdout.write("sensitive-value".repeat(8_192)); setInterval(() => {}, 10_000);\n',
  );
  await assert.rejects(
    runDesktopPackageSmoke({
      platform,
      ...options,
      observationMs: 750,
    }),
    (error) => {
      assert.match(error.message, /bounded capture limit/u);
      assert.doesNotMatch(error.message, /sensitive-value/u);
      return true;
    },
  );
});

test("rejects a different installed host and a self-comparison before launch", async () => {
  const options = await fixture("process.exit(0);");
  const installed = platform === "macos"
    ? path.resolve(options.executable, "../../..")
    : options.executable;
  await assert.rejects(
    runDesktopPackageSmoke({ platform, ...options, reference: installed }),
    /separate build reference/u,
  );
  await writeFile(options.executable, "altered executable".repeat(2), { flag: "a" });
  await assert.rejects(
    runDesktopPackageSmoke({ platform, ...options }),
    /differs from the build reference/u,
  );
  await assert.rejects(readFile(options.evidencePath), { code: "ENOENT" });
});

test("rejects bundle resource changes during macOS observation", { skip: platform !== "macos" }, async () => {
  const options = await fixture(`
    import { writeFileSync } from "node:fs";
    import path from "node:path";
    writeFileSync(path.resolve(process.argv[2], "../../Resources/THIRD_PARTY_NOTICES.txt"), "changed");
    setInterval(() => {}, 10_000);
  `);
  await assert.rejects(
    runDesktopPackageSmoke({ platform, ...options, observationMs: 750 }),
    /differs from the build reference/u,
  );
  await assert.rejects(readFile(options.evidencePath), { code: "ENOENT" });
});
