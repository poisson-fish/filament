# Filament Security Baseline

## Boundary Limits
- HTTP JSON body default cap: `1 MiB`.
- WebSocket frame cap: `64 KiB`.
- WebSocket decoded event cap: `64 KiB`.
- Baseline REST rate limit: `600 requests/minute/client IP` (override with `FILAMENT_RATE_LIMIT_REQUESTS_PER_MINUTE`).
- Auth-route cap (`register/login/refresh`): `60 requests/minute/route+client IP` (override with `FILAMENT_AUTH_ROUTE_REQUESTS_PER_MINUTE`).
- Gateway ingress cap: `60 events/10s/connection` (overrides: `FILAMENT_GATEWAY_INGRESS_EVENTS_PER_WINDOW`, `FILAMENT_GATEWAY_INGRESS_WINDOW_SECS`).
- Media token issuance cap: `60 requests/minute/user+channel+client IP` (override with `FILAMENT_MEDIA_TOKEN_REQUESTS_PER_MINUTE`).
- Media publish churn cap: `24 requests/minute/user+channel+client IP` (override with `FILAMENT_MEDIA_PUBLISH_REQUESTS_PER_MINUTE`).
- Directory join caps: `60 requests/minute/client IP` and `30 requests/minute/authenticated user` (overrides: `FILAMENT_DIRECTORY_JOIN_REQUESTS_PER_MINUTE_PER_IP`, `FILAMENT_DIRECTORY_JOIN_REQUESTS_PER_MINUTE_PER_USER`).

## Timeouts
- Default request timeout: `10 seconds`.
- Idle/read/write gateway timeouts are mandatory in gateway implementation phases.

## Logging and Correlation
- Structured JSON logs are required.
- Every request includes an `x-request-id` correlation identifier.
- Security-sensitive events (auth, refresh, moderation, rate-limit violations) must be auditable.
- Key material of any kind (transport, session, or E2EE) must never appear in logs, traces, telemetry, or crash dumps.

## Identity and IDs
- Project-wide identity format is ULID.
- UUID fallback is not used for domain IDs.

## Key Management Policy (PASETO)
Scope: this section governs transport/session token keys. E2EE identity and MLS key management is specified in the End-to-End Encryption baseline below.

- Access token keys are versioned with `kid`.
- Rotation cadence: every `90 days` or sooner after incident indicators.
- Emergency revocation: remove compromised `kid`, reject tokens signed with revoked keys, force refresh/token re-auth.
- Maintain an active key set containing current + previous key during controlled rotation windows.

## Refresh Token Policy
- Refresh tokens are opaque, high-entropy, and stored hashed in Postgres.
- Rotation is required on every refresh.
- Replay detection is mandatory: if an old refresh token is replayed, revoke the session family.

## Persistence Cutover Policy
- Production runtime requires `FILAMENT_DATABASE_URL`; in-memory persistence is not permitted for deployed server processes.
- In-memory persistence remains test-only for hermetic unit/integration coverage where Postgres is intentionally unavailable.

## Upload and Content Safety
- Never trust client-provided `Content-Type`; MIME sniff with `infer`.
- Enforce hard upload caps and streaming writes.
- Enforce configurable per-user attachment storage quotas across all user-owned attachments.
- Attachment storage root path is configured by environment (`FILAMENT_ATTACHMENT_ROOT`) and must point to a non-user-controlled server path.
- Attachment delete operations must reclaim quota deterministically.
- Markdown is transformed into safe UI tokens; no raw HTML rendering.
- Profile banner upload policy (locked for implementation): `6 MiB` cap and MIME allowlist `image/jpeg`, `image/png`, `image/webp`, `image/avif`, `image/gif`.
- Fenced-code highlighting must stay token/AST based (no `innerHTML` or highlighter HTML output path).
- E2EE attachment carve-out: server-side MIME sniffing cannot apply to opaque encrypted blobs; see the End-to-End Encryption baseline for the compensating contract.

## LiveKit Voice Token Issuance
- `filament-server` is the policy engine for media room join/publish privileges.
- Voice tokens are room-scoped, permission-scoped, and capped to a maximum `5 minute` TTL.
- Token minting is rate-limited per user/IP/channel and issuance is written to audit logs.
- LiveKit API key and secret are required runtime secrets (`FILAMENT_LIVEKIT_API_KEY`, `FILAMENT_LIVEKIT_API_SECRET`).

