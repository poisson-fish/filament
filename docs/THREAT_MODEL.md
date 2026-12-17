# Filament Threat Model

Core platform contract established in Phase 0; E2EE contract established by `PLAN_E2EE.md` (v2.1) and binding for its implementation phases.

> **E2EE Section Ratification (Phase 0):** The E2EE threats, security goals, mitigations, residual risks, and non-goals below have been verified against `PLAN_E2EE.md` v2.1 and ratified as the binding threat model for all E2EE implementation phases. See [ADR 0001](adr/0001-e2ee-mls-openmls.md) for the protocol-stack decision that underpins these mitigations.

## Proposed Phase 6B trust boundaries

[ADR 0003](adr/0003-e2ee-roots-of-trust.md) proposes additional safeguards
for encrypted guilds. The original ratification does not cover this proposal.
The [local examples](../crates/filament-core/src/encrypted_channel/tests/trust.rs)
assume verified inputs. Live clients still lack these guarantees.

| Threat | Proposed response | Remaining exposure |
| --- | --- | --- |
| Targeted signed build or copied device verdict | Require signed distribution, CI and user testing across all five targets. Reject downgrade of any adopted peer policy | A compromised signer or endpoint can defeat these checks |
| Forged founder or owner reset | Verify genesis independently and require signed succession or a preauthorized recovery policy | If recovery is unavailable a new guild may be necessary |
| Trustee collusion or duplicate approvals | Require two distinct preauthorized roots from three, a separate successor and fresh consensus on the exact change | Two trustees with a willing successor could seize governance. Recovery cannot reconstruct old keys |
| Operator hides a ban or replays evidence | Publish directly to independent witnesses. Stop by the [action deadline](adr/0003-e2ee-roots-of-trust.md#maximum-age-at-use) or immediately on known loss | An isolated sender can act until expiry. Uncommitted intent has no global deadline |
| Witnesses collude, fork or go offline | Require three matching confirmations from four independent operators. Quarantine conflicting finalized views and suspend on expiry | Each operator sees relationships and timing. More than one faulty operator exceeds the design assumption |

### Phase 6C evidence and residual risks

The [package probes](../plans/PLAN_E2EE_HOSTILE_SERVER.md#6c--verify-executable-code-and-device-state)
detect changed installed bytes at two observation points. A compromised
build or runner can substitute both copies. CI and user testing cannot detect
every change between samples, injected code or compromised webviews and
libraries. Simulators can miss hardware-specific key storage behavior.
An ad hoc resource seal establishes no publisher identity.

An empty server directory cannot cause an established client to republish.
A retained version 3 platform binding detects an older root sequence and a
different local signer at the same sequence, even with a matching server
directory. Pinning a rotation candidate before transmission prevents a lost
response followed by a database restore from reactivating its predecessor.
An interrupted transition can leave the device unavailable if the matching
candidate is lost.

SQLCipher and the platform credential have separate commit points. The native
runtime serializes changes in one process. The credential backend supplies
no cross-process compare-and-swap or hardware rollback protection. Legacy
bindings lack an earlier fingerprint. Loss or coordinated replacement of both
records, rollback of group state under the same credential, and hidden roster
changes still need independent evidence. An unsigned directory omission can
interrupt service. It cannot establish a permanent authenticated revocation.
[Signed release and roster checks](SECURITY.md#gated-native-verification)
reject a stale prefix against a surviving checkpoint. A server can withhold
the newest valid prefix. A formerly authorized signer holding the root can
sign a fork from its past view. Independent comparison or witnesses are
still required. Credential deletion blocks verification and requires an
independent current anchor. Reinstalling from an old backup cannot provide
that anchor. No shared test machine provides independent signer custody.
Protected guild admission remains off.

## Trust Boundaries
- Internet clients to Filament server.
- Filament clients consuming server-provided data (malicious server model).
- Filament server to Postgres.
- Filament server to LiveKit.
- E2EE boundaries (`PLAN_E2EE.md` contract):
  - client-held key material and local encrypted stores vs. everything else, including the server
  - device-to-device pairing and history-sync channels
  - the push notification pipeline (must never carry plaintext)
  - packaged client build and update channels

## Primary Adversaries
- Unauthenticated internet attacker.
- Authenticated abusive user.
- Malicious or compromised server sending hostile payloads to clients.
- Hostile server operator (E2EE adversary #1): full database read, permanent ciphertext archive capability, directory/membership mutation, delivery withholding/reordering, and — for web — the ability to serve malicious client code.
- Compromised or stolen client device (one-time and ongoing).
- Malicious user or device inside a conversation.
- Supply-chain compromise in dependencies or client build/update channels.

## Key Abuse Cases
- Oversized request/event DoS.
- Brute force and credential stuffing against auth endpoints.
- Refresh token replay.
- Fanout amplification and slow-consumer exhaustion.
- Upload abuse (zip bombs, MIME spoofing, path traversal attempts).
- Storage exhaustion via many small uploads from a single user.
- Orphaned attachment data causing quota/accounting drift.
- Malicious markdown/link payloads targeting client execution.
- Public directory join spam and burst join-fail probes across many workspaces.
- Public workspace enumeration attempts via join endpoint status probing.
- Spoofed `x-forwarded-for` chains to bypass IP-scoped abuse controls.
- Rejoin loops after moderation actions (user-ban and IP-ban evasion attempts).

E2EE abuse cases (`PLAN_E2EE.md`):

- Harvest-now-decrypt-later archiving of E2EE ciphertext.
- Ghost user/device injection via directory or membership mutation.
- First-contact key substitution during the TOFU window.
- KeyPackage pool exhaustion and claim flooding.
- Commit storms and epoch-conflict thrashing against the Delivery Service.
- Ciphertext withholding, reordering, or selective delivery by the server.
- Crypto-mode downgrade attempts and server-flipped trust indicators.
- Push-pipeline plaintext leakage.
- Passphrase-backup brute force.
- Malicious or coerced device-pairing attempts.
- SFU-side media decryption attempts and media key leakage.
- Theft of local encrypted stores from compromised endpoints.
- Targeted per-user malicious web builds (single-load key exfiltration by the operator).
- Remote code loading in packaged clients (shell pointed at server-hosted UI).
- Release-pipeline compromise and update-channel downgrade attacks.
- Webview/renderer compromise (XSS) aimed at key material.

## Directory Join + Guild IP Moderation Threats (Phase 0 contract)
- Join spam/DoS:
  - attacker continuously submits authenticated `POST /guilds/{guild_id}/join` attempts to overload membership and audit writes.
  - mitigation contract: explicit per-IP + per-user join caps, bounded audit page size, and bounded guild IP-ban record count.
- Workspace enumeration:
  - attacker probes random guild IDs and compares private/nonexistent behavior for membership oracle extraction.
  - mitigation contract: policy-consistent responses for private or nonexistent join targets (`404 not_found`) and no visibility disclosures outside public directory list results.
- Forwarded-IP spoofing:
  - attacker sets forged `x-forwarded-for` to avoid IP moderation/rate limits.
  - mitigation contract: trusted proxy mode is opt-in; default uses socket peer address; forwarded header parsing is strict and canonicalized.
- Rejoin abuse after moderation:
  - attacker cycles accounts and IPs to immediately rejoin after bans.
  - mitigation contract: join path checks both user bans and guild IP bans, records auditable rejection reason, and stores user-IP observations for server-side matching without owner IP exposure.

## E2EE Threats (`PLAN_E2EE.md` contract)
- Hostile operator content access:
  - adversary reads Postgres and stored blobs directly for `mls_v1` conversations.
  - mitigation contract: MLS (RFC 9420) E2EE; server stores opaque `PrivateMessage` blobs plus a minimal routing envelope; shape-only server validation; no key escrow or server-readable "encrypted" middle mode exists in the product.
- Ciphertext archive / harvest-now-decrypt-later:
  - adversary retains all ciphertext hoping for future key compromise or quantum decryption.
  - mitigation contract: forward secrecy (per-message keys deleted after use makes an archive worthless), mailbox retention (hard-delete after all-device ack or TTL), size-bucket padding, and hybrid post-quantum key establishment on the roadmap.
- Ghost users and ghost devices:
  - adversary mutates directory or membership data to add silent readers or inject devices.
  - mitigation contract: membership changes are member-signed MLS proposals/commits verified at every client; device lists are root-key-certified and the server never holds root keys; the server's external-sender role is restricted to `Remove` proposals; clients hard-reject externally proposed `Add`s.
- An operator can misrepresent who may read or write in a guild channel.
  - The operator could present a posting grant as read authority, inject a
    sibling device or omit a revocation. A reader could submit an unauthorized post.
  - [Phase 6A fixtures](../plans/PLAN_E2EE_HOSTILE_SERVER.md#6a--separate-reading-writing-and-admission)
    require separate read, write and device checks and suspend sends while
    unauthorized leaves remain. They assume complete authenticated inputs.
    Live clients still need independent policy verification, freshness checks
    and enforcement at each MLS transition and message receipt.
- Delivery withholding and reordering:
  - adversary drops, delays, reorders, or selectively delivers ciphertext.
  - MLS epoch and generation gaps warn of possible loss. Authenticated pending removals block sends. Complete suppression of a proposal or a message tail can leave no local evidence.
- Downgrade and trust-indicator spoofing:
  - adversary flips `crypto`/routing hints or serves plaintext records into an E2EE conversation to trick clients or users.
  - mitigation contract: crypto mode is a pinned conversation/channel invariant; encryption badges derive only from local cryptographic verification; server-field/local-verification mismatches fail closed and never fall back to plaintext.
- Endpoint compromise:
  - one-time key/state theft or ongoing device compromise.
  - mitigation contract: post-compromise security via MLS update commits bounds one-time theft; first-class device removal performs cryptographic eviction from all groups; `Rotate identity` provides continuity reset; platform keystores and encrypted local stores raise theft cost. Content already decrypted on a compromised endpoint is out of scope.
- Web-served malicious client code:
  - operator serves key-exfiltrating JavaScript — including a targeted build to a single user on a single page load, reverted without trace. This is a code-delivery attack, not a protocol weakness; it applies to any E2EE protocol executed in browser-delivered code.
  - mitigation contract: web clients are excluded from E2EE in v1; E2EE code executes only in signed packaged builds with locally bundled assets; packaged clients are prohibited from remote-loading application code from the server; web rendering of E2EE conversations is a fail-closed capability state with no plaintext fallback.
- Release-pipeline and update-channel compromise:
  - adversary compromises build infrastructure or signing keys to ship a malicious signed build, or downgrades clients to a vulnerable version.
  - Signed metadata and rollback protection reduce substitution risk. A compromised signer can target an individual. Independent verification, reproducible builds and release transparency address different parts of that risk.
- Webview compromise in packaged clients:
  - attacker achieves script execution in the client webview (renderer bug, content-safety bypass) and attempts key theft.
  - mitigation contract: MLS state and key operations are confined to the native Rust core behind a narrow, typed IPC surface (ciphertext in, plaintext out); key material never enters the JS heap; safe-token markdown rendering limits the injection surface. Residual: a compromised webview can read plaintext currently rendered on screen.
- First-contact impersonation:
  - operator substitutes key material on first contact (TOFU window).
  - mitigation contract: root-key pinning, key-change warnings (blocking for previously verified contacts), safety-number/QR verification; key transparency (Phase 8) converts silent equivocation into detectable, one-time lying.
- KeyPackage and commit resource abuse:
  - attacker floods KeyPackage claims/uploads or spams commits to exhaust pools and thrash epochs.
  - mitigation contract: bounded pool sizes; one ordered, single-use fallback;
    per-user/per-device/per-route rate limits; claim audit logging;
    single-writer-per-epoch ordering with deterministic `409 epoch_conflict`;
    and commit-storm backpressure. Reusable last-resort behavior remains
    disabled until an MLS extension implementing it is separately reviewed.

## E2EE Security Goals
- Server cannot decrypt content for `mls_v1` conversations.
- Forward secrecy: compromise at time T reveals nothing sent before T.
- Post-compromise security: one-time state theft stops working after the victim's next update/commit round trip.
- Membership integrity: the server can never expand a group's read audience; server-initiated changes are removal-only and client-validated.
- Encryption-state integrity: trust indicators derive from local verification only, never from server-supplied fields.
- Delivery integrity: warn about observable gaps and suspend affected operations when current authority cannot be verified.
- Retention minimization: server holds E2EE ciphertext transiently (mailbox model), shrinking the harvest surface.
- Authenticated disappearing timers additionally shorten both opaque mailbox
  retention and encrypted local history. A malicious server can ignore its own
  deletion deadline, but cannot make an endpoint disclose locally expired
  plaintext or extend the authenticated client timer.

## Mandatory Mitigations (Phase 0 baseline)
- Global request body cap and request timeout.
- Baseline per-IP rate limiting.
- Strict protocol envelope with version checks and max message size.
- Structured logging and request IDs for incident correlation.
- CI supply-chain gates (`cargo audit`, `cargo deny`, dependency review, SBOM).
- Directory moderation contract hard limits:
  - join endpoint: bounded per-IP and per-user request rates
  - audit list endpoint: strict cursor format + max page limit
  - guild IP-ban endpoints: bounded list/apply/remove limits and strict reason/expiry validation
- E2EE contract hard limits (design-locked; enforced from the owning `PLAN_E2EE.md` phase):
  - strict size caps on KeyPackages, commits, Welcomes, proposals, and message envelopes
  - KeyPackage pool caps, claim rate limits, and claim audit logging
  - single-writer-per-epoch commit ordering with deterministic `epoch_conflict` rejection
  - mailbox TTL and all-device-ack garbage collection
  - `cargo vet` (or equivalent) added to supply-chain gates for E2EE dependencies
  - zero key material in logs, telemetry, tracing, or crash dumps

## Residual Risks (Disclosed)
- First-contact key claims are TOFU until users verify safety numbers or key transparency ships (Phase 8).
- The server can withhold or reorder ciphertext. Clients may never detect a withheld tail.
- Packaged-client build integrity is a trust dependency: build machines and signing keys can be compromised. Mitigated by signed releases, downgrade-protected updates, reproducible builds, and (roadmap) binary transparency; signing alone proves origin, not honesty.
- A compromised webview/renderer can read plaintext currently displayed, even though key material is isolated in the native core.

## Out of Scope (Current)
- Federation trust relationships.
- Multi-region distributed sharding.
- E2EE non-goals (explicit, by design):
  - hiding routing metadata from the server (who talks to whom, when, approximate message frequency)
  - protecting content on a compromised endpoint after decryption
  - traffic-analysis resistance beyond size-bucket padding
  - post-quantum signatures in v1 (hybrid-PQ key establishment is roadmapped; authentication attacks cannot be harvested)

Scope change note: end-to-end encryption for DMs, group DMs, guild channels, and media — previously out of scope — is now a phased roadmap item. See `PLAN_E2EE.md`.
