# Filament E2EE implementation plan for a hostile server

**Proposed on 2026-12-16 against `1134b8ae`.** This plan extends
[Phase 6](PLAN_E2EE_IMPL.md#phase-6--guild-encrypted-channels) and defines
release gates for packaged clients, encrypted messaging and calls. The
[implementation log](PLAN_E2EE_IMPL.md) records what exists today. The 6A
evaluator and 6B timing examples run only in Rust tests. This document
authorizes no wire, dependency, privilege or production capability changes.

**6C in progress.** The [first installed-package checks](#6c--verify-executable-code-and-device-state)
cover build-to-install comparisons and local device continuity. All five
targets still require independent execution evidence. Keep production
capabilities gated until each applicable review passes.

| Milestone | Reviewable result | Depends on |
| --- | --- | --- |
| 6A | Local permission evaluator and fixture matrix | Current Rust core |
| 6B | ADR for execution evidence, bootstrap, recovery and freshness | 6A policy semantics |
| 6C | Verified application launch and device eligibility | 6B trust anchors |
| 6D | Signed policy replay and server projection | 6C signer and revocation checks |
| 6E | Authorization at every MLS transition and application event | 6D verified policy |
| 6F | Enforced freshness and recovery from conflicting views | 6B freshness design and 6E checkpoints |
| 6G | Migration rehearsal, packaged pilot and separate call qualification | 6A–6F and applicable platform evidence |

## Security contract

Assume one adversary controls the application server, account sessions, TLS
termination, REST, gateway, PostgreSQL, object storage, update mirrors, signaling
and SFU. It can archive, replay, omit, reorder and fork data. Include malicious
members with valid credentials. Keep authentication, network limits, database
guards and moderation on the server as defense in depth.

The native client must independently answer these questions before using
protected capabilities.

| Question | Required evidence | Failure behavior |
| --- | --- | --- |
| Is this installation allowed to handle keys? | Independently anchored release policy, verified executable and bundled assets, platform execution evidence, rollback protection | Keep private state locked and disable protected operations |
| Which person and device signed this action? | Verified identity binding, certified device, current authorization and revocation state | Reject unknown or revoked signers and suspend on ambiguous continuity |
| Could that signer authorize the action? | Prior authenticated policy, deterministic transition checks and the exact affected scope | Reject unauthorized changes without changing trusted state |
| Does this MLS group match that authority? | Verified purpose, guild/channel or call binding, policy commitment, epoch and complete device roster | Withhold group use until the binding and roster agree |
| Is the state current enough? | Durable high-water marks, consistent checkpoints and fresh evidence independent of the operator | Suspend protected sends, admissions and media when evidence expires or conflicts |

All other server claims are untrusted input. Never use a server badge, HTTP
success, database membership, room token, timestamp or gateway event as proof.
Expose verified state and actionable errors through narrow typed native
interfaces. Keep keys, raw attestation evidence and cryptographic operations
out of JavaScript. Browser-delivered code remains ineligible.

**Limits of the guarantee.** A recipient can retain or disclose plaintext.
Removal protects messages produced in subsequent epochs on the converged
branch. An isolated client can miss a revocation until its freshness evidence
expires. A hostile operator can deny service and observe routing metadata.
Endpoint compromise, compromised trust anchors and an administrator exercising
legitimate authority require separate incident handling. A signed release
alone cannot establish continuing runtime integrity.

## Starting point

| Existing boundary | Change needed |
| --- | --- |
| [Core permissions](../crates/filament-core/src/lib.rs) and [channel provisioning](../apps/filament-server/src/server/handlers/e2ee.rs) use `CreateMessage` for the encrypted audience | Separate eligibility to read, admission of specific devices and permission to act |
| [MLS conversations](../crates/filament-e2ee/src/conversation.rs) distinguish direct and group DMs. [Migration v24](../apps/filament-server/src/server/db/migrations/v24_e2ee_channel_groups.rs) binds one group to one encrypted channel | Persist and authenticate purpose and policy inside the client, including restore and recovery |
| [Device certificates](../crates/filament-e2ee/src/identity.rs) bind a key to a user and device. QR pairing transfers the root secret | Authenticate current device eligibility and address root compromise separately from ordinary revocation |
| [Commit processing](../crates/filament-e2ee/src/commit_mailbox.rs) and [durable reconciliation](../crates/filament-e2ee/src/durable_mailbox.rs) support server-signed Remove proposals | Verify the authority for each effect before merging. Preserve durable retry and eviction delivery |
| [Packaged client policy](../apps/filament-client-desktop/security-policy.json) restricts navigation and IPC. [Platform support](../apps/filament-client-desktop/platform-support.json) keeps calls disabled | Produce installed-build evidence for each target and gate key use in the native host |
| [Media exporter](../crates/filament-e2ee/src/media.rs) and [LiveKit bridge](../crates/filament-e2ee/src/livekit_media.rs) can install a shared epoch key | Isolate each active call and verify the actual media protection profile before enabling it |

## 6A — Separate reading, writing and admission

**Implemented in local Rust tests only.** The [pure evaluator](../crates/filament-core/src/encrypted_channel.rs)
uses `compute_base_permissions`, `apply_channel_overrides`, `can_assign_role`
and `can_moderate_member`. It returns read eligibility, permitted actions,
device changes and reasons to block sends for each channel. `ViewChannel`
has no serialized bit. Each fixture supplies current device authorizations
separately from the observed roster. Neither an existing leaf nor a read
grant establishes admission.

| Change to authenticated state | Expected client action |
| --- | --- |
| Reader loses `CreateMessage` | Retain leaves. Reject new unauthorized posts at recipients |
| User gains read eligibility | Require explicit authorized admission of current devices before granting keys |
| User loses read eligibility or is banned | Block sends in every affected group and remove all of that user's leaves |
| One device is revoked | Evict that device everywhere and preserve other authorized devices |
| A mandatory moderator would be absent | Block the transition or suspend the affected group until the invariant is restored |
| Last peer leaves a two-user channel | Close or suspend the group and withhold future sends. Never retain an unauthorized leaf to satisfy a minimum |

- [x] Test owner, everyone, combined role, member override and equal-rank cases.
      Cover denies, overlapping roles, privilege escalation, changes to one's
      own rank and read-only moderators. Require read access before posting.
- [x] Table-test the resulting device delta for multiple channels, multiple
      devices, no-op changes and incompatible membership constraints.
- [x] Prove existing plaintext permission behavior, serialized masks, gateway
      fixtures and DM invariants are unchanged. Run `cargo test --locked -p filament-core`.

The [fixture matrix](../crates/filament-core/src/encrypted_channel/tests.rs)
checks identical decisions under input permutations. The [compatibility tests](../crates/filament-core/tests/permission_compatibility.rs)
pin plaintext precedence, permission names and stored masks. Live channels
still use the existing server policy. This increment grants no new access.

## 6B — Establish the roots of trust

[ADR 0003](../docs/adr/0003-e2ee-roots-of-trust.md) records the agreed
direction and the design choices still under review. It covers local and
peer verification, the five targets, first contact, founder verification,
owner succession, key rotation and compromise recovery. It reconciles
public handshake framing and group bounds with ADR 0001.

The [Rust fixtures](../crates/filament-core/src/encrypted_channel/tests/trust.rs)
exercise the [proposed deadlines](../docs/adr/0003-e2ee-roots-of-trust.md#maximum-age-at-use),
replayed and misdirected replies, lost sessions, clock rollback, a withheld
ban and admission of an exact certified device. The [witness tests](../crates/filament-core/src/encrypted_channel/tests/trust/witnesses.rs)
cover every quorum subset, mixed replies and staggered expiry. The [recovery tests](../crates/filament-core/src/encrypted_channel/tests/trust/recovery.rs)
count distinct trustees and require separate successor acceptance.
Inputs stand for verified facts. Real execution, attestation, log proofs
and network isolation still need independent tests.

- [x] Document the trust anchors, failure modes and proposed witness protocol.
- [x] Exercise the proposed limits with a controlled clock and the 6A evaluator.
- [x] Record all five required platforms, compare documented attestation
      options and propose witness and recovery thresholds for testing.
- [ ] Review the candidate [thresholds and limits](../docs/adr/0003-e2ee-roots-of-trust.md#review-and-implementation-gates).
      Keep unresolved capabilities disabled. Require reviewed encodings,
      domain separation, versions and test vectors before any signed object.

## 6C — Verify executable code and device state

### Installed-client probe matrix · 2026-12-16

The [package verifier](../apps/filament-client-desktop/tools/verify-package.mjs)
and [CI jobs](../.github/workflows/ci.yml) compare installed bytes with build
output before and after each observed launch. The probes limit each tree
to 16,384 entries and each artifact to 1 GiB. The web build has separate
limits of 4,096 files, 32 MiB per file and 128 MiB total. Its digest alone
cannot prove which assets the webview used.

| Required target | Probe in CI | Local result | Peer evidence still needed |
| --- | --- | --- | --- |
| macOS | Compare the mounted app tree on arm64 and x86-64. Change a sealed resource on a disposable ad hoc copy | Apple silicon debug build matched. Modified resource rejected. Intel and signed releases unavailable | Assess consumer and managed installations separately, including Intel coverage |
| Windows | Compare the installed MSI host with the build executable | Windows 11 unavailable | Demonstrate how enforced application policy covers the running host, WebView2 and certified key |
| Linux | Compare the installed Debian executable and a separate AppImage copy with their build references | Ubuntu 24.04 x86-64 host unavailable | Distinguish file measurements from enforcement, including absent TPM or policy |
| iOS | Resolve and compare the installed simulator app tree across launch, restart and reinstall | No iOS SDK or signed physical-device run | Bind the challenged app instance to the certified MLS key and repeat after reinstall |
| Android | Resolve a single installed base APK and check its digest across all three emulator launches | No attached device or signed arm64 run | Assess Play and direct distribution separately, including key custody and revocation |

All local execution profiles remain **unqualified** and all peer policies
**unreviewed**. No verifier measured continuous integrity, proved key
denial or supplied a peer verdict. Simulator checks never satisfy the mobile
release gates. See [ADR 0003](../docs/adr/0003-e2ee-roots-of-trust.md#platform-feasibility)
for required OS, library, webview, signing and hardware probes.

### Native device continuity · 2026-12-17

The [shared host](../apps/filament-client-desktop/src-tauri/src/runtime.rs)
pins the exact MLS credential and rotation sequence outside the database.
Tests substitute a valid key at the same sequence, roll back the database
and directory together, interrupt platform writes on both sides of a
rotation and attempt to upload obsolete KeyPackages. A SQLCipher fault test
reopens the database after a failed checkpoint write and verifies that the
old state and retry record survived together.

These checks cover the local signer while the platform binding survives.
A server can still omit a same-root roster change. The client needs
independent release and revocation evidence before protected admission.

### Remaining implementation and qualification

1. Extend [package verification](../apps/filament-client-desktop/tools/verify-package.mjs)
   and the native [runtime](../apps/filament-client-desktop/src-tauri/src/runtime.rs).
   Verify release metadata against keys distributed independently of the
   Filament operator. Cover target, artifact digest, bundled assets, security
   version floor, expiry, key rotation and revocation. Enforce rollback
   protection across update, restore and reinstall. Keep auto-update disabled
   until the complete path passes.
2. Establish trust through the OS or another independently trusted verifier.
   A process checking its own hash cannot bootstrap this guarantee. Specify
   which measurements each platform enforces at launch, what changes invalidate
   them, and how keys become unavailable after failure. Evaluate remote
   evidence independently on each required target, including ordinary
   consumer and managed installations. For attested admissions verify
   the chain, freshness, measurement policy and device-key binding. Block
   unreviewed configurations and reject attempts to negotiate weaker checks.
   Attestation has a time-of-check limit
   ([RFC 9334 §10](https://www.rfc-editor.org/rfc/rfc9334.html#section-10)).
3. Extend the existing root rotation and pairing flows with authenticated,
   monotonic device roster revisions. Bind identity, device key, status and
   predecessor. Reject stale certificates on Add, Welcome, history transfer,
   backup restore and external recovery. A device that held a copy of the
   identity root may be able to certify more devices. Require a reviewed root
   replacement and peer re-verification path for suspected root compromise.
4. Separate verified contacts and trust pins from server friendship rows.
   Require evidence from both identities for mutual friendship. Use an
   isolated self-device MLS group for private synchronized preferences and
   contact state after revocation works. Membership in that group cannot
   independently authorize device enrollment.

**Exit** — run installed-package tests for tampered assets, rollback, revoked
release, unavailable verifier, copied evidence and stale device lists. Test
that a restored backup cannot lower any trusted revision or resurrect a
revoked device. Verify platform key custody and IPC isolation on each shipping
target. Keep the [packaging gates](PLAN_E2EE_IMPL.md#phase-55--packaged-cross-platform-clients).

## 6D — Authenticate guild governance and persist decisions

- [ ] Define typed genesis, policy revision and transition objects. Bind the
      deployment, guild ID, founding key, schema version, preceding digest,
      monotonic revision, signer and exact operation. Cover membership, bans,
      ownership, role positions and grants, channel mode and ACLs, moderator
      rules, channel-to-group binding and explicitly admitted devices.
- [ ] Derive the next state from the authenticated predecessor in native Rust.
      Validate the signer's active credential, scope, target rank and delegation
      limits under the **prior** policy. Check the resulting owner, moderator
      and audience invariants. Validate every effect of compound changes.
      Separate the administrator authorizing a change from the device carrying
      out an authorized MLS update. Administration alone need not grant keys.
- [ ] Define how an authorized administrator reviews and signs the exact
      change in a verified client. Treat web-based edits as untrusted requests
      until independently approved. Bind the confirmation to the displayed
      scope, target and prior revision. Never expose a generic signing command.
- [ ] Add versioned, strictly bounded DTOs in [filament-protocol](../crates/filament-protocol/src/e2ee.rs).
      The server stores signed transitions and bounded checkpoints, projects
      them into existing permission tables and retains all transactional guards.
      Apply authenticated revision preconditions and idempotent retries.
      Gateway events only wake a bounded fetch. Missing predecessors suspend
      the affected scope until a validated checkpoint and chain are available.
- [ ] Protect private-channel metadata. Specify which claims each verifier
      needs, including proof that no relevant deny or revocation was omitted.
      Start with complete bounded inputs for authorized verifiers. Block
      unsupported policies until a reviewed selective-disclosure design exists.
- [ ] Pin verified revisions and predecessor digests locally. Reject rollback
      and quarantine conflicting successors. A server-selected winner cannot
      resolve conflicting signed histories. Preserve ordinary signed
      succession. Separately review the [owner-loss proposal](../docs/adr/0003-e2ee-roots-of-trust.md#recovery-after-owner-loss).
      Test preauthorization, collusion, competing intents, one-time policy
      consumption and the absence of automatic key or history access.

**Exit** — replay identical fixtures through the native evaluator and server
projection. Cross-guild substitution, missing denies, unauthorized promotions,
duplicate revisions and substituted founders must leave trusted state intact.
Verify permission parity against real PostgreSQL and the existing UI fixtures.

## 6E — Bind policy to MLS and enforce it on receipt

Keep one MLS group per encrypted channel even when two rosters currently
match. Give a private thread its own group when its readers differ. Preserve
two-user and group DMs as separate purposes. Add typed audience variants and
versioned native checkpoints for guild channels, calls and personal state.

1. **Commit to the applicable policy.** Prototype a required MLS group context
   extension containing purpose, scope, policy revision and digest. Keep ACLs
   and sensitive state outside public handshakes. Verify the pinned OpenMLS
   revision supports creating, validating, persisting and recovering the
   extension. Preserve required capabilities and existing external-sender
   restrictions. Current commit validation rejects extra proposals. Allow only
   the reviewed transition shapes in the new profile
   ([RFC 9420 §12.1.7](https://www.rfc-editor.org/rfc/rfc9420.html#section-12.1.7)).
   Advance the affected channel's policy commitment on a write-only change
   even when its roster stays constant. Track the last applied guild revision
   per channel and block affected operations until the new binding is durable.
2. **Verify before releasing keys.** Before creating an Add or Welcome,
   validate the target KeyPackage, exact device, current read grant and
   authorized admission. A recipient rejecting a bad commit cannot undo a
   Welcome already disclosed. On join, independently verify the invitation,
   signed policy, GroupInfo signer, full resulting roster and group binding.
   A new member cannot verify the preceding Commit directly
   ([RFC 9420 §12.4.3.1](https://www.rfc-editor.org/rfc/rfc9420.html#section-12.4.3.1)).
3. **Use one validation path.** Check local staging, incoming proposals and
   commits, referenced proposals, rebases, Welcome, external commits, restored
   checkpoints and rejoin against the same policy. Authenticate proposer,
   authorizer and committer separately. Deny external Adds. A server-signed
   Remove can prompt reconciliation only when independently authorized.
   Validate voluntary leaves and device revocations by their own authority.
4. **Commit atomically.** Stage changes in isolated state. Match every declared
   effect to the authenticated MLS delta before merge, including entries with
   no declared membership change. Persist only the accepted prefix, policy,
   MLS state, reconciliation status and retry records together. Acknowledge
   after durable success. A rejection must leave the live and restored group
   at the last accepted epoch.
5. **Reconcile every affected leaf.** Mark groups blocked as soon as a verified
   read loss is known, including queued sends and media. Compute the whole
   device delta. Batch only within reviewed bounds. Recompute remaining
   removals at each new epoch and revalidate after races. Resume each group
   only when its complete roster matches authorization. Preserve delivery of
   the final eviction commit without requiring the target's cooperation.
6. **Enforce write permissions on receipt.** Bind application operations to
   authenticated sender, group, epoch and policy. Check create, reply, edit,
   delete, pin, reaction and attachment permissions before display, indexing,
   notifications or history export. Reject stale live events under the
   approved epoch policy. Keep historical records tied to their original
   verified policy. Reject unauthorized content without permanently blocking
   the next valid sender generation.

**Exit** — read-only members can decrypt. Their unauthorized writes have no
user-visible effect. A revoked user with retained pre-removal state cannot
decrypt a new epoch even if the server supplies every subsequent ciphertext.
Test a legitimate remaining reader as a positive control. Verify two-user
channel bootstrap and the final-peer departure policy separately from DM
minimums. Exercise multi-device removal, concurrent changes and restart.

## 6F — Prove freshness and handle partitions

Keep the latest authenticated guild, device and group checkpoints across
restarts. A higher revision number alone cannot establish a valid successor.
Evaluate the [three-of-four design](../docs/adr/0003-e2ee-roots-of-trust.md#why-three-of-four)
with one faulty operator. Verify consensus finality and direct publication
when the Filament operator drops all traffic. Distinguish pending intent,
durable quorum confirmation and completed MLS eviction. Test split views,
failure during reconfiguration and loss of quorum. Run the [load trials](../docs/adr/0003-e2ee-roots-of-trust.md#load-and-outage-trials)
before approving the 30-second and 5-second windows.

| Native state | Permitted behavior |
| --- | --- |
| Verified and fresh | Permit only operations authorized by the current bound policy and epoch |
| Known read loss or missing transition | Stop affected sends, attachments and media immediately. Continue verified repair traffic |
| Freshness expired, clock unreliable or proof unavailable | Suspend protected live operations. Permit previously verified local history only with trusted execution and applicable local retention |
| Conflicting checkpoints or epoch views | Quarantine the group, warn the user and require verified recovery. Never select the highest epoch automatically |
| Locally revoked device or failed execution verification | Lock keys, terminate active protected sessions and require authorized recovery |

Verify freshness at use, including outbox retry, reconnect, resume from sleep
and ongoing calls. A server timestamp, a local restart or a successful HTTP
response cannot renew it. Include directory transparency with independent
checkpoint comparison before automatic identity discovery. Compare MLS epoch
authenticators privately through an independent authenticated path. A mismatch
establishes divergent views and may require investigation to identify the cause
([RFC 9750 §5.2](https://www.rfc-editor.org/rfc/rfc9750.html#section-5.2)).

**Exit** — with a controlled clock, isolate one honest sender before revocation.
Show exactly how long stale operations remain possible, then prove sends and
media stop by the approved deadline even when no proposal arrives. Repeated
old responses, witness outage, restore and clock rollback cannot extend it.
Recover only after continuity, policy, roster and freshness all validate.

## 6G — Gate calls, migration and release

**Media.** Create a fresh MLS group per call with only admitted, participating
devices. Require authenticated join intent and current call permissions. Bind
the call instance, channel, identities, tracks and exporter context. Verify
the full roster on Welcome and every transition. Stop publication during
uncertain membership and rekey on joins, leaves and revocations. Use a
separate group for a narrower screen-share audience. Preserve scoped LiveKit
tokens, manual subscriptions and platform probes. Evaluate the shared-key
bridge against [RFC 9605](https://www.rfc-editor.org/rfc/rfc9605.html#section-7.2)
with interoperability, replay, nonce uniqueness, reconnect and rotation tests.
Symmetric frame protection cannot authenticate individual speakers against
insiders. Keep any feature requiring that guarantee disabled until reviewed.
Media readiness remains independent of messaging readiness.

**Migration.** Use additive migrations after the existing v32 baseline.
Introduce the reviewed read permission without reinterpreting existing bits.
Preserve plaintext behavior. Require explicit verified bootstrap and a fresh
group for legacy channels lacking authenticated bindings. Never silently
convert an existing roster, expand access, relabel old history or break the
immutable channel mapping. Use a new channel when necessary. Older clients
must report unsupported capability. Rollback disables new protected operations
while preserving pins and encrypted history. It cannot restore weaker trust
rules or enable plaintext fallback.

**Release sequence.** Run fixtures first, then an isolated test deployment,
then an opt-in packaged pilot with independently verified roots. Require the
applicable 6A–6F gates, migration tests, per-target installed artifact evidence
and external security review before production. Keep platform calls separately
disabled until media passes. Defer larger groups, optional history commitments
and post-quantum migration to reviewed follow-ups. Sender gaps and history
commitments cannot prove complete delivery of a withheld tail.

## Regression suite and release evidence

| Fixture | Required observation |
| --- | --- |
| Valid member, unauthorized role change or unapproved new device | No protected action, Welcome disclosure or trusted-state mutation |
| Valid metadata with omitted membership effect, rejected final entry after a valid prefix | Only the valid prefix survives in memory, on disk and in acknowledgments |
| Two devices lose access in the same epoch across two channels | No intervening send while any unauthorized leaf remains in that channel |
| One of three clients misses a ban and receives an old signed policy | Suspension by the freshness bound, then validated catch-up or continued quarantine |
| Two accepted-looking histories, same group and epoch | Independent comparison detects divergence. Server acknowledgment cannot repair it |
| Device removed, old backup restored, valid old certificate presented | No re-enrollment, recovery, history transfer or media key access from stale proof |
| Unauthorized call participant or eligible channel member absent from the call | No call keys. Existing members rekey and reject stale media |
| Oversized proof, cyclic history, duplicate event, interrupted persistence, exhausted queue | Bounded work, no partial privilege grant, safe retry or explicit failure |

Retain the [protocol caps](../crates/filament-protocol/src/e2ee.rs), including
100 users, 200 leaves, 164 channel overrides, 64 KiB per Commit, Welcome or
GroupInfo, and mailbox pages of at most 50 entries and 256 KiB of blobs.
Measure encoded size at the transport boundary. Before adding endpoints, fix
and test upper bounds on proof sizes, revisions per fetch, verification work,
pending groups, fanout, retries, timeouts and per-IP, user and device rates.
Reject over-budget work before expensive verification. Never log keys,
plaintext, raw evidence or private rosters.

Each implementation PR must include its relevant positive and negative tests.
Run the [workspace CI gates](../.github/workflows/ci.yml) and
[security gates](../.github/workflows/security.yml), including a real isolated
PostgreSQL run with `FILAMENT_TEST_DATABASE_URL` set. Require the
[channel mode](../apps/filament-server/tests/postgres_e2ee_channel_mode.rs)
and [identity and eviction](../apps/filament-server/tests/postgres_e2ee_identity.rs)
suites to execute. Add native state-machine, protocol fixture, crash-recovery
and packaged-client tests. Repeat installation and downgrade probes for each
target. Record any skipped target as unavailable.

Update the [threat model](../docs/THREAT_MODEL.md), [security contract](../docs/SECURITY.md),
protocol, API, gateway manifest and platform matrix with each implemented
behavior. Resolve the [proposed framing amendment](../docs/adr/0003-e2ee-roots-of-trust.md#scope-and-existing-decisions)
before choosing a public extension. Follow [AGENTS.md §9](../AGENTS.md)
for any new crypto dependency, token or event compatibility change, privileged
Tauri API, unsafe Rust, SFU replacement or relaxation of limits.