## LiveKit Video/Screen Policy
- Publish source permissions are enforced server-side (`microphone`, `camera`, `screen_share`) and filtered from requested sources when issuing tokens.
- Subscribe access is opt-in per token request and enforced server-side by `subscribe_streams` permission checks.
- Video/screen publish churn is rate-limited separately from baseline media token issuance.
- Concurrent subscribe-capable tokens are bounded per user/channel to reduce stream fanout abuse and client DoS risk.

## End-to-End Encryption (MLS) Baseline
Status: the Phase 0 engineering artifacts, Phase 1 identity/device/KeyPackage
foundation, and initial Phase 2 two-user conversation provisioning, opaque
transport, message mailbox, recipient-bound commit/Welcome mailbox, native
message- and commit-mailbox authentication/decryption processing, and native
MLS client checkpoints with bounded multi-device membership churn are
implemented as of 2026-07-21. Two-user desync recovery also validates signed
GroupInfo and external commits against pinned identities through an isolated,
acceptance-gated checkpoint. [ADR 0001](adr/0001-e2ee-mls-openmls.md)
and the original [threat model](THREAT_MODEL.md) cover the Phase 0 baseline.
The Phase 3 native core now supports bounded, explicitly root-pinned group-DM
creation, participant Add, and all-device cryptographic eviction; server-side
group membership orchestration is implemented for bounded groups. Delivery
Service message, commit, and proposal fanout now shares one fail-closed bound
of 2–100 capable users and at most 200 active device leaves, and relays
member-authored opaque proposals through per-device transient mailboxes.
Stable external-sender key custody uses an operator-provisioned raw
Ed25519 seed opened without symlink following and checked after open for exact
length, private permissions, current ownership, and a single hard link. The
authenticated endpoint exposes only its public identity, and the crypto API
can sign only bounded Remove proposals. Policy-triggered proposal generation
and bounded encrypted-channel membership orchestration are now implemented;
large-group performance validation remains pending.
[ADR 0002](adr/0002-packaged-client-platforms.md) governs the packaged
Tauri host and its scoped exceptions. Production E2EE remains gated. The
[implementation log](../plans/PLAN_E2EE_IMPL.md) tracks current coverage.

### Proposed trust requirements for encrypted guilds

[ADR 0003](adr/0003-e2ee-roots-of-trust.md) records the five required
targets. The [6B fixtures](../crates/filament-core/src/encrypted_channel/tests/trust.rs)
model policy with preverified inputs. They confer no runtime authority.
No platform currently qualifies for protected guilds.

- Qualify each packaged client through CI and user testing. Assess peer
  attestation separately on each platform. Require a certified device,
  current eligibility and explicit admission. Never bypass required evidence.
