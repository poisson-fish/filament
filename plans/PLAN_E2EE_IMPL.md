# PLAN_E2EE_IMPL.md — Subagent-Based Implementation Plan

**Design source:** [`PLAN_E2EE.md`](PLAN_E2EE.md) (v2.2 — MLS baseline)
**Security contracts:** [`docs/SECURITY.md`](../docs/SECURITY.md) §"End-to-End Encryption (MLS) Baseline", [`docs/THREAT_MODEL.md`](../docs/THREAT_MODEL.md) §"E2EE Threats"
**Project guidelines:** [`AGENTS.md`](../AGENTS.md)
**Baseline:** `PLAN.md` Phases 0–8 complete (auth, gateway, Postgres, Tantivy search, roles/permissions, LiveKit voice/video, desktop hardening, deploy/ops).

---

## Next work — 2026-12-17

Use the [hostile-server implementation plan](PLAN_E2EE_HOSTILE_SERVER.md)
for the remaining Phase 6 work. [ADR 0003](../docs/adr/0003-e2ee-roots-of-trust.md#client-qualification)
requires CI and [user testing](../apps/filament-client-desktop/README.md#user-testing)
for all five targets. Mobile simulator and emulator runs count. This decision
supersedes earlier hardware and execution requirements in the dated notes.
Keep signed distribution, peer policy review, device authorization and
freshness separate from client testing.

**Phase 6C remains open.** The [earlier CI result](#five-platform-ci--2026-12-17)
applies to PR #4. The [dependency update](../docs/E2EE_SUPPLY_CHAIN.md)
cleared the 41 Rust and nine web vulnerability findings locally.
[Offline TUF and authenticated roster checks](../docs/SECURITY.md#gated-native-verification)
now have rollback and revocation tests. Keep protected guilds and updates
disabled pending [qualification and integration](PLAN_E2EE_HOSTILE_SERVER.md#remaining-implementation-and-qualification).
A CI launch or a disposable test key cannot supply the missing user tests
or production trust roots.

## Implementation Status — 2026-07-30

The repository is currently implementing **Phase 6 guild encrypted channels**.
Simulator/device-only Phase 5.5 evidence is deferred per maintainer direction.
E2EE messaging and media are not yet production client paths. Plaintext
conversations remain the only production message path.

Completed and committed:

- Phase 0 domain types, strict wire DTOs, planned gateway-event contracts,
  threat-model/ADR material, webview capability notes, and a compiling OpenMLS
  lifecycle spike (create, add, application message, update, remove, external
  commit, exporter).
- `filament-e2ee` with Ed25519 root identities, typed device certificates,
  client-side ghost-device rejection, persistent-in-lifetime OpenMLS provider
  state, real KeyPackage generation/Welcome consumption, root-secret keystore
  abstraction, zeroization boundaries, and unit tests.
- Postgres v12 public directory schema and authenticated REST handlers for
  device publication/listing and KeyPackage upload/atomic claim.
- Root-key pinning, server-side certificate verification, exact crypto-field
  and opaque-blob bounds, per-IP/user/device rate limits, pool caps,
  transactionally consistent public audit logging, and single-use claims.
- Irreversible device tombstoning with transactional unclaimed-KeyPackage
  deletion, resurrection rejection, active `device_list_update` and
  `keypackage_low` gateway events, and strict shared-client event decoding.
- Single-use QR device pairing with five-minute/size caps, strict wire parsing,
  existing-device Ed25519 authorization, QR-secret authentication, and
  X25519/ChaCha20-Poly1305 HPKE root-key transfer through the approved OpenMLS
  provider. The server integration test publishes a newly paired device and
  verifies that it shares the pinned root identity.
- Feature-gated production SQLCipher local storage with typed record/store
  identifiers, OS Keychain/Credential Manager/Secret Service key custody,
  symlink/hard-link/path rejection, private Unix permissions, strict
  record/entry/database caps, and native-only initialization/readiness IPC
  contracts. The key-isolation audit is recorded and covered by negative tests.
- Root-identity rotation protocol v1 with dual-signed continuity proofs,
  strictly monotonic replay protection, a bounded public proof chain, atomic
  device revocation and stale-KeyPackage destruction, and native-only pending
  replacement secrets. The packaged settings panel exposes only a fingerprint,
  public device metadata, backup status, and exact typed destructive action.
- Adversarial/integration coverage for forged certificates, root replacement,
  target user/device binding, concurrent claims, fallback exhaustion, device
  removal, live gateway notification delivery, request body limits, and
  configuration limits. The Postgres test runs when
  `FILAMENT_TEST_DATABASE_URL` is configured.

The OpenMLS provider-chain vulnerability blocker is resolved by pinning the
complete OpenMLS crate family to signed upstream fix commit `0e99bc88`. This
selects `hpke-rs 0.7.0` and patched libcrux releases while the project waits for
the next crates.io release; no vulnerability advisory is ignored.

Still required before Phase 1 can be called complete:

- Conversation-scoped peer surfacing of device-list changes follows the Phase
  2 conversation mapping; Phase 1 emits owner-scoped directory notifications.
- The desktop target now provides a validated, redacted native host boundary
  for the seven audited commands. The thin Tauri adapter is supply-chain
  blocked: Tauri 2.11.5 pulls unmaintained GTK3 bindings, an unsound GLib
  advisory, and MPL-2.0 transitives forbidden by `cargo-deny.toml`. No policy
  exception was added. A production launcher/backend still must inject
  authenticated session, platform storage, network, and MLS capabilities.

Phases 2 and 3 are complete. The client core implements a bounded two-user MLS
conversation lifecycle: claimed-KeyPackage validation against pinned roots,
staged Add/Welcome and safe Remove creation, acceptance-gated commit merge,
strict multi-device Welcome/membership validation, PrivateMessage
encryption/decryption, fail-closed routing-hint checks, and bounded per-sender
generation reordering.
The server now has the v13 Delivery Service foundation for
`mls_v1` conversations: downgrade-protected crypto-mode records, conversation membership
and group mapping, opaque commit/message persistence, deterministic
single-writer epoch ordering, GroupInfo retrieval, exact ciphertext padding
buckets, configurable expiry deadlines, per-IP/user/device/group transport
limits, and active `mls_commit`, `mls_welcome`, and `mls_message` gateway
notifications. The v14 mailbox increment snapshots bounded active-device
deliveries at send time, exposes authenticated/cursor-bounded mailbox reads,
accepts batched acknowledgments only from owned active devices, hard-deletes
ciphertext after every snapshotted device acknowledges, and runs bounded TTL
garbage collection for opaque messages and commits. Missing participant device
capability fails closed with a typed error. The v15 provisioning increment
atomically creates or explicitly upgrades two-user conversations with their
initial commit, Welcome, and GroupInfo; requires active devices for both users;
supports exact idempotent retries; prevents duplicate encrypted user pairs; and
enforces the one-way `plaintext` to `mls_v1` transition in Postgres. The web
client strictly decodes routing notifications but retains no decryption
capability. The v16 commit-mailbox increment binds every Welcome to its exact
active target device, snapshots bounded per-device commit deliveries, exposes
cursor- and byte-bounded offline reads, and hard-deletes commit/Welcome blobs
after all-device acknowledgment or TTL. The native client core now processes
bounded message-mailbox pages with preflight cursor/identifier validation,
fail-closed routing-hint conversion, MLS authentication/decryption, per-entry
failure isolation, generation-gap surfacing, and acknowledgment construction
only for successfully authenticated records. It also processes commit-mailbox
pages as a strict epoch chain: recipient-bound Welcomes establish initial
state, authenticated peer updates advance existing state, membership changes
are limited to one safe device Add or Remove, processing stops at the first
rejected epoch, and acknowledgments cover only the durable success prefix.
Authenticated application padding and
exact transport buckets make generated client ciphertext compatible with the
Delivery Service. The native client now persists a versioned, bounded,
single-record checkpoint containing the complete OpenMLS provider, certified
device signer, pinned roots, group epochs, generation counters, and buffered
generation gaps. Restart restores revalidate all certificates, identifiers,
pins, membership, epochs, and record bounds before returning operational state.
Multi-device churn now adds one root-certified device per recipient-bound
Welcome, processes the same commit without Welcome on existing devices,
enforces 200 total leaves and 100 devices per user, rejects third-user or
duplicate leaves and final-user-device removal, cryptographically evicts
removed devices, and survives durable restart. The native commit pipeline now
rebases rejected self-update, Add,
and Remove intents on the authenticated single-writer winner, emits a fresh
recipient-bound Welcome for a rebased Add, treats already-applied changes as
satisfied, invalidates changes made unsafe by the winner, and preserves pending
intent across durable restart. The native durable-mailbox coordinator now
atomically persists consumed MLS state, bounded authenticated local-history
records, and per-group message or commit acknowledgment outboxes. Pending
acknowledgments survive restart and block additional group processing until a
successful idempotent server response; uncertain writes shut the runtime down
until the last complete checkpoint reloads. Downgrade routing hints are exposed
as typed rejections and never written or acknowledged. Two-user desync recovery
now validates signed GroupInfo routing fields and pinned membership, constructs
the external commit against an isolated clone of the complete MLS checkpoint,
accepts only the constrained root-certified `NewMemberCommit` shape at peers,
and adopts the replacement only after exact server acceptance and durable
persistence. Group DMs now use the same acceptance-gated recovery boundary
with an exact caller-supplied root-pin set, authenticated replacement-leaf
handling, durable restart coverage, and deterministic participant-Add rebase
after a competing group commit wins. Group DMs can now pin exactly one
Delivery Service Ed25519 identity in the authenticated MLS Group Context.
Every client authenticates external proposals against that pin, hard-rejects
external Adds and all non-Remove kinds before proposal storage, and lets
non-target members stage acceptance-gated commits for valid Removes; a
targeted device retains the authenticated proposal only to verify the winning
commit by reference. Group message creation/replies, edits,
delete-for-everyone, reactions, and pins now use a strict, versioned event
envelope wholly inside the MLS application ciphertext. Canonical typed IDs and
independent content/event caps are enforced before encryption and after
decryption; Markdown and quote previews expose only safe UI tokens, while link
previews, typing, and read receipts remain absent from protocol v1. The desktop
target now exposes the exact audited command manifest through a validated
capability-oriented native backend without accepting key material, paths, or
native identity. Final Tauri adapter and production backend/UI integration
remain. Member-authored opaque proposal transport now uses bounded,
epoch-checked, per-device mailboxes with active `mls_proposal` notifications;
the server external-sender now has stable operator-provisioned key custody, an
authenticated public-identity contract, and a Remove-only signing surface;
device tombstones now atomically generate signed Remove proposals with bounded
reconciliation deadlines. Message, commit, and proposal mailbox fanout now
uses the persisted MLS leaf map as its sole audience, bounded to 2–100 users
and 200 leaves. The server atomically provisions 3–100-user groups with a
shared multi-recipient Welcome, applies exact Add/Remove routing deltas, and
blocks sends while policy eviction is unresolved. Native clients surface
membership rows only after authenticating the matching MLS commit, and a
20-member churn regression covers delivery and eviction. Phase 4 is complete.
The native client encrypts files and client-generated thumbnails
with independent random ChaCha20-Poly1305 keys through the approved OpenMLS
provider, authenticates all private descriptors inside strict MLS application
events, pads ciphertext to exact transport buckets, and verifies AEAD, padding,
hash, and client-sniffed MIME before exposing plaintext. The server now relays
only exact-bucket opaque attachment blobs through active-leaf, quota-bounded,
per-device transient mailboxes with explicit verification acknowledgments and
all-device/TTL hard deletion. New devices now restore bounded authenticated
local history from an existing root-certified device through a separate,
short-lived, signed HPKE page protocol with atomic SQLCipher import; the server
never receives plaintext or transfer keys. Opt-in portable backup now snapshots
only the account root identity and canonical authenticated local history,
derives a wrapping key with fixed Argon2id parameters (64 MiB, three passes),
and encrypts an account-bound, versioned blob with ChaCha20-Poly1305. Restore
excludes device/ratchet state, validates every record, and applies the root and
history in one conflict-safe SQLCipher transaction. Per-conversation
disappearing timers are now negotiated in authenticated MLS events, mirrored
by an exact bounded Delivery Service TTL, persisted with the mailbox
checkpoint, carried through history sync and backup, hidden immediately at
expiry, and hard-deleted through an atomic encrypted-store sweep. Native local
search now rebuilds a bounded Tantivy RAM index from authenticated SQLCipher
history, materializes same-author edits/deletes, excludes expired records,
accepts only bounded literal-token queries, and returns safe Markdown tokens
without any server request or plaintext index file.
Phase 5 has begun with the native MLS-to-media boundary. Clients derive a
32-byte, domain-separated exporter secret bound to the exact authenticated
group and epoch, retain it only in an opaque zeroizing Rust handle, and rotate
only after acceptance-gated commit merge. Peer agreement, self-update rekey,
and post-removal export denial are covered by native tests. A bounded periodic
rekey scheduler stages ordinary MLS self-update commits at 60–3,600-second
intervals (900 seconds by default) and resets after any authenticated epoch
advance. An optional in-crate bridge now installs those secrets into LiveKit's
native libwebrtc AES-GCM frame-cryptor key provider with HKDF, opaque key
custody, strict same-group sequential epoch rotation, and no IPC surface.
Native cryptor tests verify endpoint agreement, opaque ciphertext relay, and
post-rotation exclusion for a peer without the new MLS exporter. No
frame-encryption construction was invented. Native sender/receiver attachment
and the LiveKit Rust SDK room connection lifecycle now fail closed around
mandatory GCM, exact room/participant bindings, loopback-only plaintext
signaling, disabled automatic subscriptions, bounded event draining, track
caps, and pre-publication cryptor verification. Remote publication discovery
and subscription now stay behind the native guard: exact participant/SID and
current-epoch cryptor checks gate bounded decoded audio/video streams,
unsolicited subscriptions close the room, and timeout/drop paths unsubscribe.
Current WebView2 and WKWebView diagnostic hosts have now exercised both encoded
frame directions. Ubuntu 24.04 WebKitGTK 2.52.3 reports WebRTC and encoded
transforms unsupported; the pinned native LiveKit/libwebrtc binding and epoch
rotation test passes on Linux. Minimum/oldest runtime, other supported Linux
baselines, and final packaged-client verification remain required before media
can be enabled. Apple Silicon native
testing also found and fixed final-link stripping of libwebrtc Objective-C
categories with a macOS-only standard retention flag. The Apache-2.0 LiveKit
client SDK is pinned to 0.7.53, matching the reviewed libwebrtc 0.3.42 bridge. Combined
desktop linkage is currently blocked because SQLCipher's vendored OpenSSL and
libwebrtc's bundled BoringSSL export colliding symbols; no unsafe linker
workaround or storage downgrade was added.
Phase 5.5 has begun with a machine-readable packaged-client support contract
and ADR. The initial matrix is Ubuntu 24.04 x86-64 (`.deb` and AppImage),
macOS 15 on architecture-scoped Apple-silicon and x86-64 artifacts, supported
Windows 11 x86-64 (MSI), Android API 33+ arm64 targeting API 36, and iOS 17+
device/simulator builds. The [December amendment](../docs/adr/0002-packaged-client-platforms.md)
makes iOS required alongside the other four targets. Tauri v2 is the
selected desktop/mobile adapter so the locally bundled SolidJS application can
reuse one typed Rust boundary. Runtime scaffolding is approved under exact
license and RustSec exceptions for the current Tauri 2.11.5 graph. The
maintainer approved those enumerated temporary exceptions on 2026-07-22 after
confirming that 2.11.5 remains the latest stable release. Patchable `anyhow`,
`time`, and `quick-xml` findings remain denied, the exception scope expires for
review on 2027-01-18, and no unsafe FFI fallback or privileged-command
expansion was added. Media remains disabled on every target until its final
packaged probe passes. The first shared Tauri runtime now compiles and produces
a locally launchable macOS `.app`; it binds generated ACL permissions to only
the seven audited commands, caps IPC requests at 16 KiB, blocks remote runtime
navigation, disables update artifacts, and uses a typed fail-closed backend
until production coordination is wired. The desktop packaging gate now builds
the declared Linux Debian/AppImage, macOS 15 Apple-silicon and Intel app/DMG,
and Windows MSI paths on explicit host architectures. A bounded cross-platform
verifier rejects symlinks, secret-like or source-map assets, remote HTML code,
missing/duplicate formats, and oversized bundles before emitting deterministic
artifact and local-web-bundle SHA-256 evidence. These are packaging gates, not
the still-pending production messaging or upgrade smoke suites. Debian and MSI
artifacts are now installed in CI, the macOS disk image is mounted, and all
three paths plus the AppImage must survive a bounded offline launch with dead
proxy endpoints and no process-tree network socket. Redacted launch evidence
is retained with each desktop artifact. Mobile simulator launch tests remain
deferred; their build and artifact-integrity gates remain active. The
Android gate now pins API 36, build-tools 36.0.0, NDK 27.2.12479018, Java 21,
and the arm64 Rust target; regenerates the mobile project from the locked CLI;
verifies the API 33 floor, API 36 target, and cleartext denial; and produces
integrity-checked local `.apk` and `.aab` paths without repository signing
secrets. The iOS gate now uses full Xcode in macOS 15 CI, regenerates the
locked Tauri project, enforces the iOS 17 floor and exact bundle identifier,
builds an unsigned Apple-silicon simulator `.app`, and emits the same bounded
local-bundle and artifact-integrity evidence. Device release evidence requires
both a signed `.app` and `.ipa`, so simulator evidence cannot satisfy the
release gate. Local Android generation remains blocked on the development
host's absent toolchain, while local iOS generation is blocked by command-line
tools without an iPhone SDK. Both implementation paths remain selected;
signed iOS device packaging awaits external Apple credentials and owner
review. The packaged runtime now injects native session custody through the
existing audited commands: it stores one strict, versioned access/refresh
record in the platform credential service, caps the record at 12 KiB,
revalidates it on load, zeroizes token buffers, and deletes it idempotently on
logout. Credential identifiers remain native-only. The packaged WebView keeps
the active pair in memory only, removes legacy `sessionStorage` credentials at
startup, and never persists a duplicate plaintext session record. Browser
builds retain their tab-scoped session behavior. The host now discovers the
authenticated user through one compile-time HTTPS authority with redirects
disabled and 256 KiB body caps. Accounts with an empty certified-device
directory can enroll their first native device: the root identity, complete
OpenMLS provider state, and an exact retryable KeyPackage upload outbox are
atomically persisted in SQLCipher before certificate publication. Existing
accounts remain QR-pairing-gated, every returned device certificate is checked
against the local root, and uncertain uploads retry idempotently after restart.
Mailbox coordination, encrypted messaging UI, packaged network smoke coverage,
and non-desktop platform custody evidence remain fail closed. Destructive
root-identity rotation is now production-wired through the
existing audited command: the native host verifies the complete signed public
chain against its local pin, persists a bounded replacement root, fresh
signer/provider checkpoint, and KeyPackage outbox before submission, and
reconciles exact idempotent retries after response loss or restart. Confirmed
adoption atomically resets MLS group state for authenticated external-commit
recovery, advances the durable sequence, and never exposes replacement secrets
to UI code. The packaged host now drains a bounded rotating set of known
DM/group-DM commit and message mailboxes from the compile-time HTTPS authority.
It derives all routes and root pins from the authenticated MLS checkpoint,
retries durable acknowledgment outboxes before later reads, processes commits
before messages, and stops a group on hostile MLS data. Lost acknowledgment
responses survive restart without duplicate decryption or volatile
acknowledgment. Conversation initiation, encrypted send/presentation UI,
proposal and attachment coordination, packaged network smoke coverage, and
non-desktop platform custody evidence remain fail closed. The locally bundled
SolidJS client now exercises the existing audited command manifest: login and
refresh establish native credential custody before session adoption, logout
clears it independently of remote teardown, encrypted-store initialization
feeds only a strictly decoded public settings snapshot to the UI, and
destructive root rotation requires the exact typed confirmation. No privileged
command was added; encrypted conversation send/presentation remains disabled.
Native session rotation now preserves an initialized SQLCipher/MLS runtime only
after the replacement access token authenticates as the exact same user.
Cross-user or temporarily unverifiable replacements clear in-memory E2EE state
after credential adoption, hostile/rejected identity responses retain the
previous credential and state, and every accepted replacement interrupts the
old gateway listener. Refresh-token rotation remains owned by the existing UI
auth flow so native and webview code cannot race a single-use refresh token.
The Delivery Service now persists a fixed SHA-256 receipt covering every
commit request field and recognizes only exact field-equivalent retries
of the accepted epoch. The receipt survives transient commit-mailbox deletion
but expires through the same bounded TTL collector.
Response-loss reconciliation can therefore return the original success
without replaying membership, mailbox, or notification side effects, while
altered same-epoch requests remain deterministic conflicts. This is the
durability prerequisite for production proposal and outbound commit
coordination. The native MLS coordinator now consumes one bounded Delivery
Service proposal at a time, accepts only the pinned external sender's
authenticated Remove shape, and atomically checkpoints the resulting MLS
state with a proposal-acknowledgment outbox and exact member-authored commit
request. Commit response loss is restart-safe through exact retries, accepted
commits merge only after a matching server response, and a durable accepted
marker closes the crash window between the merged checkpoint and outbox
cleanup. The packaged host now reads bounded proposal mailboxes from its pinned
HTTPS authority, submits exact durable commits before releasing proposal
acknowledgments, and retries accepted commits idempotently after response loss
or restart. Proposal work uses the same bounded rotating group selection and
per-group iteration cap as the other mailboxes and precedes commit/message
reads, while targeted devices retain authenticated proposals until the peer
commit arrives. Proposal-derived epoch conflicts now fetch the bounded commit
mailbox, authenticate the exact winning MLS transition and its routing delta,
and atomically checkpoint the winner, its acknowledgment, and either a fresh
rebased Remove request or a durable invalidation marker. Only the strict
`epoch_conflict` response enters this bounded retry path; hostile or unrelated
conflicts remain fail closed.
Outbound encrypted application messages now use the same restart-safe native
boundary. The MLS sender-ratchet checkpoint, exact opaque request, authenticated
event plaintext, generation, and disappearing-message routing hint are stored
atomically in SQLCipher before submission. A fixed-size Delivery Service
receipt returns the original message ID only for a field-equivalent ciphertext
retry, survives transient mailbox deletion, rejects altered replay metadata,
and expires through bounded garbage collection. The packaged host retries that
durable request before processing later group epoch work and commits the
sender's authenticated local-history row only after the exact response is
confirmed. Native direct-message provisioning now authenticates a claimed
KeyPackage against an exact root pin and server-routed device, rejects
duplicate peer/group state, and atomically persists the exact request with an
isolated complete MLS candidate and exact base-checkpoint digest before
submission. The packaged host
reconciles that durable request through the bounded HTTPS authority before any
mailbox work, adopts the accepted epoch only after exact response validation,
and closes both response-loss and accepted-checkpoint cleanup crash windows
across restart. The existing seven-command IPC surface is unchanged:
KeyPackage claim/directory selection and conversation initiation are not
exposed to the webview pending explicit privileged-surface review, and the
encrypted composer/presentation UI remains fail closed.
Inbound encrypted attachments now follow the same production native boundary.
The host discovers private descriptors only in MLS-authenticated SQLCipher
history, downloads exact-bucket opaque blobs from the pinned HTTPS authority,
verifies AEAD, padding, hash, and sniffed MIME, and atomically persists
bounded plaintext chunks with a verified-decryption acknowledgment outbox.
Lost acknowledgment responses retry after restart, expired content is
hard-deleted in bounded transactions, and hostile response types, lengths,
descriptor substitutions, or torn local records fail closed. The full
32 MiB transport range fits the 4 MiB local-record cap without expanding the
seven-command IPC manifest. Outbound attachment preparation now encrypts and
atomically chunks one exact upload per group into SQLCipher before submission.
The packaged host retries identical opaque bytes after response loss, validates
the exact server acceptance, authenticates the private descriptor inside a
retry-safe MLS attachment event, and removes the upload record only after exact
local authenticated history proves message acceptance. Upload and message
response loss both survive restart without ciphertext substitution or duplicate
composition; expired accepted uploads are hard-deleted. Attachment composition
and presentation remain unavailable to the webview pending the
privileged-surface review.
The packaged host now continues its bounded durable coordinator after native
initialization without depending on settings-panel reads. A native-only
15-second scheduler skips contended passes, applies a five-minute capped
exponential retry backoff, and stops when the host is dropped. It adds no IPC
surface and cannot accept identities, destinations, paths, or key material
from UI code.
The packaged host now also connects a native WSS listener to the same
compile-time authority using bearer-header authentication. It requires an
exact user-bound `ready`, enforces 64 KiB frame/message limits, strictly
validates MLS routing events, and coalesces them into a bounded group-wake
queue. Known-group proposal, commit, Welcome, and message notifications drain
the durable mailbox immediately; the timer remains reconciliation for missed
events and offline recovery. Connection/TLS/handshake, read, ready, idle, and
reconnect deadlines are bounded; session replacement or logout invalidates the
old listener. No gateway data is trusted as ciphertext or membership state.
This is the Phase 5.5 realtime mailbox-wake slice recorded in detail below;
commit `f2746acb` implements it on top of the periodic reconciliation baseline
from `d07264ae`. Follow-up transport hardening now directly covers missing
readiness, binary and oversized frames, idle close, bounded reconnect
scheduling, wake overflow, token expiry, and session replacement/logout
interruption. The first failed reconnect now waits the documented one second
before the exponential schedule advances, rather than skipping directly to
two seconds.
The native listener now also consumes strict `keypackage_low` wakes for the
exact active certified device. Group mailbox, directory, and KeyPackage work
share the same 128-item coalescing bound. A wake can generate only the bounded
difference to the advertised water mark, capped at ten ordinary single-use
packages; it cannot select another local identity or infer that a replacement
last-resort package is safe. The complete OpenMLS provider checkpoint and
exact upload outbox commit atomically in SQLCipher before submission, and
response loss retries the same public packages through initialization or
periodic native coordination without adding IPC.
Strict owner-bound `device_list_update` wakes now share that native queue and
trigger immediate public-directory revalidation of the active certificate
against the locally pinned root. Authenticated device removal, certificate
replacement, or account mismatch clears volatile MLS capability and interrupts
the gateway while preserving SQLCipher state. The legitimate zero-device event
emitted after final-device removal is accepted and schedules the same immediate
revocation check. Cross-user hints disconnect, temporary directory outages
retain active state, and the periodic coordinator performs the same check so a
missed wake cannot leave a revoked device active indefinitely.
The PostgreSQL/Axum integration smoke now binds the real gateway on a loopback
socket, authenticates the established-DM recipient with a bearer header and no
URL token, observes a ciphertext-free `mls_message` wake, then fetches and
OpenMLS-authenticates the durable mailbox record. After disconnecting the
gateway it sends a second message and proves the same MLS state recovers it
through the durable REST mailbox without any plaintext-table write. The same
regression now proves that a certified device which was never added as an MLS
leaf receives no commit, proposal, message, or attachment delivery. This is
real server/native-core integration evidence, not yet an installed packaged
artifact smoke. Repeated schema bootstrap also remains safe after a group DM
churns down to two members: the legacy two-user-DM backfill now ignores either
conversation-ID or canonical-user-pair conflicts instead of failing server
startup.
The shared mobile runtime now closes a previously hidden custody gap in the
cross-platform `keyring` compatibility layer, which intentionally selects no
default store on iOS or Android. Before any native session or SQLCipher key
entry can open, iOS installs the local Protected Data/Keychain backend and
Android installs a SharedPreferences vault encrypted by Android Keystore.
Platform initialization failure aborts startup without a file or plaintext
fallback. Target-specific dependency/feature and source-policy tests protect
the selection; the existing mobile package builds provide cross-target linkage
coverage. The CI packages now also cross an installed-runtime boundary:
Android API 36 x86-64 and an available iOS 17+ Apple-silicon simulator install
the locally bundled application, perform bounded initial and restart launches,
then uninstall, reinstall, and launch again. Android verifies airplane mode;
both builds pin the native authority to a dead loopback HTTPS endpoint and
emit path-, process-, and device-identifier-free evidence. Because native
credential-store selection occurs before the Tauri backend opens, every launch
also exercises fail-closed mobile custody initialization. This does not yet
exercise authenticated credential persistence or logout, does not replace the
required arm64 Android artifact gate or signed iOS device evidence, and is not
the packaged E2EE messaging smoke suite. Those lifecycle, device, and messaging
gates remain required before Phase 5.5 can complete.
Per maintainer direction, simulator/device-only Phase 5.5 evidence is deferred
while implementation continues with Phase 6. Phase 6 now has its immutable
channel-confidentiality foundation. `channel_type = plaintext | encrypted` is
a typed domain/API/gateway field and a v22 database invariant. Existing rows
backfill to plaintext; the database rejects mode changes and rejects ordinary
message or attachment rows for encrypted channels. The ordinary channel CRUD
route cannot create a half-provisioned encrypted channel and returns a typed
conflict until channel metadata, authorized membership, the initial MLS
commit, Welcome recipients, and GroupInfo can be committed atomically.
Plaintext REST/gateway ingestion paths return a typed E2EE-required error for
an encrypted channel. The web-only client retains the classification but
excludes encrypted channels from selection, history, composer, attachment,
search, and voice paths without a plaintext fallback. Workspace policy is now
a strict `disabled | require_moderator_membership | unrestricted` domain/API/
gateway value backed by v23. Existing and new workspaces default to disabled;
Migration v31 replaces the initial blanket policy-transition freeze: relaxing
to `unrestricted` is allowed without changing membership, tightening to
`require_moderator_membership` requires every moderator to already be an
authorized MLS member of every encrypted channel, and disabling remains
forbidden while any immutable encrypted channel exists. Disabled policy
rejects encrypted-channel requests before the atomic-provisioning boundary. The v24
atomic provisioning increment now creates a bounded encrypted
text channel, its exact current authorized membership, epoch-1 commit, shared
Welcome recipients, leaf routing, GroupInfo, and immutable channel/group
binding in one transaction. It freezes membership and role authorization,
requires every 2–100-member participant to have post permission and an active
certified device, supports exact idempotent retries, and emits the existing
ciphertext-free channel and MLS routing notifications only after commit.
Workspace kick and ban now atomically queue one signed external Remove proposal
per affected encrypted-channel leaf with the structural membership change.
Pending removals block all encrypted sends until a member-authored commit
cryptographically evicts the target, while database triggers reject bypass
deletions. Structural workspace joins no longer imply encrypted-channel
membership or ciphertext routing. An existing channel member must still submit
an acceptance-gated MLS Add with a recipient-bound Welcome for an exact active
certified device; pre-Add group transport remains non-enumerating and
unavailable without a plaintext fallback. Role/permission
loss now crosses the same boundary: role definition, role assignment, legacy
member-role, and channel-overwrite mutations are evaluated against the exact
effective `CreateMessage` layers and atomically queue signed Removes for every
newly unauthorized leaf. The v26 database guard rejects direct
permission changes without each exact pending proposal. Existing workspace
members whose eviction completed can now be re-added after permission
restoration through the ordinary acceptance-gated member-authored MLS Add
commit. The server requires both committer and target authorization, exact
active device ownership, and a recipient-bound Welcome; v27 database triggers
independently enforce the same leaf boundary, including atomic bootstrap
leaves staged before the channel binding. Migration v28 separates structural
workspace joins from cryptographic channel membership while retaining the
exact signed-Remove guard for structural departures. Migration v29 enforces
`require_moderator_membership` as a visible cryptographic roster invariant:
moderator promotion requires prior membership in every encrypted channel,
permission mutations cannot make a moderator ineligible, and member-authored
commits cannot remove the moderator's final leaf while the role remains
assigned. Migration v30 and the provisioning contract now install a bounded
set of initial role/member permission overwrites in the same transaction and
require the MLS roster to equal the exact effective posting audience.
Unauthorized injections, authorized omissions, invalid targets, capability
gaps, and moderator exclusions fail closed without partial channel state.
The server now samples the oldest 1,000 incomplete policy evictions every 30
seconds through a deadline-first v32 partial index and exports pending,
overdue-age, and scan-saturation gauges. Overdue state emits a change-sensitive
structured warning while encrypted sends remain blocked until the exact
authenticated Remove commit completes. Monitoring never performs an unbounded
table scan or sort. The native durable-mailbox coordinator now requires every
Delivery Service external Remove to carry its bounded reconciliation deadline,
then atomically persists that deadline with the MLS-authenticated target leaf,
checkpoint, acknowledgment, and acceptance-gated commit. A restart-safe typed
status distinguishes pending from overdue. The existing audited settings
command now exposes a bounded, identity-redacted warning surface derived only
from authenticated SQLCipher state. Both states keep sends blocked. The status
clears only after the local commit is accepted or an exact peer Remove commit
authenticates and becomes durable; targeted devices become cryptographically
inactive. Missing
deadlines, record substitution, duplicate or malformed warnings, and premature
completion fail closed. Target identities and proposal details remain
native-only, and no IPC command was added. A removal target's later native
passes skip duplicate proposal reads but continue draining the commit mailbox,
so the authenticated peer eviction cannot deadlock behind the pending-policy
guard. The Delivery Service now snapshots each exact removed device alongside
the post-commit audience and permits that active owned device to read and
acknowledge only its unexpired eviction commit after membership deletion. A
real PostgreSQL/OpenMLS regression provisions an encrypted channel, triggers
role loss, processes the server-signed Remove through the durable native
coordinator, and proves that the evicted device loses message-mailbox access
and cannot decrypt the next epoch while a remaining leaf receives it.
Large-group performance work remains unavailable.

---

## Execution Model

**Serial subagent execution.** Each phase is dispatched to a subagent that runs to completion, commits, and the next phase is dispatched only after the commit lands. No parallelism between phases.

### Per-Phase Subagent Contract

Each subagent receives:

1. **Goal** — what the phase must accomplish (from the phase section below).
2. **Context** — the full text of the corresponding `PLAN_E2EE.md` phase section, relevant `AGENTS.md` excerpts, the current repo file tree, and integration points listed in each phase.
3. **Deliverables checklist** — concrete artifacts the subagent must produce.
4. **Exit criteria** — gates that must pass before the subagent commits.
5. **Stop-and-ask triggers** — conditions from `AGENTS.md` §9 that require halting for human input.

### Quality Gate (every phase, before commit)

```bash
cargo fmt --all
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-targets
cargo audit
cargo deny check --config cargo-deny.toml
```

Phases that add OpenMLS or SQLCipher dependencies may need `cargo vet` configuration (see Phase 0 deliverable).

### Commit Convention

- One commit per phase (or one feature commit + one refactor commit if the subagent restructures).
- Commit message format: `feat(e2ee): phase N — <short description>`
- Branch: `feat/e2ee-implementation`

---

## Codebase Integration Points

### Workspace (`Cargo.toml`)

```
crates/filament-core/          — domain newtypes, invariants, permission engine
crates/filament-protocol/       — gateway envelope { v, t, d }, event manifest
apps/filament-server/           — Axum REST + WS gateway, Postgres, Tantivy, LiveKit
apps/filament-client-desktop/src-tauri/ — Tauri IPC security layer
```

### Server module map (`apps/filament-server/src/server/`)

```
mod.rs              — module declarations
auth.rs             — token auth, IP resolution, message validation
auth_repository.rs  — session/refresh-token persistence
core.rs             — AppState, AppConfig, constants, metrics state
db/                 — schema bootstrap + migrations (v1–v11)
directory_contract.rs — IP network types, join policy constants
domain/             — attachments, reactions domain logic
errors.rs           — AuthFailure error type
gateway_events/     — event builders (connection, message_channel, presence_voice, workspace, profile, friend, envelope)
handlers/           — REST handlers (auth, friends, guilds, media, messages, profile, search)
metrics.rs          — Prometheus counters
permissions.rs      — channel permission snapshot
realtime/           — gateway WS runtime (connection, ingress, fanout, search, voice)
router.rs           — route definitions, rate limit layers, body limits
types.rs            — DTOs (request/response structs, path/query extractors)
```

### Gateway event manifest

`crates/filament-protocol/src/events/gateway_events_manifest.json` — add new `mls_*` and `device_*` event types here with `schema_version`, `scope`, and `lifecycle`.

### Database migrations

`apps/filament-server/src/server/db/migrations/` — numbered `v1` through `v11`. New E2EE schema additions continue as `v12_e2ee_*`, `v13_*`, etc.

### Existing protocol patterns

- Envelope: `Envelope<T> { v: u16, t: EventType, d: T }` — all new events use this.
- `EventType` validation: lowercase ASCII + digits + `_` and `.`, max 64 chars.
- All DTOs use `#[serde(deny_unknown_fields)]` for strict boundary parsing.
- `PROTOCOL_VERSION = 1`, `MAX_EVENT_BYTES = 64 KiB`.

### Cargo deny license allowlist

`cargo-deny.toml` allows: MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Unicode-3.0, Zlib. OpenMLS is MIT — compatible. Any new dependency must pass this gate.

---

## Open Decisions to Lock in Phase 0

These are from `PLAN_E2EE.md` §"Open Decisions". The subagent for Phase 0 should draft recommendations; the maintainer ratifies before Phase 1 begins.

| # | Decision | Recommended | Rationale |
|---|-----------|-------------|-----------|
| 1 | Backup default | Opt-in passphrase backup | Hard no-backup kills adoption; Signal relented |
| 2 | Deniability | Accept MLS in-group non-repudiation | Record in ADR; deniable auth is rejected complexity for v1 |
| 3 | Message franking | v1.5 candidate | Decide after Phase 3 telemetry |
| 4 | Guild encrypted channel size ceiling | Hard cap 5k leaves initially | Uncapped deferred until perf gates prove out |
| 5 | Web client future | Permanent exclusion for v1; revisit as disclosed-degraded tier | No viable browser trust model against adversary #1 |
| 6 | Baseline suite | 0x0003 (X25519/ChaCha20-Poly1305) | Library maturity + performance |
| 7 | Read receipts / typing in E2EE | Off by default; inside ciphertext if shipped | Metadata cost |
| 8 | KT construction | Defer to Phase 8 design | VRF vs CT log — evaluate then |
| 9 | Moderation bots in encrypted channels | Allow (workspace opt-in, disclosed) | Visible member, not hidden recipient |

---

## Phase 0 — Design Lock & Engineering Spikes

**PLAN_E2EE.md reference:** §"Rollout Phases → Phase 0"

### Goal

Lock all design decisions into ratified documents and wire contracts. Produce the ADR, update the threat model, define all API/event schemas, run engineering spikes to de-risk OpenMLS integration. No production code beyond the ADR, docs, wire-contract types, and spike harnesses.

### Deliverables

1. **ADR document** at `docs/adr/0001-e2ee-mls-openmls.md`:
   - OpenMLS selection + ciphersuite 0x0003 + agility plan
   - Rejected alternatives with rationale (libsignal: AGPL-3.0 + infra coupling; vodozemac: weak group PCS, no membership auth, no exporter, no PQ path; static per-device: no FS/PCS against archive adversary)
   - MLS in-group non-repudiation acceptance (Open Decision 2)
   - Web-client exclusion with code-delivery rationale
   - Packaged-client architecture (bundled assets, Rust-core crypto behind IPC, device-bound keys)
   - Mailbox retention model + backup policy (Open Decision 1)
   - OpenMLS dependency license justification (MIT — passes cargo-deny)

2. **Threat model update** — merge the `PLAN_E2EE.md` threat model into `docs/THREAT_MODEL.md` E2EE section (partially present; verify completeness and ratify).

3. **Wire contracts** in `crates/filament-protocol/`:
   - DTO structs for all E2EE endpoints (see `PLAN_E2EE.md` §"API/Protocol Additions"):
     - `PUT /e2ee/devices/{device_id}` — device certificate publish
     - `GET /e2ee/users/{user_id}/devices` — certified device list
     - `POST /e2ee/keypackages` — KeyPackage pool upload
     - `POST /e2ee/keypackages/claim` — KeyPackage claim
     - `GET /e2ee/groups/{group_id}/info` — encrypted GroupInfo
     - `POST /e2ee/groups/{group_id}/commits` — Delivery Service commit ingestion
     - `POST /e2ee/groups/{group_id}/messages` — PrivateMessage transport
   - Gateway event data types for: `mls_message`, `mls_commit`, `mls_welcome`, `mls_proposal`, `device_list_update`, `keypackage_low`
   - Add all new event types to `gateway_events_manifest.json`
   - All structs use `#[serde(deny_unknown_fields)]` and enforce size bounds at parse time

4. **E2EE domain types** in `crates/filament-core/`:
   - `DeviceId` (ULID newtype)
   - `DeviceCertificate` (struct with invariant validation)
   - `GroupId` (MLS group identifier newtype)
   - `ConversationCrypto` enum (`Plaintext | MlsV1`)
   - `CiphersuiteId` (u16 newtype, validates against known suite IDs)
   - `EpochTag` (newtype for MLS epoch)
   - Unit tests for all newtype invariants

5. **Engineering spike: OpenMLS 2-member group round trip** in `spikes/e2ee-mls-roundtrip/`:
   - Rust CLI harness (separate crate, not in workspace members)
   - Create group, add member, send message, remove member, external-commit recovery
   - Against a fixture in-process Delivery Service
   - Validates OpenMLS API surface and identifies integration patterns

6. **Engineering spike: insertable-streams verification** in `spikes/e2ee-webview-check/`:
   - Verify `RTCRtpScriptTransform` / insertable-streams availability in WKWebView and WebKitGTK
   - Document results; informs Phase 5 media path

7. **Cargo vet / supply chain setup**:
   - Add `cargo vet` configuration (or document equivalent review process)
   - Audit OpenMLS transitive dependency tree against cargo-deny license allowlist
   - Document any advisory exceptions needed (like the existing `RUSTSEC-2024-0384` pattern)

### Exit Criteria

- [x] ADR approved by maintainer
- [ ] `docs/THREAT_MODEL.md` E2EE section ratified
- [ ] Wire contract types compile, parse with strict validation, and have unit tests
- [ ] Gateway event manifest includes all new `mls_*` and `device_*` event types
- [x] OpenMLS spike demonstrates full 2-member lifecycle (create, add, message, remove, external-commit recovery)
- [ ] Insertable-streams spike documents per-webview availability
- [x] Supply-chain gate configured for OpenMLS dependencies

### Stop-and-Ask Triggers

- Adding OpenMLS as a new cryptography dependency → requires maintainer approval (AGENTS.md §9)
- Changing protocol event compatibility → requires maintainer signoff (AGENTS.md §9)

### Integration Points for Phase 1

- Wire contract types in `filament-protocol` → Phase 1 implements the server handlers
- Domain types in `filament-core` → Phase 1 uses `DeviceId`, `DeviceCertificate`, `GroupId`
- OpenMLS spike patterns → Phase 1 production crate structure
- ADR decisions → binding for all subsequent phases

---

## Phase 1 — Identity, Devices, KeyPackages

**PLAN_E2EE.md reference:** §"Rollout Phases → Phase 1", §"Identity and Device Model", §"KeyPackages"

### Goal

Implement the full identity and device management layer: root identity keys, device certificates, KeyPackage pools, QR device pairing, and the local encrypted store foundation. This is the crypto foundation that all subsequent phases build on.

### Deliverables

1. **New crate: `crates/filament-e2ee/`** — MLS client core:
   - OpenMLS integration (group state management, KeyPackage generation, commit/proposal processing)
   - Root identity key generation (Ed25519)
   - Device certificate creation and verification (root-key-signed)
   - KeyPackage pool management (single-use + one ordered, single-use fallback;
     reusable MLS last-resort semantics require a separately reviewed extension)
   - Key material zeroization on drop (`zeroize` crate)
   - Platform CSPRNG only
   - `#![forbid(unsafe_code)]` enforced

2. **Server endpoints** in `apps/filament-server/src/server/handlers/e2ee.rs` (new module):
   - `PUT /e2ee/devices/{device_id}` — publish device certificate
     - Validates certificate signature against published root key
     - Rate-limited per user
   - `GET /e2ee/users/{user_id}/devices` — certified device list
     - Returns public material only; clients verify signatures
   - `POST /e2ee/keypackages` — upload KeyPackage pool
     - Bounded pool size, per-device rate limit
   - `POST /e2ee/keypackages/claim` — claim KeyPackage for target user/device
     - Rate-limited, audit-logged, atomically decrements pool
   - Register module in `handlers/mod.rs` and routes in `router.rs`
   - Add to `ROUTE_MANIFEST` test array

3. **Database schema** — migration `v12_e2ee_identity`:
   - `e2ee_device_certificates` (user_id, device_id, certificate_blob, root_key_pub, created_at, tombstoned_at)
   - `e2ee_keypackages` (device_id, keypackage_blob, is_last_resort, claimed_at, created_at)
   - `e2ee_audit_log` (action, user_id, device_id, metadata_json, created_at) — public material only
   - All MLS blobs stored as opaque `BYTEA`; server never parses interiors

4. **QR device pairing flow**:
   - Encrypted key transfer from existing device to new device
   - Device addition signed by existing device's key
   - In-conversation surfacing event (`device_list_update` gateway event)
   - KeyPackage tombstoning on device removal

5. **Local encrypted store foundation** (client-side, in `filament-e2ee` crate):
   - SQLCipher (or equivalent) encrypted message store abstraction
   - Store key management interface (platform keystore integration point)
   - Foundation only — full history sync comes in Phase 4

6. **Encryption settings panel** (desktop client, SolidJS):
   - Safety number / root key fingerprint display (shareable, QR)
   - Device list (name, added date, verification state, Remove device action)
   - Rotate identity action (destructive, typed confirmation)
   - Backup enrollment status and controls
   - No private-key display or copy surface anywhere

7. **Security controls**:
   - KeyPackage pool size caps (per device, per user)
   - KeyPackage claim rate limits (per user, per device, per IP)
   - Claim audit logging (public material only — never secret material)
   - Device certificate rate-limited publication
   - Zero key material in logs, telemetry, tracing, or crash dumps

8. **Tests**:
   - Unit: device certificate verification, KeyPackage pool invariant enforcement, newtype validation
   - Integration: device publish, KeyPackage claim, rotation, pairing — deterministic with fixture data
   - **Negative test:** server-forged device certificate is rejected by clients (ghost-device injection fails)
   - **Key-isolation audit:** MLS key material confined to Rust core; webview has no key access path (IPC surface review + negative test)

### Exit Criteria

- [x] Deterministic integration tests pass for device publish, KeyPackage claim, rotation, and pairing
- [x] Ghost-device injection negative test passes (server-forged certificate rejected)
- [x] Key-isolation audit passes (IPC surface review + negative test confirms no key access from webview)
- [ ] All quality gates pass (fmt, clippy, test, audit, deny)
- [x] Rate limits and audit logging verified in integration tests

### Stop-and-Ask Triggers

- OpenMLS integration patterns that require `unsafe` → stop and ask
- Platform keystore API that requires privileged Tauri commands → stop and ask (AGENTS.md §9)

### Integration Points for Phase 2

- `filament-e2ee` crate's MLS group operations → Phase 2 uses for 2-member groups
- Device certificate verification → Phase 2 verifies peer devices before group creation
- KeyPackage claim endpoint → Phase 2 uses to bootstrap MLS group creation
- Local encrypted store → Phase 2 stores decrypted message history

---

## Phase 2 — 1:1 DM E2EE (2-Member MLS Groups)

**PLAN_E2EE.md reference:** §"Rollout Phases → Phase 2", §"Conversation Types and Crypto Modes", §"Data Model (Server-Side)"

### Goal

Implement the first end-to-end encrypted conversation type: 1:1 DMs as 2-member MLS groups. This proves the full message transport pipeline — encryption, server relay of opaque blobs, client-side decryption and verification — and establishes the mailbox delivery model.

### Deliverables

1. **MLS group lifecycle** in `filament-e2ee` crate:
   - Create 2-member MLS group from a KeyPackage claim
   - `PrivateMessage` encryption and decryption
   - Commit pipeline with epoch-conflict detection and rebase
   - Per-sender generation counter tracking (delivery-gap detection)
   - External-commit recovery from desync

2. **Conversation crypto mode** integration:
   - `conversation_crypto = plaintext | mls_v1` field on DM conversations
   - Create/upgrade flow: user-explicit enable at creation or upgrade
   - No silent downgrade ever; "downgrade" = explicitly creating a new plaintext conversation
   - Capability gating: both participants must have at least one MLS-capable device; otherwise typed capability error; fail closed

3. **Server endpoints** — extend `handlers/e2ee.rs`:
   - `POST /e2ee/groups/{group_id}/commits` — Delivery Service commit ingestion
     - Single-writer-per-epoch: first order-valid commit for epoch N accepted; competing commits get `409 epoch_conflict`
     - Shape-only validation: size bounds, field presence, epoch monotonicity
   - `POST /e2ee/groups/{group_id}/messages` — `PrivateMessage` transport
     - Opaque blob storage; server never parses MLS interiors
     - Size-bucket padding verification (512 B / 1 KiB / 4 KiB / 16 KiB)
   - `GET /e2ee/groups/{group_id}/info` — encrypted GroupInfo for joins/recovery

4. **Mailbox delivery model**:
   - Per-device delivery acknowledgments
   - Mailbox GC: hard-delete after all-device ack or TTL (default 30 days, configurable)
   - TTL-based GC background task
   - No long-term ciphertext archive

5. **Gateway events** — add builders in `gateway_events/`:
   - `mls_message` — new encrypted message in a group
   - `mls_commit` — membership/state update commit
   - `mls_welcome` — new member welcome
   - `mls_proposal` — pending proposal
   - `device_list_update` — peer device list changed
   - `keypackage_low` — device KeyPackage pool below water mark
   - All events inside `{ v, t, d }` envelope with strict bounds

6. **Wire fields on E2EE message records**:
   - `crypto` (plaintext|mls_v1), `suite`, `epoch`, `sender_device_id` — routing hints only
   - Clients derive all trust state from local MLS verification; server fields can never upgrade displayed trust

7. **Client-side features**:
   - Key-change warnings (passive indicator; blocking interstitial for previously-verified contacts)
   - Gap indicators ("messages may be missing" when generation counters have gaps past threshold)
   - Mailbox acks sent by client on successful decryption

8. **Database schema** — migration `v13_e2ee_messages`:
   - `e2ee_messages` (message_id, group_id, sender_device_id, epoch, suite_id, ciphertext_blob, created_at_unix)
   - `e2ee_message_acks` (message_id, device_id, acked_at)
   - `e2ee_groups` (group_id, conversation_id, current_epoch, group_info_blob, created_at)
   - All ciphertext stored as opaque `BYTEA`

9. **Tests**:
   - Two-device 1:1 churn test: create, message, epoch advance, message, verify decryption
   - Multi-device 1:1 churn: user with 2 devices, both receive and decrypt
   - Out-of-order delivery: messages arrive in wrong order, client reorders by generation
   - Offline catch-up: device comes online, fetches mailbox, decrypts, acks
   - Epoch conflict: two concurrent commits, deterministic `409` rejection, client rebases
   - **Persistence audit:** server records for E2EE fixtures contain opaque envelopes only (no plaintext content, no key material)
   - Capability gating: participant without MLS-capable device → typed error, no fallback
   - Downgrade attempt: server flips `crypto` hint → client fails closed, never falls back to plaintext

### Exit Criteria

- [x] Two-device and multi-device 1:1 churn tests pass, including out-of-order and offline catch-up
- [x] Persistence audit confirms server stores opaque envelopes only
- [x] Epoch-conflict handling is deterministic and tested
- [x] Mailbox ack and GC verified (all-device ack triggers delete; TTL triggers delete)
- [x] Capability gating fails closed with typed error
- [x] Downgrade attempts surface warnings / fail closed, never fall back
- [x] All quality gates pass

### Stop-and-Ask Triggers

- Protocol event compatibility changes (new event types are additive, but if parsing changes affect existing events → stop and ask)

### Integration Points for Phase 3

- MLS group operations → Phase 3 extends to N-member groups
- Commit pipeline with epoch-conflict → Phase 3 adds membership proposals/commits
- Mailbox model → Phase 3 reuses for group DMs
- Gateway event infrastructure → Phase 3 reuses `mls_*` events

---

## Phase 3 — Group DM E2EE

**PLAN_E2EE.md reference:** §"Rollout Phases → Phase 3", §"Audience Model"

### Goal

Extend E2EE from 2-member DMs to N-member group DMs. Add MLS membership proposals/commits, join via Welcome, removal as cryptographic eviction, and external-commit recovery from desync.

**Implemented increment (updated 2026-07-22):** the native MLS core now has a typed
direct-message/group-DM audience policy, bounded initial multi-member creation
and Welcome join, explicitly root-pinned participant Adds, whole-participant
Remove commits across all of that user's device leaves, versioned persistence,
and churn coverage proving ordinary unpinned Adds fail closed and evicted
members cannot use post-removal epochs. Group commit races deterministically
rebase pending participant Adds on the authenticated winner, and stale group
members recover through an isolated external commit only when the caller's
exact participant-root set and signed GroupInfo both validate. Server-side
group provisioning now atomically binds 3–100 users to exact MLS leaf/device
exact routing, shared Welcome recipients, and the initial commit.
Member-authored opaque proposals are now relayed through
bounded per-device mailboxes with TTL/all-device-ack deletion. The
native core registers a caller-pinned Delivery Service external sender,
auto-stages valid Remove proposals at non-target members, retains the proposal
at the target so it can verify the winning commit, and rejects external Add or
forged proposals at every member. Message, commit, and proposal fanout now use
one bounded group audience invariant (2–100 capable users and at most 200
active device leaves). Device tombstones generate Remove-only external
proposals and block unrelated sends/commits until the bounded reconciliation
completes. Membership gateway hints are displayed only after native MLS
authentication. Coverage includes three-user PostgreSQL transport and
20-member native churn.

### Deliverables

1. **MLS membership operations** in `filament-e2ee`:
   - Add proposal: member invites new participant, commits with Welcome
   - Remove proposal: member removes participant → cryptographic eviction
   - Update proposal: device rekey (post-compromise security)
   - External-commit recovery: client detects desync, fetches GroupInfo, re-joins via external commit
   - Membership change surfacing: "X added Y", "X removed Y" in-conversation notifications

2. **Server-side Delivery Service enhancements**:
   - Process Add/Remove/Update proposals and commits
   - Welcome message relay (opaque blob, server never parses interior)
   - External sender registration: server as MLS external sender authorized for Remove proposals only
   - Clients hard-reject any externally-proposed Add (ghost-member defense)
   - Bounded reconciliation window for membership state

3. **Audience model enforcement**:
   - Audience = MLS group membership — nothing else
   - No per-message recipient editing, no per-send role-expansion selectors, no manual device picking
   - Membership changes only via member-signed MLS proposals/commits
   - Stale/ambiguous state: client refreshes, rebases, fails closed rather than sending under uncertainty

4. **Message-adjacent features** (inside ciphertext):
   - Reactions, edits, delete-for-everyone, replies/quote previews, pins: all MLS application messages
   - Server never learns their semantics
   - Link previews: client-generated only, per-conversation opt-in, off by default
   - Read receipts and typing indicators: off by default; if shipped, inside ciphertext

5. **Tests**:
   - Membership churn: add member, verify they can decrypt; remove member, verify post-removal epochs are unreadable to them
   - Concurrent commit races: two members commit simultaneously, deterministic resolution via `409 epoch_conflict`
   - Desync self-healing: client with stale state recovers via external commit
   - External-sender Remove: server proposes remove, online clients validate and auto-commit
   - External-sender Add: server proposes add, clients hard-reject
   - Ghost-member injection: server attempts to inject member via forged proposal → signature verification fails at every client
   - Message-adjacent features: reaction, edit, delete, reply all work inside encrypted group
   - Large group stress: 20-member group, membership churn, message delivery

### Exit Criteria

- [x] Removed members fail to decrypt all post-removal epochs (cryptographic eviction verified)
- [x] Concurrent commit races resolve deterministically
- [x] Desync self-heals via external commit
- [x] External-sender Remove proposals are validated and auto-committed by clients
- [x] External-sender Add proposals are hard-rejected by clients
- [x] Ghost-member injection fails at every client
- [x] Message-adjacent features (reactions, edits, deletes, replies) work inside encrypted groups
- [x] All quality gates pass

### Integration Points for Phase 4

- MLS group operations (N-member) → Phase 4 reuses for attachment encryption
- External-commit recovery → Phase 4 reuses for history sync desync recovery
- Mailbox model → Phase 4 extends for encrypted attachment blobs

---

## Phase 4 — Attachments, History, Search

**PLAN_E2EE.md reference:** §"Rollout Phases → Phase 4", §"Attachments (E2EE conversations)", §"History, Storage, and Retention"

### Goal

Add encrypted attachments, device-to-device history sync, opt-in passphrase backup, disappearing messages, and local search — completing the E2EE text experience.

**Implemented increment (updated 2026-07-22):** the native client attachment
core now creates independent random content keys/nonces for original files and
client-generated thumbnails using the approved OpenMLS provider's
ChaCha20-Poly1305 implementation. Private filename, MIME, size, hash, kind, and
object identity are authenticated and carried only inside a strict, bounded MLS
application event. Exact ciphertext buckets, file/thumbnail caps, non-convergent
encryption, zeroized temporary buffers, key-redacted debug output, and
post-decryption padding/hash/MIME verification fail closed. The Delivery Service
now accepts only those exact ciphertext buckets through active group leaves,
stores no private descriptor fields, snapshots bounded per-device deliveries,
counts opaque bytes against the uploader's shared attachment quota, and exposes
no-store recipient downloads plus explicit verification acknowledgments.
All-device acknowledgment and bounded TTL GC hard-delete blobs and reclaim quota;
uploads are exact-idempotent and conflicting object reuse fails closed. The
native history-sync path now runs separately after QR pairing: the new
root-certified device signs a short-lived ephemeral HPKE offer, one existing
device freezes and encrypts a bounded local-history snapshot in signed ordered
pages, and the receiver atomically compare-and-inserts authenticated records
into SQLCipher. Exact duplicates are idempotent, while forged, expired,
replayed, reordered, cross-account, conflicting, or partially persisted pages
fail without advancing the receiver. The caller-supplied device transport sees
only opaque payloads; no server history or key-storage path exists. Portable
backup is opt-in and non-recoverable without its passphrase. It exports only
the root identity and bounded canonical history, never device signing keys,
MLS provider/ratchet state, mailbox outboxes, or the SQLCipher key. Fixed
Argon2id parameters (64 MiB, three passes, one lane), random salt/nonce,
ChaCha20-Poly1305 authenticated encryption, a 64 MiB blob cap, exact account
binding, and atomic idempotent/conflict-safe SQLCipher restore are covered by
adversarial tests. Native file-selection/export plumbing and enrollment UI
remain part of the final packaged-client adapter integration. Disappearing
messages now use a bounded typed duration authenticated inside every affected
MLS application envelope. Timer changes are ciphertext-only control events;
the server sees only the same duration as a routing hint and shortens the
opaque mailbox TTL without parsing semantics. Native clients atomically
persist the conversation timer, authenticated expiration deadline, MLS state,
and acknowledgment outbox; expired history is never returned and is
hard-deleted in an atomic bounded sweep. Expiration metadata survives history
sync and backup without restoring expired content. Native search rebuilds an
ephemeral Tantivy index from current authenticated local history, never
persists plaintext index files, and never contacts the server.

### Deliverables

1. **Encrypted attachment flow**:
   - Random per-file content key; AEAD aligned with group suite (ChaCha20-Poly1305)
   - No convergent encryption or cross-user deduplication (equality oracle avoidance)
   - File key + metadata (filename, MIME, size, content hash, thumbnail key) inside MLS application message
   - Server-side blob and descriptor are opaque
   - Client-generated encrypted thumbnails; no server-side thumbnailing/transcoding/unfurling
   - Blob storage follows mailbox model: padded to size buckets, deleted after all-device fetch or conversation TTL
   - Compensating controls for MIME-sniff carve-out: hard size caps, per-user quotas, padding buckets, mailbox TTL still apply server-side; content-type validation moves client-side after decryption

2. **Device-to-device history sync**:
   - New device onboarding restores history from an existing device (encrypted transfer)
   - QR pairing alone grants future messages only — history sync is separate
   - Encrypted transfer protocol between paired devices
   - No server-side plaintext at any point in the sync

3. **Opt-in passphrase backup** (Open Decision 1 → opt-in):
   - Passphrase-encrypted blob (Argon2id at aggressive parameters)
   - Covers identity keys + history snapshot
   - Clearly documented non-recoverability if passphrase lost
   - Backup enrollment controls in encryption settings panel

4. **Disappearing messages**:
   - Per-conversation timer, negotiated inside ciphertext
   - Enforced client-side (local deletion after timer)
   - Mirrored by server mailbox TTL

5. **Local search index**:
   - Client-side full-text index built from local plaintext store
   - Tantivy in desktop client (or SQLite FTS5 on mobile)
   - Encrypted at rest
   - Replaces server-side Tantivy for E2EE conversations (server-side search returns nothing for `mls_v1` conversations)

6. **Tests**:
   - New-device onboarding: device pairs via QR, syncs history from existing device, can decrypt all past messages — no server-side plaintext involved
   - Encrypted attachment: upload encrypted blob, server stores opaque, recipient decrypts, MIME/content verified client-side
   - Server inspection: encrypted files remain opaque (no plaintext content, no content-derived metadata)
   - Mailbox GC for attachments: all-device fetch triggers delete; TTL triggers delete
   - Backup: create passphrase-encrypted backup, restore on new device, verify identity keys + history
   - Disappearing messages: timer expires, client deletes locally, server mailbox TTL also expires
   - Local search: index built from decrypted local store, search returns results without server involvement

### Exit Criteria

- [x] New-device onboarding restores history without any server-side plaintext
- [x] Encrypted files remain opaque to server inspection
- [x] Mailbox GC verified for both messages and attachments
- [x] Backup create + restore verified
- [x] Disappearing messages enforced client-side and mirrored by server TTL
- [x] Local search works without server involvement for E2EE conversations
- [x] All quality gates pass

### Integration Points for Phase 5

- MLS exporter secrets → Phase 5 uses for SFrame media key derivation
- Local encrypted store → Phase 5 stores media key material
- Mailbox model → Phase 5 may reference for media key delivery

---

## Phase 5 — Voice/Video E2EE

**PLAN_E2EE.md reference:** §"Rollout Phases → Phase 5", §"Voice/Video E2EE Direction"

### Goal

Add E2EE for voice/video via SFrame keyed from MLS exporter secrets. The SFU (LiveKit) forwards opaque encrypted frames and cannot decrypt media.

**Implemented increment (updated 2026-07-22):** the native MLS core now
exports a 32-byte media key-schedule input under a Filament-specific label and
a versioned group/epoch context. The value is zeroized on drop, redacted from
debug output, and unavailable through its public API, leaving only group and
epoch metadata visible outside the future in-crate SFrame adapter. Export is
blocked for inactive/evicted devices; staged commits retain the old media epoch
until Delivery Service acceptance, while accepted membership and self-update
commits deterministically rotate peer-matching exporter secrets. A secret-free,
bounded periodic scheduler stages the existing acceptance-gated MLS
self-update path and fails closed on pending commits or timestamp overflow. An
optional `livekit-media` bridge installs the exporter directly into LiveKit's
native libwebrtc AES-GCM frame-cryptor provider. The provider stays opaque,
uses HKDF, and rotates only for the exact next authenticated MLS epoch of the
same group. Native cryptor tests cover peer decryption, ciphertext-only relay,
wrong-key rejection, and post-rotation exclusion. Calls remain disabled until
the platform verification matrix and desktop packaging blockers are complete.
The bridge now owns
bounded native RTP sender/receiver bindings, enables encryption before a track
may publish or render, rejects duplicate/invalid bindings, and advances every
attached cryptor's key index only after the next authenticated MLS epoch key is
installed. It exposes no provider, cryptor, raw key, or encryption-disable API.
The bridge now connects through the reviewed LiveKit Rust SDK with GCM enabled
before room creation, validates bounded/redacted connection material and exact
room/participant bindings, disables automatic subscription, and drains native
events behind a fail-closed guard. Plaintext publications, failed cryptor
states, missing bindings, or track-cap violations close the room. Local tracks
stay disabled until the SDK-owned cryptor is verified at the accepted MLS
epoch. Remote subscriptions are serialized through a bounded native command
queue and release only bounded decoded native streams after exact
participant/SID, GCM, enabled-cryptor, and current-key-index verification;
unsolicited subscriptions close the room and timeout/drop paths unsubscribe.
An opt-in native integration test now runs three participants against the
pinned LiveKit 1.8.3 SFU. It verifies mandatory GCM publication and guarded
subscription, endpoint-only decoded audio, an accepted join-epoch rotation,
continued media for remaining endpoints, and fail-closed rejection of a client
left on the pre-removal key. The local Compose path now defers runtime variable
expansion correctly and uses a LiveKit-compliant development secret length.
Calls remain disabled pending the platform verification matrix. The production
desktop feature combination also remains blocked by the SQLCipher/OpenSSL and
libwebrtc/BoringSSL duplicate-symbol collision; each feature passes
independently, and the storage or linker security posture has not been weakened
to combine them. The original documentation-only webview spike now includes a
strict local probe that requires actual sender and receiver encoded frames in a
worker, captures bounded runtime evidence, and uses no network or capture
device. The desktop security policy selects native LiveKit GCM on every target,
forbids webview media and key material, and disables calls when the native path
is unavailable. A pinned, network-denied diagnostic WebView2 host has now
exercised both encoded-frame directions on current runtime `150.0.4078.83` and
its bounded record is enforced by desktop hardening tests. A dependency-free,
loopback-only WKWebView host has likewise exercised both directions on WebKit
`21624.1.16.11.4` under macOS 26.4.1, with capture permissions and external
navigation denied. A hardened, network-disabled WebKitGTK 6.0 host now records
Ubuntu 24.04.4 with WebKitGTK `2.52.3` and GStreamer `1.24.2` as unsupported:
that port exposes neither `RTCPeerConnection` nor encoded transforms. The
locked native LiveKit/libwebrtc feature compiles on Linux and its RTP
binding/authenticated epoch-rotation test passes there, satisfying the native
fallback requirement without introducing a non-Rust media path. The minimum
WebView2 baseline, oldest-supported macOS, other supported Linux baselines, and
final packaged clients are still pending.
Apple Silicon testing additionally found that Cargo did not propagate
libwebrtc's Objective-C category-retention argument to final binaries, causing
a codec-initialization abort despite successful compilation. A macOS-only
workspace `-ObjC` final-link flag now retains those required categories and the
native media cryptor suite passes. It does not bypass the independent
SQLCipher/OpenSSL and libwebrtc/BoringSSL collision blocker.

### Deliverables

1. **SFrame integration**:
   - SFrame media encryption over insertable streams
   - Keys derived from MLS group `exporter_secret` of the corresponding group epoch
   - Media epoch == MLS epoch
   - Rekey on participant join/leave (membership commit) and periodic update commits

2. **LiveKit opaque-forwarding path**:
   - SFU forwards encrypted frames only — cannot decrypt media
   - Existing token issuance, publish-source, and subscribe policies remain in force
   - SFrame layers content confidentiality on top of existing transport security

3. **Webview verification matrix** (from Phase 0 spike results):
   - WebView2 (Chromium): verify insertable-streams / `RTCRtpScriptTransform` support
   - WKWebView (macOS/iOS): verify support
   - WebKitGTK (Linux): verify support
   - Where a webview lacks support: native WebRTC media path in the host layer (Rust core)
   - Shipping unencrypted media is never the fallback

4. **Desktop client integration**:
   - SFrame encryption/decryption in Rust host process (not in webview)
   - Encrypted media frames cross IPC boundary as opaque data
   - Key material stays in Rust core, never enters JS heap

5. **Tests**:
   - SFU relays encrypted media only — verify SFU cannot decrypt frames
   - Decryption exclusively at endpoints — sender encrypts, receiver decrypts, SFU forwards opaque
   - Join/leave rekey: new participant joins, media rekeys, old keys don't decrypt new frames; participant leaves, remaining members rekey, leaver can't decrypt
   - Periodic update commit rekey: interval timer fires, media rekeys
   - Insertable-streams matrix: document per-platform support; exercise native fallback on any platform lacking webview support
   - Multi-participant call: 3+ participants, all encrypt/decrypt correctly, SFU forwards all

### Exit Criteria

- [x] SFU relays encrypted media only; decryption exclusively at endpoints
- [x] Join/leave rekey verified
- [x] Periodic update commit rekey verified
- [ ] Insertable-streams verification matrix complete (WebView2 / WKWebView / WebKitGTK)
- [x] Native media path exercised on any platform lacking webview support
- [x] No unencrypted media fallback exists
- [x] All quality gates pass

### Stop-and-Ask Triggers

- If webview lacks insertable-streams and the native WebRTC fallback requires a non-Rust media path → stop and ask (AGENTS.md §9: "Introducing a non-Rust SFU alternative")

### Integration Points for Phase 5.5

- Native MLS and media boundaries → Phase 5.5 wires production client hosts without exposing key material to UI code
- Per-platform media verification → Phase 5.5 enables calls only on targets that pass the packaged-client probes
- SQLCipher/OpenSSL and libwebrtc/BoringSSL collision → Phase 5.5 must resolve the link safely or ship messaging with calls disabled on the affected target

---

## Phase 5.5 — Packaged Cross-Platform Clients

**PLAN_E2EE.md reference:** §"Rollout Phases → Phase 5.5", §"Client Architecture (Packaged Clients)", §"Supply Chain and Build Integrity"

### Goal

Turn the hardened client libraries and configuration into installable,
production-wired clients. macOS, Windows, Linux, iOS and Android are all
required. Track missing toolchains, credentials or user test results
as open gates. Every platform needs a verified packaged release path.

The packaged clients bundle the SolidJS application locally, keep MLS and key
operations in the native Rust core, and treat the authenticated Filament
server as hostile input. Messaging is the minimum shippable capability. Calls
are enabled independently per platform only after the Phase 5 media path and
the final packaged artifact pass; an unsupported or blocked media path remains
disabled and never falls back to unencrypted media.

### Target Matrix

| Target | Initial requirement | Packaging baseline |
|--------|---------------------|--------------------|
| Linux | Required | Select and document supported distributions/architectures and produce at least one installable, integrity-verifiable package format |
| macOS | Required | Produce a universal or explicitly architecture-scoped `.app` package with signing/notarization configuration and local development packaging |
| Windows | Required | Produce an installable signed-package path with a pinned WebView2 support baseline |
| Android | Required | Produce signed development and release-package paths using Android Keystore-backed device custody |
| iOS | Required | Test Keychain custody and messaging in the simulator. Verify the signed arm64 app and IPA before distribution |

Minimum OS versions, CPU architectures, package formats, and support lifetime
must be selected and recorded before implementation. Missing release-signing
credentials may block publishing but must not block reproducible local package
validation; no signing secret may be committed.

### Deliverables

1. **Runtime and adapter architecture**:
   - Desktop hosts use the approved Tauri + SolidJS architecture only after the selected dependency graph passes advisory, license, and source-policy gates; do not add exceptions for the currently blocked Tauri graph
   - Android and iOS reuse the shared Rust core through a narrow typed mobile adapter; select Tauri mobile or Swift/Kotlin FFI only after a documented security and maintenance comparison
   - Review the existing seven-command desktop manifest against the production messaging flows before adding IPC; any new privileged Tauri API remains a stop-and-ask decision
   - Native session identity, credential-store access, filesystem paths, MLS state, and raw key material cannot be supplied by UI code

2. **Production backend wiring**:
   - Inject authenticated session, bounded REST/gateway transports, platform storage, MLS state, and mailbox coordination into each native host
   - Connect native WSS with bearer-header authentication to the compile-time pinned authority; never put access tokens in gateway URLs
   - Require exact user-bound `ready`, 64 KiB frame/message caps, bounded idle/handshake timeouts, and capped reconnect backoff that is interrupted by session replacement or logout
   - Treat `mls_message`, `mls_commit`, `mls_welcome`, and `mls_proposal` only as strictly decoded, coalesced wake signals for immediate durable-mailbox drains; retain periodic reconciliation for missed/offline events
   - Bound distinct pending group wakes, disconnect on overflow or hostile frames, and ignore well-formed unknown event types for forward compatibility
   - Pin server-origin policy, cap every IPC/FFI and network payload, use bounded queues/timeouts, and return typed redacted errors
   - Support login/session rotation, device enrollment, encrypted DM/group messaging, attachment handling, history restore, local search, and encryption settings without exposing key material
   - Keep plaintext and `mls_v1` paths explicitly separated; an E2EE failure cannot retry or resend through plaintext APIs

3. **Local application bundle**:
   - Build and embed versioned SolidJS assets in every package; remote scripts, remote navigation, dynamic code updates, and server-hosted application bundles are prohibited
   - Preserve strict CSP, safe-token Markdown rendering, sanitized links, and hostile-server validation on every platform webview
   - Add an offline launch test proving the UI originates exclusively from the signed local bundle

4. **Platform key custody and encrypted storage**:
   - macOS/iOS: Keychain-backed custody; Windows: Credential Manager or stronger platform-backed custody; Linux: Secret Service with a documented fail-closed unavailable state; Android: Android Keystore-backed custody
   - Use SQLCipher or an equivalently reviewed encrypted local store with private paths, bounded records/database size, secure deletion behavior, and no plaintext fallback
   - Exercise install, upgrade, logout, device removal, and uninstall/reinstall semantics without orphaning accessible secrets or silently reusing an uncertified device identity

5. **Build, package, and release plumbing**:
   - Add reproducible developer build commands and CI jobs for every required target, with pinned toolchains and lockfiles
   - Produce checksummed/SBOM-attached artifacts and configure platform signing without storing signing credentials in the repository
   - macOS notarization, Windows signing, Android app signing, and iOS signing/TestFlight distribution are release gates where applicable
   - Keep automatic updates disabled until Phase 7's signed manifest and downgrade-protection work is complete

6. **Per-platform media capability gate**:
   - Run the final packaged-client Phase 5 probes on each target rather than relying only on diagnostic hosts
   - Resolve the SQLCipher/OpenSSL and libwebrtc/BoringSSL duplicate-symbol collision without unsafe linker tricks or a storage downgrade; until resolved on a target, ship messaging with calls visibly unavailable
   - Verify capture permissions, background/lifecycle handling, device changes, and fail-closed teardown before enabling voice or video on that platform

7. **Tests and evidence**:
   - Install, launch and upgrade smoke tests on all five required targets
   - End-to-end encrypted message send/receive, offline mailbox recovery, restart persistence, attachment round-trip, device pairing/removal, and no-plaintext-fallback tests from packaged artifacts
   - Negative IPC/FFI tests proving malformed or oversized UI input cannot select paths, identities, credentials, key material, or arbitrary network destinations
   - Hostile-server tests for malformed gateway/REST data, downgrade hints, oversized payloads, remote-navigation attempts, and remote-code injection
   - Realtime tests for wrong/missing `ready`, malformed/binary/oversized frames, wake-flood coalescing/overflow, reconnect/session rotation, immediate mailbox drain, and periodic offline recovery
   - Secret-scanning, dependency audit/deny, SBOM, artifact-content, CSP/navigation, and key-isolation checks in CI

### Implemented Slice — Native Realtime Durable-Mailbox Wakeup

**Status:** Implemented on 2026-07-26 in `f2746acb`, following the
timer-only reconciliation baseline in `d07264ae`; transport lifecycle coverage
was completed in the following Phase 5.5 hardening increment.

**Problem and decision:** A 15-second receive delay is not an acceptable normal
DM path. The native Rust host therefore owns an authenticated WebSocket
listener and uses MLS gateway notifications to wake the existing durable
mailbox coordinator immediately. The gateway remains best-effort and
non-authoritative: it can be delayed, duplicated, omitted, reordered, or
malicious. REST mailbox reads, MLS authentication, atomic SQLCipher
checkpointing, and post-persistence acknowledgments remain the receive
protocol and source of truth. The 15-second full scan is retained only for
offline recovery, missed events, and reconciliation.

**Implemented architecture and limits:**

- Derive exactly `wss://<compile-time-authority>/gateway/ws` from the pinned
  HTTPS origin, disable redirects by connecting directly, and authenticate
  with a sensitive bearer header. Access tokens never enter the URL.
- Start the listener only for a valid session with initialized native E2EE
  state. Require the first accepted event to be an exact user-bound `ready`;
  session replacement, logout, host teardown, or token expiry invalidates the
  connection.
- Treat strictly decoded `mls_message`, `mls_commit`, `mls_welcome`, and
  `mls_proposal` events only as group-routing hints. A wake can select only a
  group already present in the authenticated local mailbox checkpoint; it
  cannot create a conversation, choose an identity, mutate membership, supply
  ciphertext, or bypass MLS verification. A strict `keypackage_low` event may
  select only the exact active device for bounded ordinary-package
  replenishment. A strict owner-bound `device_list_update` event may request
  only public-directory revalidation of the already active device.
- Coalesce duplicate group, owner-directory, and per-device KeyPackage work in
  one native-only queue capped at 128 distinct items. Disconnect and reconcile
  after overflow or hostile known-event payloads. Ignore only well-formed
  unknown event types for forward-compatible additive rollout.
- Cap WebSocket frames and messages at 64 KiB, reject binary/raw frames, bound
  DNS use to four resolved addresses, bound connection/TLS/handshake and
  `ready` waits to seven seconds, use one-second socket wakeups, close after 45
  seconds without activity, and cap reconnect backoff from one to 30 seconds.
- Serialize immediate drains and full reconciliation through the existing
  native MLS coordinator. Immediate work reads the exact known-group route
  from authenticated local state; the periodic scan remains 15 seconds after
  success and retains its five-minute capped failure backoff.
- Keep the existing seven-command Tauri IPC manifest unchanged. The listener,
  tokens, routing hints, mailbox coordinator, plaintext, and MLS state do not
  cross into the webview.

**Current evidence:**

- Strict decoder coverage accepts canonical MLS wakes, rejects malformed and
  oversized known events, and preserves forward compatibility for unknown
  event types.
- Queue coverage proves duplicate coalescing and fail-closed behavior at the
  shared 128-item group/directory/KeyPackage bound; connector diagnostics prove
  origin redaction.
- Directory coverage rejects cross-user and malformed hints, immediately
  disables volatile MLS capability after authenticated device removal or
  replacement, preserves encrypted state, retains active state during
  temporary network outages, and catches missed events in periodic
  reconciliation.
- KeyPackage coverage proves strict low-water decoding, exact-device
  filtering, a ten-package generation cap, atomic provider/outbox
  persistence, ordinary-only replenishment, and response-loss recovery through
  the periodic native coordinator.
- Runtime coverage rejects a `ready` event for the wrong authenticated user
  before any wake is accepted.
- Transport/runtime coverage rejects binary and oversized text frames, closes
  connections that omit `ready` or become idle, disconnects on 128-group wake
  overflow, and stops before reading after access-token expiry.
- Lifecycle coverage proves session replacement and logout interrupt an old
  listener. Reconnect scheduling starts at one second, doubles only after that
  wait, caps at 30 seconds, and resets after a clean lifecycle transition.
- A two-member MLS runtime test inserts ciphertext after initialization,
  delivers `ready` plus `mls_message`, and proves decryption, durable local
  persistence, server acknowledgment, and mailbox removal within a two-second
  bound rather than waiting for the 15-second fallback.
- A PostgreSQL-backed real-server smoke connects with bearer-header WSS
  authentication and no URL token, observes an immediate ciphertext-free wake,
  authenticates/decrypts the corresponding mailbox record with OpenMLS, then
  disconnects and recovers a second message through the durable mailbox. Both
  ciphertexts are acknowledged and deleted, no matching plaintext enters the
  ordinary message table, and a certified non-leaf device receives no MLS
  mailbox or attachment fanout.
- The Android API 36 and iOS simulator package jobs install the actual mobile
  apps, launch and restart them under a bounded observer, uninstall/reinstall,
  and require another clean launch. Android runs with verified airplane mode;
  both builds use a dead loopback HTTPS authority. The redacted evidence omits
  device identifiers, paths, and process output, and startup necessarily
  initializes the selected native mobile credential backend before any
  session or SQLCipher entry can open.
- Workspace formatting, warnings-as-errors Clippy, all workspace tests,
  `cargo audit`, and `cargo deny` passed for the implementation commit. Audit
  retained only the repository's already tracked unmaintained transitive
  warnings; no vulnerability or new license/source exception was introduced.

**Explicit boundary and follow-up work:**

- Realtime wakeup currently covers established/known MLS conversations. A
  first-contact Welcome for an unknown group has no authenticated local
  conversation route or peer-root pin and must not create state from an
  untrusted gateway hint. First-contact discovery/initiation remains behind
  the planned privileged-surface and identity-binding review.
- Promote the real-server/native-core smoke into an installed-package test that
  drives the production Reqwest/Tungstenite host boundary and local UI on each
  supported desktop target. The current integration fixture does not claim
  packaged-artifact or platform-credential evidence.
- Reuse the native listener and coordinator on Android and iOS. Keep gateway
  and mailbox processing in native code.
- Extend the installed mobile smoke with authenticated credential persistence
  and logout assertions. Use the Android emulator and iOS simulator for
  these flows. A successful launch alone cannot establish key custody
  or packaged messaging behavior.

### Exit Criteria

- [ ] Linux package installs, launches offline from bundled assets, and passes the packaged E2EE messaging smoke suite
- [ ] macOS package installs, launches offline from bundled assets, and passes the packaged E2EE messaging smoke suite
- [ ] Windows package installs, launches offline from bundled assets, and passes the packaged E2EE messaging smoke suite
- [ ] Android package installs, launches offline from bundled assets, and passes the packaged E2EE messaging smoke suite
- [ ] iOS app installs, launches offline from bundled assets and passes the packaged E2EE messaging smoke suite in the simulator or on a device
- [ ] The same candidate passes CI and user testing across all five platforms
- [ ] Production session, network, MLS, encrypted-store, mailbox, and settings backends are wired without exposing key material to UI code
- [ ] Every shipping target uses platform-backed key custody and has no plaintext storage, messaging, or media fallback
- [ ] Remote application code/navigation is blocked and offline bundled-asset launch is verified on every target
- [ ] Required artifact, dependency, signing-configuration, and platform security gates pass
- [ ] Calls are enabled only for platforms whose final packaged-client media probes pass; disabled targets present a typed unavailable state
- [ ] All quality gates pass

### Stop-and-Ask Triggers

- Adding or expanding a privileged Tauri command/API → stop and ask (AGENTS.md §9)
- Adding a new cryptography dependency, changing the encrypted-store construction, or replacing platform key custody → stop and ask
- Any packaging workaround that relaxes advisory/license gates, CSP/navigation policy, sandboxing, code-signing integrity, payload limits, or plaintext-fallback policy → stop and ask
- A mobile approach that requires `unsafe` Rust or a non-Rust media/SFU alternative → stop and ask (AGENTS.md §9)
- Removing any required target from the matrix → stop and ask with concrete evidence

### Integration Points for Phase 6

- Packaged E2EE messaging clients → Phase 6 can enforce capability gating against real supported devices
- Shared native-core adapters → Phase 6 exposes authenticated encrypted-channel membership state consistently across targets
- Per-platform media gates → Phase 6 enables encrypted-channel calls only where packaged Phase 5 verification passed

---

## Phase 6 — Guild Encrypted Channels

**PLAN_E2EE.md reference:** §"Rollout Phases → Phase 6", §"Conversation Types and Crypto Modes" (guild channels), §"Audience Model" (guild reconciliation)

### Goal

Bind each encrypted channel to authenticated read policy and a distinct MLS
group. Verify authority in the native client before protected operations.
Follow [6A–6G](PLAN_E2EE_HOSTILE_SERVER.md) before large-group optimization.

### Phase 6A — Local permission fixtures

The [evaluator](../crates/filament-core/src/encrypted_channel.rs) compiles
only in core tests. It assumes a complete authenticated guild snapshot.
It combines base grants, applies everyone, role and member overrides in
order, and gives a deny priority over a conflicting allow among roles, as
in the server and v26 SQL. It checks delegation against the actor's prior
rank and permissions, including channel grants unlocked by a new role.

The [tests](../crates/filament-core/src/encrypted_channel/tests.rs) distinguish
eligible devices awaiting approval from explicitly admitted devices awaiting
an Add. Only authorized leaves already present count toward the two-user
minimum and required moderator membership. Pending roster changes block sends
in the affected channel. Conflicting requirements never cancel an eviction.
Fixtures cover up to 64 channels and 100 members with the existing per-group,
device, role and override limits. These bounds apply only to local tests.

The server-led path below still uses `CreateMessage` for its audience.
No endpoint, gateway event, permission mask, DM rule or client capability
changed. Authentication of the snapshot and enforcement in MLS remain
work for 6C–6F.

**Local verification on 2026-12-16.** The locked workspace run passed 923
tests and ignored three benchmark snapshots. Both PostgreSQL E2EE suites ran
against an isolated PostgreSQL 16 instance. Formatting, Clippy, `cargo vet`,
web gateway and permission fixtures, and package policy tests passed.
`cargo audit` reported 41 vulnerabilities in the unchanged lockfile and
`cargo deny` failed its advisory check. The security gate remains open.
This run provides no installed-package or downgrade evidence for any target.

### Phase 6B — Trust decisions and candidate thresholds

[ADR 0003](../docs/adr/0003-e2ee-roots-of-trust.md) records the approved
five-platform scope. The December 17 amendment requires CI and user testing.
Peer attestation remains a separate per-platform assessment.
The candidate design uses three of four independent witnesses and permits
owner recovery with two of three preauthorized trustees and separate
successor acceptance. The [implementation gates](../docs/adr/0003-e2ee-roots-of-trust.md#review-and-implementation-gates)
remain open.

Twelve [test-only examples](../crates/filament-core/src/encrypted_channel/tests/trust.rs)
cover freshness, device admission, [quorum responses](../crates/filament-core/src/encrypted_channel/tests/trust/witnesses.rs)
and [recovery approval sets](../crates/filament-core/src/encrypted_channel/tests/trust/recovery.rs).
Run `cargo test --locked -p filament-core encrypted_channel::tests::trust`.
The controlled clock trace exercises 2, 20 and 200 devices during a
partition. It models verified inputs. Consensus, cryptographic verification,
installed performance and network behavior still require separate evidence.

**Local verification on 2026-12-16.** The locked workspace run passed 935
tests with three benchmark snapshots ignored. Both PostgreSQL E2EE suites
ran on an isolated PostgreSQL 16 instance. Formatting, Clippy, cargo vet,
gateway manifest parity and 32 selected web and package policy tests passed.
The audit and deny reports matched 6A exactly. The unchanged lockfile still
has 41 reported vulnerabilities and the advisory gate remains open. This
run provides no installed-device, attestation or downgrade evidence.

### Phase 6C — Installed package comparisons and device continuity

The [probe matrix](PLAN_E2EE_HOSTILE_SERVER.md#6c--verify-executable-code-and-device-state)
describes the checks for each platform and the user testing still required.
On 2026-12-16 an Apple-silicon debug build launched from a read-only DMG.
Its app tree matched the build before and after eight seconds with zero
observed network sockets. The probe rejected a changed resource before
launch. Strict `codesign` verification rejected the original linker-signed
development bundle. On a disposable copy with an ad hoc resource seal,
strict verification passed before modification and rejected the changed
resource. Neither copy qualifies for protected guilds.

The [native binding record](../apps/filament-client-desktop/src-tauri/src/device_registry.rs)
distinguishes retryable enrollment from confirmed devices and retains a
rotation floor separately from SQLCipher. The host rechecks the exact
certificate, binding and root chain before sync, key replenishment and
new rotations. No new wire object, crypto dependency or privileged command
was introduced. Signed device histories, release trust anchors, user
testing and independent freshness remain open.

**Local verification on 2026-12-16.** The locked workspace run passed 944
tests and ignored three benchmarks. Both PostgreSQL E2EE suites ran on an
isolated PostgreSQL 16 instance. All 22 package tests and 15 selected web
tests passed, along with formatting, Clippy, gateway manifest parity and
`cargo vet`. The unchanged lockfile still reports 41 vulnerabilities.
`cargo deny` passed bans, licenses and sources and failed advisories.

#### Device continuity and rotation recovery · 2026-12-17

The native registry now pins the exact certified device before publication
and the replacement before rotation. Version 3 fits all 16 full fingerprints
inside the original 2 KiB budget. It retains legacy rotation floors. An
older client fails closed on the upgraded record.

The [rotation transaction](../crates/filament-e2ee/src/persistence.rs)
consumes the exact pending record together with replacement of the root,
MLS provider, sequence and upload outbox. Tests cover failed registry writes,
a lost server reply, substitution of another valid candidate and a crash
after SQL commit. The host validates each queued KeyPackage against the
active signer and its unused private bundle. The [remaining risks](../docs/THREAT_MODEL.md#phase-6c-evidence-and-residual-risks)
include rollback of both stores and hidden roster changes.

**Local verification on 2026-12-17.** The locked workspace run passed 951
tests with three ignored benchmarks, including successful PostgreSQL 16
integration tests. A final rerun of both affected crates passed 266 tests,
including one additional first-publication recovery case. All 22 package
tests and 15 selected web tests passed. Formatting, Clippy and `cargo vet`
passed. The unchanged lockfile still reports 41 vulnerabilities. The
advisory gates failed while bans, licenses and sources passed.

The rebuilt Apple silicon debug app matched its read-only mounted copy
before and after an eight-second launch. The probe saw no network sockets
and rejected a modified resource. Strict `codesign` rejected the unsealed
debug build. A disposable ad hoc seal passed before modification and failed
afterward. These observations qualify no release or platform.

#### Five-platform CI · 2026-12-17

[PR #4](https://github.com/poisson-fish/filament/pull/4) merged as `a9333437`
with the same source tree as `699bd03d`. All six package jobs passed in
[one CI run](https://github.com/poisson-fish/filament/actions/runs/50121235270).
Both macOS architectures launched from a mounted disk image. Windows
Server ran the installed MSI and Ubuntu ran the Debian package and AppImage.
The iOS simulator and Android API 36 emulator passed installation, launch,
restart and reinstall. Android CI also checked the arm64 APK and app bundle.

The [security audits](https://github.com/poisson-fish/filament/actions/runs/50121235285)
reported 41 Rust and 9 web vulnerabilities, including 2 critical web findings.
[Dependency review](https://github.com/poisson-fish/filament/actions/runs/50121235376)
failed and CodeFactor reported three minor issues. User testing, including
Windows 11 and authenticated restart and logout on both mobile platforms,
remains pending. Keep protected guilds disabled until the
[remaining Phase 6C checks](PLAN_E2EE_HOSTILE_SERVER.md#remaining-implementation-and-qualification)
and subsequent authorization and freshness work pass.

### Implemented Increments — Confidentiality Boundary and Atomic Bootstrap

The first Phase 6 increment establishes the mode boundary without exposing a
half-provisioned encrypted channel:

- `ChannelType` is a strict domain enum serialized as `plaintext` or
  `encrypted`; it is separate from the text/voice presentation kind.
- Migration v22 backfills existing channels to plaintext, constrains the
  stored representation, rejects later mode changes, and installs database
  triggers that forbid ordinary `messages` or `attachments` rows for an
  encrypted or cross-guild channel.
- Channel list/create responses and `channel_create` gateway events carry the
  mode. Omitted create input remains plaintext for compatibility. Requesting
  encrypted creation through ordinary CRUD returns
  `encrypted_channel_policy_disabled` until explicitly enabled, then
  `e2ee_channel_provisioning_required`; the future endpoint must atomically bind
  channel metadata and the initial authenticated MLS state.
- Ordinary message creation/history/edit/delete/reaction, attachment upload,
  unencrypted LiveKit token issuance, and channel-scoped server search fail
  closed with `encrypted_channel_requires_e2ee`. The browser-only client
  preserves the field in its bounded cache but never selects an encrypted
  channel or routes it into plaintext messaging/media controls.
- `EncryptedChannelPolicy` is a strict workspace setting with the three
  planned values. Migration v23 defaults every workspace to `disabled`,
  bounds the stored representation, and forbids policy transitions once an
  encrypted channel exists until membership reconciliation can be atomic.
  Guild create/list/update responses and `workspace_update` events carry the
  policy. The ordinary encrypted-channel request distinguishes a disabled
  policy from the dedicated atomic provisioning path.
- `POST /guilds/{guild_id}/e2ee/channels` atomically binds the client-generated
  channel, conversation, group, initial commit, shared Welcome recipients,
  GroupInfo, and exact leaf routing. The v24 binding is immutable and repeats
  the encrypted-mode, enabled-policy, exact-audience, and per-member-leaf
  checks at the database boundary.
- The initial safe audience is the exact effective posting authorization,
  bounded to 2–100 users by the already-tested group core. Up to 164 unique
  role/member permission overwrites commit atomically with the channel before
  that audience is evaluated. Membership and role tables are frozen during
  provisioning; every included member needs one active certified routed
  device. Exact retries return the original result, while altered IDs,
  metadata, audience, overrides, or bootstrap blobs conflict.
- Kick and ban queue the existing pinned-Delivery-Service external Remove
  proposal for every target leaf in the workspace's encrypted channels in the
  same transaction as structural membership removal. The existing bounded
  reconciliation deadline blocks encrypted sends until a member-authored
  commit applies the removal.
- Migration v25 rejects direct member deletion without the exact pending signed
  reconciliation. Its temporary member-insert guard is superseded by v28:
  REST and public-directory workspace joins can proceed, but add no encrypted
  conversation member or leaf and receive no ciphertext.
- Migration v26 defines the exact layered encrypted-channel posting
  authorization check and deferred guards for role, assignment, and channel
  override mutations. Every Postgres mutation path queues a signed external
  Remove for each newly unauthorized leaf in the same transaction, with a
  fail-closed 1,000-leaf mutation cap; direct SQL permission loss without those
  proposals is rejected.
- Member-authored Add commits for a channel-backed group require the
  authenticated committer and target to have effective posting authorization,
  and the recipient-bound Welcome must target the new user's exact active
  certified device. This restores a previously evicted member or admits a new
  structural workspace member only after the normal server-acceptance boundary.
- Migration v27 rejects direct unauthorized, tombstoned, or cross-user leaf
  insertion. It also validates the initial leaves staged before the immutable
  channel/group mapping is inserted, closing the database-ordering gap during
  atomic provisioning.
- Migration v28 permits structural workspace joins without changing encrypted
  conversation membership or leaf routing. The database continues to require
  exact signed Remove reconciliation for structural departures.
- Migration v29 enforces `require_moderator_membership` across hierarchical and
  legacy role mutations, channel overrides, and MLS leaf changes. A newly
  joined member must complete the ordinary authenticated MLS Add before
  promotion to the system moderator role. While the role remains assigned,
  permission changes cannot make the moderator ineligible and commits cannot
  remove the user's final channel leaf.
- The provisioning request can carry at most 164 unique role/member permission
  overwrites. They commit with the channel before authorization is evaluated,
  and the committer plus invitees must equal the exact 2–100-user effective
  `CreateMessage` audience. Migration v30 independently rejects both omitted
  authorized members and injected unauthorized members; invalid targets,
  uncertified devices, and moderator exclusions fail closed without partial
  state.
- Migration v31 replaces the temporary blanket workspace-policy freeze with a
  database-enforced transition state machine. Relaxing
  `require_moderator_membership` to `unrestricted` preserves the current MLS
  audience. Tightening succeeds only after every moderator is both authorized
  and visibly present in every encrypted channel. `disabled` remains forbidden
  while immutable encrypted channels exist, and direct SQL bypasses fail with
  the same typed reconciliation boundary.
- Migration v32 gives a bounded 30-second background monitor a deadline-first
  partial index. The monitor samples the oldest 1,000 incomplete policy
  evictions, exports pending/overdue/oldest-age/saturation gauges, and emits
  change-sensitive structured warnings after a deadline. It never unblocks
  encrypted sends or treats the deadline as permission to bypass the
  authenticated member-authored Remove commit.
- The native durable-mailbox coordinator binds the advertised reconciliation
  deadline to the MLS-authenticated external Remove target and persists it
  atomically with the checkpoint and retry outboxes. Pending and overdue are
  typed restart-safe states;
  both block sends, and completion requires either exact server acceptance of
  the locally staged commit or durable authentication of the matching peer
  Remove commit. The targeted-device regression proves post-removal sends fail
  with an inactive MLS state.
- The existing audited settings command now carries a strict, bounded,
  identity-redacted warning for each authenticated policy reconciliation. The
  bundled UI distinguishes pending from overdue deadlines and explains that
  encrypted sends remain blocked. It receives only the canonical group ID,
  deadline, and closed state; target identities, proposal details, and all key
  material remain native-only. Removal targets skip duplicate proposal reads
  while pending but continue draining authenticated commits until eviction.
- Remove commit fanout includes the exact pre-removal target devices in
  addition to the bounded post-commit audience. After server membership
  deletion, an active owned target may read and acknowledge only its
  snapshotted unexpired eviction commit; message access and later commit
  delivery remain denied. A PostgreSQL/OpenMLS integration regression covers
  real encrypted-channel provisioning, role-loss proposal authentication,
  durable member commit, target acknowledgment, next-epoch routing exclusion,
  and local post-eviction decryption denial.

This increment intentionally does not claim the 5,000-leaf target or
large-group readiness.

### Deliverables

1. **Encrypted channel type**:
   - `channel_type = plaintext | encrypted`, set at channel creation, permission-gated
   - Entire channel is one mode — no per-message crypto toggles, no mixed channels
   - `encrypted_channel_policy = disabled | require_moderator_membership | unrestricted` (per workspace, optionally per category)
   - Default guild behavior remains plaintext for full moderation/search viability
   - Retain the current limits of 100 users and 200 leaves. Larger benchmarks confer no permission to raise them.

2. **Authorization-to-membership reconciliation**:
   - Require verified admission of each certified device and an authenticated read grant.
   - Evict all affected leaves on read loss. Enforce write loss at recipients without evicting readers.
   - Verify proposer, authorizer, committer, resulting roster and applicable policy independently on each client.
   - Keep server-side checks, transactional guards and deadline monitoring. Suspend protected sends on unresolved eviction or expired freshness.

3. **Large-group performance**:
   - Tree operations benchmarked at 10³–10⁴ leaves
   - OpenMLS ratchet tree efficiency verified
   - Commit processing latency within target budget at scale
   - Memory usage bounded at scale

4. **Moderation in encrypted channels** (§"Moderation, Abuse, and Reporting"):
   - Retain server limits and routing restrictions. Authenticate guild policy, role hierarchy and channel permissions on clients.
   - Require cryptographic eviction for a kick, ban or loss of read permission.
   - Layer 3 (content): moderators who are members see plaintext; `require_moderator_membership` makes this a channel invariant
   - A server Remove proposal requires independent evidence of authorization before any member stages a commit.
   - Block known pending removals immediately. Test withheld proposals against the independent freshness deadline.

5. **Capability gating for guild channels**:
   - Encrypted channel requires every participant to have at least one MLS-capable device
   - Web-only participants block creation/join with typed capability error
   - Encrypted channels fail closed on unsupported clients

6. **Tests**:
   - Test cryptographic exclusion using retained pre-eviction state and all later ciphertext. Test write-only restrictions separately.
   - Performance: tree operations at 1k and 5k leaves, commit latency within budget
   - Capability gating: web-only user blocked from joining encrypted channel with typed error
   - Moderation: moderator member can read; non-member moderator cannot read (if `require_moderator_membership`)
   - Reject server-only removals and external Adds. Require the exact authorized delta on every commit path.
   - Reconciliation: permission change triggers proposal within bounded window
   - Fail-closed: unsupported client attempts to access encrypted channel → typed error, no plaintext fallback

### Exit Criteria

- [x] Role-loss eviction tests pass within the reconciliation window
- [ ] Performance budget met at target channel size (1k–5k leaves)
- [ ] Encrypted channels fail closed on unsupported clients
- [ ] Verified read, write and moderation rules apply to bootstrap, admission, ordinary commits and recovery
- [ ] Unilateral server changes fail closed, including removals without independent authority
- [ ] Retained-state eviction, multi-device reconciliation and withheld-revocation tests pass
- [ ] Reconciliation window enforced and tested
- [ ] All quality gates pass

### Stop-and-Ask Triggers

- If performance requirements demand relaxing limits or increasing body size caps → stop and ask (AGENTS.md §9: "Relaxing limits/timeouts/rate limits")

### Integration Points for Phase 7

- Full E2EE feature set → Phase 7 fuzzes and load-tests all of it
- Performance benchmarks → Phase 7 stress-tests at and beyond targets

---

## Phase 7 — Hardening and GA

**PLAN_E2EE.md reference:** §"Rollout Phases → Phase 7", §"Security Controls and Limits", §"Supply Chain and Build Integrity"

### Goal

Fuzz the MLS ingestion paths, load-test commit storms and KeyPackage exhaustion, run adversarial review of QR pairing, finalize UX/docs/trust disclosures, and prepare for external security review.

### Deliverables

1. **Fuzzing targets**:
   - MLS envelope parsing (malformed `PrivateMessage`, commits, Welcomes, proposals)
   - Commit/state handling (malformed GroupInfo, ratchet tree corruption)
   - Device certificate verification (forged signatures, malformed certificates)
   - KeyPackage parsing (malformed init keys, invalid suite IDs)
   - Fuzz targets in `crates/filament-e2ee/fuzz/` using `cargo fuzz`

2. **Load tests**:
   - Commit-storm: many concurrent commits against a single group, verify backpressure and `epoch_conflict` determinism
   - KeyPackage-exhaustion: flood claims against a device's pool, verify rate limiting and pool depletion handling
   - Large-group churn: rapid add/remove cycles at 1k+ leaves, verify no state corruption
   - Mailbox GC under load: high message volume, verify GC keeps up

3. **Adversarial review of QR pairing protocol**:
   - Man-in-the-middle attack vectors
   - Malicious or coerced pairing attempts
   - Key exfiltration during pairing transfer
   - Document and fix any findings

4. **UX finalization**:
   - Key-change interstitials (blocking for previously verified contacts)
   - Capability errors (typed, actionable messages)
   - Disappearing-message enforcement UX
   - Safety-number/QR verification flow polish
   - "Messages may be missing" indicator UX

5. **Trust disclosures and documentation**:
   - In-app trust disclosure: TOFU for first contact, residual risks documented
   - `docs/CLIENT_SECURITY.md` E2EE section: IPC boundary, key isolation, webview trust model
   - Operational runbooks: KeyPackage pool monitoring, mailbox GC monitoring, commit-storm response
   - `docs/DEPLOY.md` E2EE section: encrypted conversation configuration, mailbox TTL settings, backup policy

6. **Supply chain hardening**:
   - `cargo vet` fully configured for OpenMLS and all E2EE dependencies
   - Pinned and hash-locked dependencies verified
   - External audit status review documented
   - Signed update manifests with downgrade protection (design + implementation for desktop updater)
   - Reproducible build documentation

7. **Tests**:
   - Fuzz targets run for minimum duration without panics
   - Load tests meet performance budgets (commit-storm backpressure, KeyPackage exhaustion handling, large-group churn)
   - Adversarial QR pairing tests: MITM detected, coerced pairing fails safely
   - All existing E2EE tests still pass (regression)

### Exit Criteria

- [ ] Installed client integrity, authenticated governance, freshness and migration gates pass for each shipping target
- [ ] Call-specific gates pass or protected calls remain unavailable on that target
- [ ] External security review signoff
- [ ] Operational runbooks complete
- [ ] Fuzz targets run clean for minimum duration
- [ ] Load tests meet performance budgets
- [ ] Adversarial QR pairing review complete with fixes for any findings
- [ ] Trust disclosures shipped in-app and in docs
- [ ] All quality gates pass

### Stop-and-Ask Triggers

- Any fuzzing finding that reveals a fundamental protocol or design flaw → stop and ask
- External security review findings that require design changes → stop and ask

### Integration Points for Phase 8

- Hardened E2EE implementation → Phase 8 adds key transparency on top
- Supply chain vetting → Phase 8 extends for KT log infrastructure
- Operational runbooks → Phase 8 adds KT monitoring

---

## Phase 8 — Key Transparency and PQ

**PLAN_E2EE.md reference:** §"Rollout Phases → Phase 8", §"Key Transparency (roadmap)", §"Cryptographic parameters" (PQ)

### Goal

Add an append-only, auditable key transparency log with inclusion and consistency proofs, and adopt a hybrid post-quantum ciphersuite (X25519+ML-KEM) once standardized and vetted.

### Deliverables

1. **Key transparency log**:
   - Append-only, auditable log of the key directory (root keys, device certificates)
   - Inclusion proofs: client can verify their key is in the log
   - Consistency proofs: client can verify the log has only grown (no tampering with history)
   - Client-side auditing: verify inclusion + consistency on every directory lookup
   - Out-of-band checkpoint distribution (e.g., signed checkpoints published via multiple channels)
   - Open Decision 8: KT construction (CT-style static log vs. VRF-based CONIKS-style directory) — lock design in this phase

2. **Equivocation detection**:
   - Server serves different key sets to different users → inconsistency proofs reveal it
   - Server suppresses a rotation → missing entry detected by consistency check
   - Converts "server can lie silently" into "server can lie once and get caught"

3. **Hybrid post-quantum ciphersuite**:
   - Adopt X25519+ML-KEM via HPKE (X-Wing-style) once standardized and vetted
   - Ciphersuite agility in wire formats and stored state (designed in Phase 0)
   - Suite migration: exercise on fixture groups (create with 0x0003, migrate to hybrid)
   - PQ rekeying (Level 3) as fast-follow after initial PQ key establishment (Level 2)

4. **Tests**:
   - Equivocation detection: server serves different keys to two clients, inconsistency proof reveals it
   - Inclusion proof: client verifies their key is in the log
   - Consistency proof: client verifies log growth is append-only
   - Checkpoint verification: out-of-band checkpoint matches log head
   - Suite migration: fixture group created with 0x0003, migrated to hybrid PQ suite, all messages decrypt
   - PQ rekey: periodic PQ rekey on fixture group, forward secrecy maintained

### Exit Criteria

- [ ] Equivocation detection demonstrated in tests
- [ ] Inclusion and consistency proofs verified
- [ ] Suite migration exercised on fixture groups (0x0003 → hybrid PQ)
- [ ] All quality gates pass

### Stop-and-Ask Triggers

- Adding a new cryptography dependency for ML-KEM / PQ → stop and ask (AGENTS.md §9)
- Changing protocol event compatibility for KT proofs → stop and ask (AGENTS.md §9)

---

## Dependency Chain

```
Phase 0 (Design Lock)
  └→ Phase 1 (Identity, Devices, KeyPackages)
       └→ Phase 2 (1:1 DM E2EE)
            └→ Phase 3 (Group DM E2EE)
                 └→ Phase 4 (Attachments, History, Search)
                      └→ Phase 5 (Voice/Video E2EE)
                           └→ Phase 5.5 (Packaged Cross-Platform Clients)
                                └→ Phase 6 (Guild Encrypted Channels)
                                     └→ Phase 7 (Hardening and GA)
                                          └→ Phase 8 (Key Transparency and PQ)
```

The diagram records the original sequence. The maintainer deferred device-only
Phase 5.5 evidence while Phase 6 development proceeds. The [release gates](PLAN_E2EE_HOSTILE_SERVER.md#6g--gate-calls-migration-and-release)
still apply. Bring forward independent directory verification before automatic
identity discovery. Keep later transparency work and PQ migration in Phase 8.

---

## Cross-Cutting Concerns

### New Crates

| Crate | Phase | Purpose |
|-------|-------|---------|
| `crates/filament-e2ee` | 1 | OpenMLS integration, MLS group operations, key management, device certificates |
| `spikes/e2ee-mls-roundtrip` | 0 | Throwaway spike for OpenMLS API validation |
| `spikes/e2ee-webview-check` | 0 | Throwaway spike for insertable-streams verification |

### Database Migrations

| Migration | Phase | Tables |
|-----------|-------|--------|
| `v12_e2ee_identity` + `v12_e2ee_root_rotation` | 1 | identity roots/rotations, device certificates, KeyPackages, public audit log |
| `v13_e2ee_messages` | 2 | `e2ee_messages`, `e2ee_message_acks`, `e2ee_groups` |
| `v14_e2ee_mailbox` | 2 | pending per-device message deliveries |
| `v15_e2ee_conversation_provisioning` | 2 | canonical encrypted DM pairs and downgrade prevention |
| `v16_e2ee_commit_mailbox` | 2 | recipient-bound Welcomes and pending per-device commit deliveries |
| `v19_e2ee_attachment_mailbox` | 4 | `e2ee_attachment_blobs`, `e2ee_attachment_deliveries` |
| `v22_e2ee_channel_mode` | 6 | immutable channel mode and plaintext-storage barriers |
| `v23_e2ee_channel_policy` | 6 | fail-closed workspace encrypted-channel policy |
| `v24_e2ee_channel_groups`–`v28_e2ee_channel_workspace_joins` | 6 | encrypted channel binding, membership reconciliation, permission guards, and structural workspace joins |
| future KT migration (number TBD) | 8 | `e2ee_kt_entries`, `e2ee_kt_checkpoints` |

### Gateway Events (new)

| Event type | Phase | Scope |
|------------|-------|-------|
| `mls_message` | 2 | channel |
| `mls_commit` | 2 | channel |
| `mls_welcome` | 2 | channel |
| `mls_proposal` | 2 | channel |
| `device_list_update` | 1 | user |
| `keypackage_low` | 1 | user |

### REST Endpoints (new)

| Endpoint | Phase |
|----------|-------|
| `PUT /e2ee/devices/{device_id}` | 1 |
| `GET /e2ee/users/{user_id}/devices` | 1 |
| `POST /e2ee/keypackages` | 1 |
| `POST /e2ee/keypackages/claim` | 1 |
| `GET /e2ee/groups/{group_id}/info` | 2 |
| `GET /e2ee/groups/{group_id}/commits` | 2 |
| `POST /e2ee/groups/{group_id}/commits` | 2 |
| `POST /e2ee/groups/{group_id}/commits/ack` | 2 |
| `POST /e2ee/groups/{group_id}/messages` | 2 |
| `PUT /e2ee/groups/{group_id}/attachments/{attachment_id}` | 4 |
| `GET /e2ee/groups/{group_id}/attachments/{attachment_id}` | 4 |
| `POST /e2ee/groups/{group_id}/attachments/ack` | 4 |

### Desktop Client (Tauri) Changes

| Change | Phase |
|--------|-------|
| E2EE IPC surface (commands + ciphertext in, plaintext + verified state out) | 1 |
| Encryption settings panel | 1 |
| Key isolation boundary (MLS in Rust core, never in JS heap) | 1 |
| Bundled assets enforcement (no remote-loaded UI) | 1 |
| Local encrypted store (SQLCipher) | 1 (foundation), 4 (full) |
| SFrame media encryption in Rust host | 5 |
| Production desktop/mobile adapters and installable packages | 5.5 |
| Platform keystore integration and packaged-client security probes | 5.5 |
| Signed update manifests with downgrade protection | 7 |

### AGENTS.md Stop-and-Ask Triggers by Phase

| Trigger | Phases |
|---------|--------|
| Adding new cryptography dependency | 0, 8 |
| Changing protocol event compatibility | 0, 2, 8 |
| Introducing non-Rust SFU alternative | 5 |
| Adding or expanding privileged client APIs | 5.5 |
| Relaxing packaged-client security or dropping a required target | 5.5 |
| Relaxing limits/timeouts/rate limits | 6 |
| Adding new privileged Tauri APIs | 1 |
| Adding `unsafe` Rust | any |

---

## Subagent Dispatch Template

When dispatching a phase subagent, use this structure:

```
Goal: <phase goal from above>

Context:
- You are implementing Phase <N> of the Filament E2EE implementation plan.
- The full design specification is in plans/PLAN_E2EE.md, section "<section name>".
- Project guidelines are in AGENTS.md — read it before starting.
- Security contracts are in docs/SECURITY.md §"End-to-End Encryption (MLS) Baseline".
- Threat model is in docs/THREAT_MODEL.md §"E2EE Threats".
- Previous phases are committed on this branch; read their code for integration patterns.
- <phase-specific integration points from above>

Deliverables:
<copy the deliverables list from the phase section>

Exit criteria:
<copy the exit criteria checklist from the phase section>

Stop-and-ask triggers:
<copy the stop-and-ask triggers from the phase section>

Quality gate (must pass before commit):
cargo fmt --all
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-targets
cargo audit
cargo deny check --config cargo-deny.toml

Commit with: feat(e2ee): phase <N> — <short description>
```
