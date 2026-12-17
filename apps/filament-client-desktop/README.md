# Filament Packaged Clients

This directory packages the locally built SolidJS client with the shared
Tauri 2 host. The native process owns the security boundary. The webview has
no filesystem, shell, updater, opener, clipboard, or general network plugin.

## Current increment

- Tauri `2.11.5` and Tauri CLI `2.11.4` are pinned in lockfiles.
- The `main` webview can invoke only the seven commands in
  `security-policy.json`; generated application ACL permissions enforce the
  same list.
- Native IPC request bodies are capped at 16 KiB before command dispatch.
- Runtime navigation permits only Tauri's exact local-bundle origins. The
  HTTPS development origin is compiled in only for development builds.
- All five packaged targets are required. The [Phase 6B assessment](../../docs/adr/0003-e2ee-roots-of-trust.md#platform-feasibility)
  requires package CI and user testing on every target. Peer attestation
  remains a separate assessment. Protected guilds stay disabled.
- CI builds the exact Ubuntu 24.04 x86-64, macOS 15 Apple-silicon and Intel,
  Windows x86-64, Android API 36 arm64, and iOS 17 Apple-silicon simulator
  paths declared in `platform-support.json`.
- A cross-platform artifact gate rejects missing or duplicate formats,
  symlinks, secret-like/source-map assets, oversized bundles, remote HTML
  scripts, missing macOS notices, and emits deterministic SHA-256 evidence.
- Desktop CI installs the Debian and MSI packages, mounts the macOS disk image,
  and launches those paths plus the AppImage with dead proxy endpoints. A
  bounded process-tree probe rejects early exit, output floods, or any network
  socket before emitting redacted launch evidence.
- The [6C probes](../../plans/PLAN_E2EE_HOSTILE_SERVER.md#6c--verify-executable-code-and-device-state)
  compare installed bytes with a separate build reference before and after
  each observed launch. Manifest and launch evidence schema 2 keep local
  execution `unqualified` and peer attestation `unreviewed`. No smoke
  result authorizes access to keys. Desktop jobs also run the shared Rust
  host tests for credential handling, rollback and rotation recovery.
  Those tests use isolated test stores and mock network responses.
- The runtime stores one versioned, bounded access/refresh session record in
  the platform credential service under fixed native identifiers. Logout
  deletes that record idempotently; malformed stored records fail closed and
  token buffers are zeroized on drop. The packaged webview keeps its active
  session in memory only and deletes any legacy `sessionStorage` credential
  record at startup; browser builds retain their existing tab-scoped session
  behavior.
- Before any mobile session or database-key entry is opened, the shared host
  explicitly installs the reviewed native credential backend: local Protected
  Data/Keychain storage on iOS and SharedPreferences encrypted by an
  Android-Keystore key on Android. The compatibility `keyring` wrapper does not
  select a mobile store by itself. Missing platform context or store
  initialization aborts native startup; no file or plaintext fallback exists.
- CI installs the x86-64 Android simulator build on the pinned API 36 runtime
  and the Apple-silicon iOS app on an available iOS simulator. Each installed
  app must launch, restart, survive uninstall/reinstall as a fresh package, and
  remain alive through a bounded observation with the native API compiled to a
  dead loopback HTTPS authority. Android additionally enables and verifies
  airplane mode. Evidence contains no simulator ID, process output, credential
  identifier, or filesystem path. This exercises mobile native-host and
  credential-backend initialization; it does not yet claim authenticated
  credential persistence or logout semantics.
- A rotated session preserves an initialized SQLCipher/MLS runtime only after
  the replacement access token resolves to the exact same authenticated user.
  Cross-user or temporarily unverifiable replacements adopt the new credential
  pair but clear the in-memory E2EE state; rejected identity responses leave
  the prior credential and state untouched. Every accepted replacement
  interrupts the old gateway listener so it reconnects with the new bearer.
- The locally bundled SolidJS client calls only the audited native command
  manifest through the exact, zero-transitive-dependency Tauri JavaScript API
  package.
  Login and refresh must establish native custody before the UI adopts a
  session; logout clears native custody even when remote teardown is
  unavailable. Native responses are decoded with exact fields and bounds.
- The native host discovers the authenticated user through the compile-time
  `FILAMENT_NATIVE_API_ORIGIN` HTTPS authority (default
  `https://api.filament.local`). Redirects are disabled, bearer headers are
  sensitive/redacted, requests and ordinary responses are capped at 256 KiB,
  and strict server DTO validation fails closed. Mailbox responses have a
  separate 2 MiB encoded-body cap around the protocol's 256 KiB aggregate
  opaque-blob limit.
- A server account with an empty certified-device directory can enroll its
  first device. The host creates the device ID itself, atomically persists the
  root identity, complete MLS provider, and retryable KeyPackage upload outbox
  in SQLCipher, publishes the certificate, and clears the outbox only after a
  confirmed idempotent upload. An account that already has devices remains
  pairing-gated; the runtime never creates a replacement root.
- The native host pins the exact certified MLS identity in the platform
  credential before publishing a first device. It checks that pin, the
  account, root history and current directory before mailbox work,
  replenishment and new rotations. An empty directory cannot reset an
  established binding. Version 3 keeps the existing 16-account and 2 KiB
  limits. It preserves version 2 rotation floors and treats version 1
  bindings as established. Older clients reject the upgraded record.
- A rotation pins the replacement before submission. While the outcome is
  uncertain, normal work stops and only the matching candidate can retry.
  SQLCipher consumes the retry record and commits the new identity in one
  transaction. After a crash between that commit and platform confirmation,
  startup checks the exact committed replacement before resuming. A queued
  KeyPackage must match the live credential and have an unused private
  bundle in its OpenMLS provider.
- Encrypted-store readiness and public encryption settings are now backed by
  the authenticated native device. The destructive root-identity command now
  verifies the bounded public continuity chain, persists a replacement root,
  signer/provider checkpoint, and KeyPackage outbox before submission, and
  reconciles an exact idempotent retry after a lost response or restart.
  Successful rotation resets MLS groups for authenticated external-commit
  recovery and never exposes replacement secrets to the webview. The bundled
  settings panel now initializes this backend, renders only its redacted
  fingerprint/device snapshot, and enforces the exact destructive
  confirmation before invoking rotation.
- On initialization and authenticated settings refresh, the host drains a
  bounded rotating set of locally authenticated DM/group-DM proposal, commit,
  message, and attachment mailboxes. It submits any prior durable
  acknowledgment before another read, commits MLS state/history/outboxes
  atomically in SQLCipher, and clears an outbox only after an idempotent server
  response. Rejected MLS data stops that group without exposing plaintext or
  adding IPC.
- After native initialization, a native WSS listener authenticates with a
  sensitive bearer header against the compile-time server authority.
  User-bound `ready` is required before strict `mls_message`, `mls_commit`,
  `mls_welcome`, `mls_proposal`, `device_list_update`, or `keypackage_low`
  events can enqueue native work. Group mailbox drains, owner-directory
  revalidation, and per-device KeyPackage replenishments share one 128-item
  queue; event fields remain untrusted routing hints. The transport rejects
  binary and oversized frames, missing or repeated readiness, cross-user
  directory hints, idle connections, and distinct wake overflow.
- Owner-directory wakes immediately re-fetch and verify the active device
  certificate against the locally pinned root. Authenticated removal,
  replacement, or account mismatch clears the in-memory MLS capability and
  interrupts the gateway without deleting encrypted local state. Temporary
  network failure retains the active state, a zero-device update remains a
  valid final-device revocation signal, and the periodic pass repeats the
  verification when an event was missed.
- A low-pool wake can replenish only the exact active certified device and
  generates at most ten ordinary single-use KeyPackages. The complete
  OpenMLS provider checkpoint and exact upload outbox commit atomically in
  SQLCipher before network submission. Response loss retries identical public
  packages after restart; no replacement fallback package is inferred from
  the untrusted event.
- A native-only 15-second scheduler remains as offline/missed-event
  reconciliation. It skips contended passes and exponentially backs failed
  passes off to five minutes. Gateway reconnects begin after one second and
  cap at 30 seconds; token expiry, session replacement, and logout interrupt
  the old connection. No listener input can select an identity, destination,
  path, or key.
- The existing `read_encryption_settings` command returns a bounded,
  identity-redacted list of MLS policy reconciliations computed from
  authenticated SQLCipher state. The bundled settings panel surfaces pending
  and overdue removal deadlines and states clearly that encrypted sends remain
  blocked. No new command is added, and target user/device or proposal details
  never cross IPC.
- Native attachment preparation now encrypts and chunks one exact-bucket
  upload per group into SQLCipher before submission. Response loss retries the
  identical opaque bytes. After upload acceptance, the host authenticates the
  private descriptor inside a retry-safe MLS attachment event and removes the
  upload record only after exact local authenticated history proves message
  acceptance.
- Conversation provisioning, encrypted conversation send/presentation UI,
  encrypted attachment composition/presentation UI, pairing UI, packaged
  end-to-end smoke coverage and authenticated mobile custody lifecycle
  testing remain open.
- The PostgreSQL-backed server integration suite now exercises a real
  loopback gateway with bearer-header authentication, an immediate
  established-DM wake and OpenMLS mailbox decryption, then disconnect/offline
  durable-mailbox recovery. It also proves no matching plaintext-table write
  and no fanout to a certified device outside the MLS leaf map. This does not
  yet launch or certify an installed desktop package.
- Calls and automatic updates remain disabled.

## Developer commands

Install both locked JavaScript dependency sets:

```bash
npm --prefix ../filament-client-web ci
npm ci
```

Build a local desktop package from this directory:

```bash
npm run build -- --debug --bundles app  # macOS app
mkdir -p ../../target/debug/bundle/dmg
hdiutil create -volname Filament \
  -srcfolder ../../target/debug/bundle/macos/Filament.app \
  -format UDZO ../../target/debug/bundle/dmg/Filament_local.dmg
npm run build -- --debug --bundles deb,appimage  # Linux
npm run build -- --debug --bundles msi  # Windows
```

Self-hosted builds may pin a different native API authority at compile time,
for example `FILAMENT_NATIVE_API_ORIGIN=https://chat.example npm run build`.
Only one HTTPS authority with no path, credentials, query, or fragment is
accepted. The server origin is never selectable through IPC.

Release bundles omit `--debug` and require the platform signing gates. No
signing credentials belong in the repository.

Run the bounded offline launch probe on a separate copy of a desktop build.
For the mounted macOS disk image, use the original app as the reference.

```bash
mount="$(mktemp -d)"
hdiutil attach -nobrowse -readonly -mountpoint "$mount" ../../target/debug/bundle/dmg/Filament_local.dmg
trap 'hdiutil detach "$mount"' EXIT
npm run smoke:desktop -- \
  --platform macos \
  --executable "$mount/Filament.app/Contents/MacOS/filament" \
  --reference ../../target/debug/bundle/macos/Filament.app \
  --evidence ../../target/package-evidence/local-macos-launch.json
```

For Debian and MSI, pass the uninstalled build executable as `--reference`
with `--installer deb` or `--installer msi`. The verifier accounts for Tauri’s
package-type marker in the reference digest and compares every installed byte.
For AppImage, launch a separate copy and pass the original AppImage.
Use `linux` or `windows` only on the matching host. The probe accepts only a
regular executable, passes a minimal environment with dead proxy endpoints,
samples the complete process group for network sockets, caps captured output,
and terminates the process after an eight-second observation.

Mobile project generation uses the same Rust entry point:

```bash
npm run android:init -- --ci
npm run ios:init -- --ci
```

Android CI pins API 36, build-tools 36.0.0, NDK 27.2.12479018, Java 21, and
the `aarch64-linux-android` Rust target. It regenerates the Tauri Android
project from the locked CLI. Use the npm scripts for initialization, development
and builds. Their hooks install the [credential bridge](src-tauri/android/Keyring.kt)
and pass the application context to the linked keyring store before Tauri
starts. Unexpected activity templates fail the build. CI verifies the API 33
minimum/API 36 target and
cleartext-traffic denial, then builds and checksums `.apk` and `.aab` paths.
Release signing credentials remain external to the repository.

The iOS CI gate uses full Xcode on macOS 15, pins the
`aarch64-apple-ios-sim` Rust target, regenerates the Xcode project from the
locked CLI, verifies the iOS 17 deployment floor and exact application
identifier, and builds an unsigned Apple-silicon simulator `.app`. The shared
artifact verifier requires both `.app` and `.ipa` for `aarch64` device-release
evidence, so simulator success cannot be mistaken for a signed device package.
The built simulator app is installed, launched twice, uninstalled, reinstalled,
and launched again through `simctl` before redacted evidence is retained.

Device and App Store builds require an Apple Developer team and credentials
outside the repository. Supply `APPLE_DEVELOPMENT_TEAM` plus either the App
Store Connect API variables (`APPLE_API_ISSUER`, `APPLE_API_KEY`,
`APPLE_API_KEY_PATH`) or the manual-signing variables (`IOS_CERTIFICATE`,
`IOS_CERTIFICATE_PASSWORD`, `IOS_MOBILE_PROVISION`) from a protected release
environment, then run:

```bash
npm run ios:build -- --target aarch64 --ci --export-method app-store-connect
```

The resulting signed `.app` and `.ipa` must pass `verify:package` with
`--platform ios --architecture aarch64` before distribution. Signing
credentials and provisioning profiles must never be copied into the source
tree or local web bundle.

Android and iOS distribution requires signed arm64 packages. Keep signing
credentials in the protected release environment. Mobile CI compares the
installed iOS app tree or Android base APK at launch, restart and reinstall.
Split APKs are outside the direct-install probe.

## User testing

For each release candidate, pair the **All five packaged clients** CI result
with a user test record for macOS, Windows, Linux, iOS and Android. Use the
same source revision. The Windows CI job uses Windows Server, so exercise
Windows 11 during user testing. The iOS simulator and Android emulator are
accepted for user testing. No separate hardware evidence is required.

1. Install the candidate and launch offline. Check that the bundled UI opens
   and no remote application content is required.
2. With a test account and an isolated server, sign in and check encryption
   settings. Restart and confirm device continuity. Sign out and restart to
   check that the session stays closed.
3. Exercise the features being released. Record any crash, unexpected reset,
   security warning or unsupported feature. Mark blocked tests as pending and
   repeat affected checks after fixes.

Record the commit, CI link, OS and architecture, package or simulator,
date, result per step and issue references in the release notes. Omit
secrets, account data, device identifiers and raw logs. Offline-only CI
artifacts deliberately cannot reach the test server. Use a build of the
same revision configured for the isolated server for authenticated tests.

## Offline release and continuity checks

Run `cargo test --locked -p filament-client-desktop-security --lib release::`
from the workspace root. On Apple silicon set `FILAMENT_TEST_MACOS_MANIFEST`
to the absolute path of the freshly measured macOS manifest to exercise
the package from this build. Tests generate disposable signing keys in memory.
Run `cargo test --locked -p filament-client-desktop-security --lib os_credential_ -- --ignored`
with an unlocked OS credential store for the isolated session, database and
release restart tests. Each test uses unique accounts and removes its records.
These checks provide no production authority. See the [native trust boundaries](../../docs/SECURITY.md#gated-native-verification).

## Verified evidence

On 2026-07-22, an unsigned local macOS `Filament.app` built successfully,
launched with dead HTTP/HTTPS proxy endpoints, stayed alive, opened no network
socket during the launch probe, and emitted no runtime error. The artifact
contained the executable, application metadata, icon, embedded local assets,
and `THIRD_PARTY_NOTICES.txt`.

This is host/session/bootstrap-scaffold evidence, not the Phase 5.5 messaging
exit suite.
The same probe is now required for Debian, AppImage, macOS disk-image, and MSI
CI artifacts. The real-server/native-core messaging regression is not
packaged-artifact evidence until the installed application drives that same
flow through its production host boundary. Production E2EE messaging, upgrade
semantics and authenticated mobile credential persistence/logout remain
open. Android and iOS
simulator install/restart/reinstall launch paths are now CI gates, but they are
not the packaged E2EE messaging exit suite.