- Verify first contact and guild genesis independently. Preserve two-party
  owner succession. The [owner-loss proposal](adr/0003-e2ee-roots-of-trust.md#recovery-after-owner-loss)
  requires advance designation, two distinct trustee approvals and separate
  acceptance. It grants no automatic keys or history. Without a valid
  recovery or transfer, require new genesis and fresh groups.
- Test a quorum of three out of four independent witnesses for current
  guild, device and group state. Enforce the [limits at use](adr/0003-e2ee-roots-of-trust.md#maximum-age-at-use),
  including retries and ongoing media. Known revocation blocks affected uses
  immediately. A reconciliation deadline cannot extend freshness.

### Phase 6C controls in the packaged client

The [installed-package checks](../plans/PLAN_E2EE_HOSTILE_SERVER.md#6c--verify-executable-code-and-device-state)
compare bounded file contents before and after launch. They run outside the
application and grant no native authority. Pair CI with [user testing](../apps/filament-client-desktop/README.md#user-testing)
on the same revision. Simulators and emulators count for mobile testing.
Distribution still requires signed packages and update protections.

The [native registry](../apps/filament-client-desktop/src-tauri/src/device_registry.rs)
keeps up to 16 bindings in the existing 2 KiB platform credential. Version 3
stores the root rotation sequence and the full SHA-256 digest of the existing
MLS credential bytes, including both IDs, the certified signing key, root
signature and root public key. Version 1 bindings migrate as established.
Version 2 preserves its floor and explicit pending enrollments. A legacy
record has no historical digest to check on first migration.

The client pins the candidate before first publication or rotation. Until a
rotation is resolved, the predecessor cannot resume work. One SQLCipher
transaction conditionally consumes the exact retry record and installs the
replacement root, MLS checkpoint, sequence and KeyPackage outbox. On restart,
a pending rotation can resume with its pinned candidate or finish activation
of the matching committed checkpoint after verifying the directory. A
dual-signed successor observed elsewhere retires the local signer.

Before mailbox and key work the host rechecks the binding, local signer, root
chain, unique device IDs and signing keys. Before upload it also checks each
KeyPackage with OpenMLS against the live credential and a corresponding
unused private bundle.

#### Gated native verification

The [offline verifier](../apps/filament-client-desktop/src-tauri/src/release.rs)
requires an independently provisioned TUF root and minimum security version.
Root and targets each require two of three distinct Ed25519 keys. A root
successor needs the old and new thresholds. Each signed role and measured
manifest is capped at 64 KiB. A bundle can carry up to 16 consecutive root
updates. Timestamp and snapshot must bind exact versions, lengths and SHA-256
digests. Each role version pins one byte representation. The target is
`filament/{platform}/{architecture}/manifest-v2.json` and its closed custom
record carries `security_version`, Unix seconds `issued_at` and `revoked`.
The targets lifetime is at most 24 hours. The caller measures fresh package
and web bytes using the [package verifier](../apps/filament-client-desktop/tools/verify-package.mjs).
No target path is opened. Signed withdrawal retires the prior version across
restart. Missing checkpoints, backward clocks and storage failures deny use.

The [device log](../crates/filament-e2ee/src/identity/roster.rs) signs a
fixed 184-byte TLS-encoded body with version 1, action, big-endian u16
revision, predecessor digest, canonical signer and subject ULIDs, device
key and root certificate signature. Separate root and approval domains bind
the deployment digest, account ULID and exact identity root to that body.
The first device approves genesis. Later records require the root and a
previously active device. A third domain hashes the full 312-byte signed
record in the same scope. Revocation is permanent within a log. Both IDs
and keys stay reserved. A root can register 100 devices over its lifetime
and carry at most 200 changes (62,400 bytes). Exhaustion denies new entries.

The [native checkpoint adapter](../apps/filament-client-desktop/src-tauri/src/continuity.rs)
stores a release floor of at most 2 KiB and a roster head of at most 1 KiB
per scoped subject outside SQLCipher. It writes the head before history.
An interrupted update denies access until the matching prefix is recovered.
Obtain the current verified roster for each operation. A stale snapshot
cannot establish freshness. The guarded Add, Welcome, recovery, pairing,
history and backup APIs are opt-in Rust paths under review. Existing DM
paths retain their prior trust model. No production signing keys, automatic
bootstrap, privileged IPC, updater or protected guild admission were added.

[Contact approval](../crates/filament-e2ee/src/identity/roster/contact.rs)
requires an independent peer pin. Two active devices of different identities
must each approve the same two roster heads with fresh 32-byte challenges.
Each 90-byte proof carries a canonical signer ID and Ed25519 signature under
the contact-specific v1 domain. The signed input binds both heads and both
challenges in signer-first order. Consume the pending comparison once.
Any change suspends the relationship. Server friendship rows supply no proof.

[Private settings](../crates/filament-e2ee/src/conversation/self_sync.rs)
use a separate MLS group with a purpose prefix, pinned nonce and roster
digest in the group ID. Require every active device of exactly one identity
and rebuild after any roster change. A 29-byte typed value can only set
notifications or a contact mute flag. A sync message cannot set trust,
authorize enrollment or change membership. Adopt accepted state and its
preference together before use. These are offline Rust interfaces. Transport,
durable delivery order and account-facing integration remain gated.

The platform record cannot prove directory freshness or prevent joint
rollback of both stores. A server can hide a same-root revocation. Protected
guilds still require independent evidence.

### Protocol Stack
- Single vetted stack: MLS (RFC 9420) via OpenMLS for all E2EE domains — 1:1 DMs (2-member groups), group DMs, guild encrypted channels, and calls. No bespoke ratchets, key schedules, or parallel crypto stacks.
- Baseline ciphersuite: `MLS_128_DHKEMX25519_CHACHA20POLY1305_SHA256_Ed25519` (0x0003).
- Ciphersuite agility is mandatory in all wire formats and stored state; hybrid post-quantum key establishment (X25519+ML-KEM via HPKE) is a planned fast-follow once standardized and vetted.
- Application messages use MLS `PrivateMessage`. Proposals and commits use
  signed MLS `PublicMessage` framing so clients can reject contradictory
  sender/group/epoch routing hints before consuming handshake state; commit
  path secrets remain MLS-encrypted, and the server never parses MLS interiors
  beyond size/shape bounds.
- Randomness from platform CSPRNG only; key material is zeroized on drop and held in platform secure storage where available.

### Crypto Modes — No Escrow
- `conversation_crypto = plaintext | mls_v1` is a conversation invariant; guild channels use `channel_type = plaintext | encrypted`, set at channel creation and permission-gated.
- No per-message crypto toggles, no mixed channels, and no server-readable "encrypted" middle mode. Content is E2EE or honestly plaintext.
- Upgrades are explicit; silent downgrade is prohibited. Capability gaps (any participant without an MLS-capable device) fail closed with a typed error — never a plaintext fallback.

### Identity and Device Keys
- Per-user Ed25519 root identity key; it leaves a device only via QR-mediated encrypted pairing or opt-in passphrase-encrypted backup (Argon2id at aggressive parameters).
- Per-device MLS signature keypair + HPKE init keys. Device certificates `(user_id, device_id, device signature pubkey)` are root-key-signed; MLS leaf credentials embed the certificate and peers verify the chain to the pinned root key.
- QR pairing offers are single-use, expire after at most five minutes, and contain a high-entropy authentication secret plus an ephemeral X25519 receiver key. The existing device signs the pairing context, and the root secret is HPKE-encrypted directly to the new device. Neither the QR offer nor the encrypted transfer is relayed through the Filament server.
- Keys are non-exportable and live in platform keystores (Keychain / Android Keystore / TPM+DPAPI) where available. No private-key display or copy surface exists anywhere in the product.
- Desktop device state uses SQLCipher with a random 32-byte database key held by the OS credential store. Store paths and keys are native-only; webview IPC is limited to initialization and a non-sensitive readiness status. Phase 1 limits the store to 64 MiB, 4,096 records, and 4 MiB per record.
- The native client writes the complete OpenMLS provider, certified device
  signer, pinned participant roots, typed audience policy, group epochs,
  generation counters, and bounded gap
  buffers as one versioned SQLCipher record. Restore revalidates certificates,
  identifiers, group membership, pins, epochs, record bounds, and buffered
  plaintext before releasing operational state.
- The native group-DM core caps groups at 100 root identities, 200 total MLS
  leaves, and 100 certified devices per identity. New-participant commits are
  rejected on the ordinary ingestion path until the client independently pins
  the invited root. Participant removal deletes every device leaf in one MLS
  epoch; removed clients retain only inactive local state and cannot process
  later application epochs. Server-side group membership orchestration is not
  yet implemented.
- Group-DM epoch conflicts rebase only after authenticating the Delivery
  Service winner through MLS. Desynchronized devices construct recovery
  external commits in an isolated checkpoint, require an exact caller-supplied
  set of pinned participant roots, preserve a returning device's root pin when
  its old leaf is atomically replaced, and adopt the candidate only after an
  exact server acceptance response and durable persistence.
- Native mailbox processing commits the updated MLS checkpoint, each bounded
  authenticated plaintext history record, and a per-group acknowledgment
  outbox in one SQLCipher transaction. A failed or uncertain transaction
  shuts the crypto runtime down until the preceding complete checkpoint is
  reloaded; it never emits an acknowledgment from volatile state.
- External-commit recovery clones the complete validated MLS checkpoint before
  OpenMLS builds or stores replacement group state. Signed GroupInfo must match
  the routed group, epoch, suite, ratchet tree, and locally pinned membership.
  Peers accept only a root-certified `NewMemberCommit` with the constrained
  external-init/same-device-replacement shape. A server rejection or
  contradictory acceptance response leaves live state unchanged; exact
  acceptance becomes usable only after the replacement checkpoint is durable.
- The server never holds root keys and cannot mint devices; uncertified devices fail verification at every peer.
- Device removal is first-class: MLS Remove of that device's leaves from all groups (cryptographic eviction) plus KeyPackage tombstoning.
- Phase 2 two-user groups add one certified device per commit and bind its
  Welcome to that exact target device. Groups are capped at 200 leaves and 100
  devices per user; duplicate devices, third-user leaves, combined membership
  changes, and removal of either user's final device fail closed.

### Server-Side Limits (E2EE Endpoints)
- Strict maximum sizes on KeyPackages, commits, Welcomes, proposals, and message envelopes.
- Per-user/per-device/per-route rate limits on KeyPackage upload and claim, commit ingestion, and rekey operations; commit-storm backpressure is required.
- KeyPackage pools are bounded: ordinary packages plus one ordered fallback.
  All currently generated packages are claimed once; reusable last-resort
  behavior is prohibited until an MLS extension implementing it is reviewed.
  Claims are atomic, rate-limited, and audit-logged.
- Delivery Service ordering is single-writer-per-epoch: the first order-valid commit for an epoch is accepted; competing commits receive a deterministic `409 epoch_conflict` rejection.
- After an epoch conflict, the native client authenticates the accepted winner
  before clearing rejected pending state, merges it through the normal pinned
  credential and membership checks, then restages a still-safe self-update,
  Add, or Remove at the new epoch. Already-satisfied or newly unsafe membership
  intents are not retried, and rejected Add Welcomes are never delivered.
- Every Welcome is bound to one active target device. Commit delivery is
  snapshotted per active participant device, and only the target device can
  retrieve the Welcome bytes.
- Member-authored proposals are stored as opaque, epoch-bound blobs with a
  `64 KiB` record cap, `50`-record/`256 KiB` page caps, `100`-ID ack batches,
  per-device delivery snapshots, and TTL/all-device-ack hard deletion. The
  server never infers proposal kind; clients authenticate and authorize it.
- Clients validate complete commit pages before touching MLS state, accept
  only a consecutive authenticated epoch prefix, and acknowledge it only
  after the advanced state is durably persisted. Phase 2 accepts a single
  root-certified device Add or safe Remove per commit; other proposal types and
  ambiguous/combined membership changes are rejected.
- Server-side validation of MLS payloads is shape-only: size bounds, field presence, and epoch monotonicity per group.

### Retention — Mailbox Model
- E2EE ciphertext and opaque proposals are retained only until all member
  devices acknowledge delivery or a TTL expires (default `30 days`,
  configurable), then hard-deleted. No long-term server-side archive exists.
- The client's local encrypted store (SQLCipher-or-equivalent; store key in platform keystore) is canonical history; the server is a delivery mailbox for E2EE payloads.
- New-device history restoration is a separate, short-lived device-to-device
  protocol after QR pairing and certification. The new device signs an
  ephemeral X25519 receiver offer; one existing device verifies it against the
  shared root, freezes a bounded local snapshot, and sends signed HPKE pages.
  Pages contain at most 64 records / 512 KiB plaintext and are capped at 1 MiB
  encoded. The receiver enforces a single sender and strict page order, then
  atomically compare-and-inserts records into SQLCipher. Replay, conflict,
  partial persistence, sender substitution, and expiry fail closed. The server
  receives no history plaintext or transfer key.
- Portable recovery backup is explicit opt-in. The native core snapshots only
  the account root identity and canonical authenticated `history:*` records;
  device signing keys, MLS ratchets/provider state, mailbox outboxes, and the
  SQLCipher key are never exported. Backups use Argon2id (64 MiB, 3 passes,
  one lane) to derive a 256-bit key, then authenticate and encrypt a versioned,
  account-bound blob with ChaCha20-Poly1305 through the approved OpenMLS
  provider. The complete blob is capped at 64 MiB and 4,095 history records.
  Restore requires the authenticated native account ID, validates every local
  history record canonically, and compare-and-inserts the root plus all history
  in one SQLCipher transaction. A wrong passphrase, tampering, cross-account
  blob, KDF-parameter downgrade, or any local conflict fails without partial
  writes. A lost passphrase cannot be recovered by Filament or the server.
- E2EE application envelopes are authenticated-padded before MLS encryption;
  opaque transport frames are then zero-filled to size buckets (baseline
  `512 B / 1 KiB / 4 KiB / 16 KiB`) and clients reject nonzero transport fill.
- Disappearing-message timers are bounded typed values negotiated through
  authenticated MLS control events and repeated inside every affected
  application envelope. The Delivery Service sees only the same duration as
  an untrusted routing hint and may use it solely to shorten (never extend) its
  configured mailbox TTL. Native clients persist the timer and per-record
  deadline in SQLCipher with the consumed MLS state and acknowledgment outbox.
  Expired records are hidden before any plaintext is returned, then
  hard-deleted with an atomic bounded sweep; history sync and backup preserve
  the authenticated deadline so restore cannot resurrect expired content.
- Full-text search for E2EE history runs only in the native client. The client
  rebuilds a bounded Tantivy RAM index from authenticated SQLCipher records,
  applies same-author edits/deletes and expiration before indexing, and never
  creates a plaintext index file. Queries are capped at 256 bytes, 16 literal
  analyzed terms, and 50 results; Tantivy query syntax is not exposed. Search
  results contain HTML-free Markdown UI tokens. The server's Tantivy index is
  sourced only from its plaintext `messages` table and never from `mls_v1`
  ciphertext/mailbox records.
- The server must not store plaintext content, content-derived metadata, or unwrapped key material for `mls_v1` conversations; there are no mixed-mode records.

### Attachments in E2EE Conversations
- Random per-file content key; AEAD aligned with the group suite; no convergent encryption or cross-user deduplication (equality oracle).
- File keys and metadata (filename, MIME, size, content hash, thumbnail key) travel inside MLS application messages; server-side blobs and descriptors are opaque.
- Native clients use the approved OpenMLS provider's ChaCha20-Poly1305 AEAD
  with an independent random 256-bit key and 96-bit nonce for every file and
  thumbnail. Filename, kind, MIME, plaintext size, content hash, and object ID
  are authenticated as associated data. Plaintext and temporary associated-data
  buffers are zeroized after use; key material is redacted from debug output.
- Ciphertexts are padded before encryption to an exact `64 KiB / 256 KiB /
  1 MiB / 4 MiB / 16 MiB / 32 MiB` transport bucket. Clients reject all other
  ciphertext sizes, non-zero authenticated padding, descriptor substitution,
  hash mismatch, and post-decryption MIME mismatch. Original files are capped
  at `24 MiB`; thumbnails are capped at `1 MiB`; one event references at most
  five original files.
- Compensating controls for the MIME-sniff carve-out: hard size caps, per-user quotas, padding buckets, and mailbox TTL still apply server-side; content-type validation moves client-side after decryption.
- No server-side thumbnailing, transcoding, or link unfurling for E2EE content; thumbnails are client-generated and encrypted.
- The Delivery Service accepts only the six exact ciphertext buckets on a
  separately body-capped route. Uploads require an authenticated active group
  leaf, are exact-idempotent by client-generated object ID, and conflicting ID
  reuse fails closed. The server persists only group/uploader routing, opaque
  ciphertext, timestamps, and per-device delivery state; it has no filename,
  MIME, content hash, thumbnail kind, or content-key columns.
- Attachment bytes count toward the same configurable per-user quota as
  plaintext attachments. The uploader is acknowledged at upload; other active
  group leaves acknowledge only after native AEAD, padding, hash, and MIME
  verification. All-device acknowledgment or bounded mailbox TTL hard-deletes
  the blob and cascades delivery rows, deterministically reclaiming quota.
- Attachment upload, download, and acknowledgment are independently rate-limited
  per client IP, authenticated user, device, and group. Downloads are scoped to
  the snapshotted active leaf and return `application/octet-stream` with
  `nosniff` and `private, no-store` response controls.

### Client Verification and Delivery Integrity
- Encryption indicators derive only from successful local cryptographic verification. Server-provided fields (`crypto`, `suite`, `epoch`, `sender_device_id`) are routing hints and can never upgrade a message's displayed trust.
- Clients pin peer root keys, surface key-change warnings (blocking interstitial for previously verified contacts), and support safety-number/QR verification.
- Fail closed on: malformed envelopes, unverifiable commits, stale epochs, capability gaps, and any server-field/local-verification mismatch.
- Delivery-gap detection via per-sender MLS generation counters is mandatory ("messages may be missing" indicator).
- Offline mailbox pages are cursor-, identifier-, count-, and byte-validated
  before MLS state is touched. Malformed entries receive no acknowledgment;
  successfully authenticated plaintext (including gap-buffered messages) and
  the updated MLS state must be durably persisted before acknowledgment. The
  native coordinator atomically binds the MLS checkpoint, encrypted local
  history, and an acknowledgment outbox. Pending message and commit
  acknowledgments survive restart, block further processing for that group,
  and are removed only after a successful idempotent server response.
- Push notifications are data-only; notification text is decrypted on-device; the push pipeline never carries plaintext.
- Web clients are excluded from E2EE in v1; participation requires signed, packaged desktop/mobile builds. The exclusion is a code-delivery property, not a protocol or JS limitation: browser-delivered application code is re-fetched from the operator on every load.
- Web-client rendering of E2EE conversations is a fail-closed capability state only: conversation existence may render (the server already knows membership for routing), content renders as "end-to-end encrypted — open in a packaged client." No plaintext fallback and no server-side decryption path may exist.
- Capability gating is bidirectional: a conversation cannot be created as or upgraded to `mls_v1` unless every participant has at least one MLS-capable device; a web-only participant blocks the upgrade with a typed capability error rather than silently degrading it.

### Packaged Client Architecture
- E2EE-capable clients must bundle UI assets inside the signed package and serve them from the local application protocol. Remote-loading application code from the server (e.g. a desktop shell pointed at the hosted web UI) is prohibited — it reintroduces the web trust model.
- MLS state and all key operations run in the native host process (shared Rust core) behind a narrow, typed IPC surface: commands and ciphertext in, plaintext and verified state out. Key material never enters the webview/JS heap.
- Mobile clients use the same Tauri host boundary and Rust core, with platform keystores for custody.
- Keys are device-bound, never account-bound: valid account credentials in a non-E2EE-capable client (e.g. a browser session) confer no decryption capability; only paired, certified devices decrypt.

### Moderation Contract (E2EE)
- [Phase 6A](../plans/PLAN_E2EE_HOSTILE_SERVER.md#6a--separate-reading-writing-and-admission)
  tests guild read eligibility separately from posting and device admission.
  A read grant alone cannot authorize a Welcome. Losing write access alone
  preserves admitted readers. These rules run only in Rust fixtures. Live
  guild provisioning and reconciliation still use the server's posting check.
- The server is registered as an MLS external sender authorized to propose `Remove` only; clients hard-reject externally proposed `Add`s. The server can shrink a group's read audience, never grow it.
- Group DMs pin exactly one Delivery Service Ed25519 public key in the MLS
  `ExternalSenders` Group Context extension at index zero. Proposal routing
  fields are hints only: OpenMLS verifies the proposal signature and epoch,
  then the native core admits only a single-leaf `Remove` before proposal
  storage. External `Add`, `Update`, context changes, malformed proposals, and
  signatures from substituted keys fail closed without pending state.
- The Delivery Service private seed is stable operator-managed key material,
  separate from every user/client key and incapable of decrypting group
  content. Startup rejects insecure key-file shape or permissions. Key rotation
  is forbidden until every affected group can authenticate a Group Context
  transition; clients never silently accept a replacement public key.
- A non-target member immediately stages the authenticated Remove in an
  acceptance-gated member commit. The target stores the authenticated proposal
  without attempting to commit its own removal, allowing it to authenticate
  the winning referenced-proposal commit and become cryptographically inactive.
  Later native passes skip additional proposals for that group while the
  authenticated removal is pending, but continue draining commits so this
  transition cannot deadlock behind the duplicate-proposal guard.
- Commit fanout snapshots the exact removed device before its routing leaf
  disappears. That active owned device may read and acknowledge only its
  unexpired eviction commit after membership deletion; it receives no message
  access or later epochs. The target can therefore authenticate its
  cryptographic eviction without regaining Delivery Service membership.
- The native coordinator rejects an external Remove without a bounded
  reconciliation deadline. After MLS authentication, it atomically persists
  the deadline with the exact root-certified target leaf and retry outboxes.
  Pending and overdue status survive restart and keep application sends
  blocked. The status clears only when the local commit is accepted or the
  matching peer Remove commit authenticates and is durably checkpointed;
  server routing hints alone cannot mark an eviction complete.
- The existing audited settings command exposes an identity-redacted warning
  for each affected group: canonical group ID, authenticated deadline, and the
  native coordinator's closed `pending | overdue` state. The packaged UI
  explains that sends remain blocked until membership is certain. Target user,
  target device, proposal bytes, and key material never cross IPC; duplicate,
  malformed, or oversized warning sets fail closed.
- Group-DM message-adjacent semantics use a strict, versioned application
  envelope inside the MLS `PrivateMessage`. Message creation/replies, edits,
  delete-for-everyone, reactions, and pins are therefore opaque to the Delivery
  Service. Client-generated event and message identifiers are canonical ULIDs;
  bodies, quote previews, reactions, and serialized events have independent
  hard caps. Decrypted Markdown is exposed through the safe UI token model,
  never HTML. Reply previews are explicitly sender-authored display context,
  not proof of the referenced content. Unknown event kinds or fields fail
  closed. Link previews, typing indicators, and read receipts have no v1 event
  variant and remain unavailable by default.
- Kick/ban/role-loss produce Remove commits (cryptographic eviction). Policy enforcement acts immediately (routing stops); eviction lands at the next commit within a bounded window, or clients block sends in that group.
- Workspace policy gate: `encrypted_channel_policy = disabled | require_moderator_membership | unrestricted` (per workspace, optionally per category).
- User reports package the reporter's decrypted copies plus envelope references, with explicit reporter-side disclosure in UX.

### Media E2EE (SFrame over LiveKit)
- All LiveKit token issuance, publish-source, and subscribe policies above remain in force; SFrame layers content confidentiality on top.
- The SFU forwards opaque encrypted frames and cannot decrypt media.
- Media keys derive from the MLS group `exporter_secret`; media epoch equals MLS epoch; rekey on membership commits and periodic update commits.
- The native MLS core exports 32 bytes with the domain-separated label
  `filament media sframe v1` and a versioned context binding the exact group
  identifier and authenticated epoch. Exported bytes live in an opaque,
  zeroizing Rust handle whose public surface exposes only the group and epoch.
- Locally staged commits do not rotate media early. The exporter changes only
  after Delivery Service acceptance and authenticated commit merge. Evicted
  devices cannot export the post-removal epoch.
- Periodic media self-updates are acceptance-gated and bounded to intervals of
  60–3,600 seconds (900 seconds by default). A membership or other
  authenticated epoch advance resets that deadline.
- The optional `livekit-media` build installs the exporter bytes directly into
  LiveKit's Apache-2.0 native libwebrtc AES-GCM frame-cryptor key provider. The
  provider is opaque outside the E2EE crate, uses HKDF, rejects failed key
  installation, and accepts only the exact next epoch for the same group. Its
  256 key indexes are transport slots, not an independent epoch or ratchet.
- The native bridge attaches the provider to SDK-owned RTP senders and
  receivers before publish or render. An opt-in three-participant test against
  the pinned LiveKit SFU exercises encrypted publication, guarded endpoint
  decode, join-epoch rotation, and post-removal exclusion. Production E2EE
  media remains disabled until the platform matrix and desktop packaging
  blockers are complete. Filament does not define a bespoke frame-encryption
  construction.
- Insertable-streams support must be verified per webview target (WebView2, WKWebView, WebKitGTK) before media E2EE ships on that platform; where a webview lacks support, the required fallback is a native WebRTC media path in the host layer — never unencrypted media.
- The desktop policy already selects that native LiveKit GCM path on every
  target. It has no webview-media or plaintext variant: when native readiness
  cannot be established, call setup returns a stable unavailable result and
  controls remain disabled. The packaged-runtime encoded-transform probe is
  compatibility evidence only; it processes synthetic local frames and never
  receives credentials or MLS key material.
- A network-denied diagnostic WebView2 host has recorded working sender and
  receiver transforms on current runtime `150.0.4078.83`. The result is strict,
  bounded test input and does not authorize media. Minimum-runtime and final
  packaged WebView2 evidence remain pending.
- A dependency-free diagnostic WKWebView host binds only an ephemeral loopback
  listener, denies capture permissions and external navigation, and has
  recorded both encoded-transform directions on WebKit `21624.1.16.11.4`
  under macOS 26.4.1. Oldest-supported-macOS and final packaged evidence remain
  pending. This result also cannot authorize media.
- A network-disabled Ubuntu 24.04 host recorded WebKitGTK `2.52.3` and
  GStreamer `1.24.2` as unsupported because WebRTC and encoded-transform APIs
  were absent. The pinned native LiveKit/libwebrtc bridge compiles on Linux and
  its RTP binding/authenticated epoch-rotation test passes there. This proves
  the required native fallback for the observed unsupported port; it does not
  replace other distribution-baseline or final packaged-client evidence.
- Apple Silicon testing also exposed Cargo's non-propagation of libwebrtc's
  Objective-C category-retention link argument to final binaries. The
  workspace now applies the standard `-ObjC` final-link flag only on macOS;
  native media initialization and cryptor tests pass with the required
  categories retained. This does not relax or work around the independent
  SQLCipher/OpenSSL and libwebrtc/BoringSSL collision gate.

### Directory Audit (E2EE)
- Directory mutations (device certificate publication, KeyPackage pool changes, claims) are audit-logged.
- Audit records contain public material only — never secret key material.

### Supply Chain (E2EE Additions)
- Dependency gate before implementation: `cargo audit` plus `cargo vet` (or equivalent), pinned and hash-locked dependencies, license compatibility gate (OpenMLS is MIT), and external audit status review.
- E2EE-capable clients require signed releases and update-channel integrity (signed manifests, downgrade protection).
- Signatures authenticate provenance. A compromised signer can still target one installation. Build machines, key custody and the installed endpoint remain trust dependencies.
- Reproducible builds let third parties verify that signed binaries match public source; binary transparency for client releases is the roadmap endpoint.
