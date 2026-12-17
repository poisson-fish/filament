# ADR 0003 — Trust decisions for encrypted guild channels

**Phase 6B · Direction approved on 2026-12-16 · Client qualification amended on 2026-12-17**

Qualify packaged clients through CI and user testing. Before sending,
each client must verify its own identity, the authority for the channel
and the actual MLS audience. A known
revocation stops affected use immediately. If the operator hides a committed
revocation, the proposed maximum ages for independent evidence are **30
seconds for messages** and **5 seconds for admissions and media**.

| Maintainer decision | Next evidence needed |
| --- | --- |
| Require macOS, Windows, Linux, iOS and Android | Pass package CI and record user testing on all five. Assess peer attestation separately |
| Remove reliance on a single witness | Test a three-of-four quorum under delay, partitions, conflicting responses and key changes |
| Allow owners to preauthorize administrator recovery | Review a two-of-three approval policy with separate acceptance by the successor |
| Retain the proposed time limits for testing | Measure load, latency and outages on installed clients before release |

The quorum sizes are design candidates. The [local fixtures](../../crates/filament-core/src/encrypted_channel/tests/trust.rs)
use assumed authenticated inputs. Protected guilds remain disabled pending
separate authorization and freshness work. [6C–6G](../../plans/PLAN_E2EE_HOSTILE_SERVER.md) cover implementation,
review and release evidence.

## Scope and existing decisions

Assume the operator controls accounts, TLS termination for Filament, storage,
delivery, mirrors and signaling. Members can act maliciously with genuine
credentials. We trust the installed client, its OS, release signing roots,
the identities verified by users and a quorum of independently operated
witnesses for current ordering. A compromised recipient can retain plaintext.
A hostile operator can always interrupt service.

This design proposes amendments to [ADR 0001](0001-e2ee-mls-openmls.md) for protected
guilds and their calls. It keeps OpenMLS, suite `0x0003`, ULIDs, device-bound
keys and browser exclusion. [ADR 0002](0002-packaged-client-platforms.md)
governs packaging with its dated iOS amendment. Existing DM behavior
stays unchanged.

- Follow the [implemented framing](../../crates/filament-e2ee/src/conversation.rs).
  Application data uses `PrivateMessage`. Signed proposals and commits use
  `PublicMessage`. Keep private policy, attestation and identifiers beyond
  those required by MLS out of public extensions. Review metadata leakage
  before binding any policy commitment.
- Keep the [current bounds](../../crates/filament-protocol/src/e2ee.rs) of
  2–100 users, 200 leaves and 100 devices per user. The earlier 5,000-leaf
  target is a benchmark. Maintain separate groups for channels and calls.
- A server Remove proposal can prompt verification. Require independent
  authority for its effect. Reject external Adds. A valid MLS signature
  authenticates a signer whose authority the client must still establish.

## Which code may handle keys?

### Client qualification

**Decision of 2026-12-17.** CI and user testing are sufficient to qualify
each packaged client. This replaces the earlier execution and mobile
hardware requirements. A simulator or emulator is acceptable for both
automated and user testing. No separate hardware report is required.

Use the [five-platform CI check](../../.github/workflows/ci.yml) and the
[user test checklist](../../apps/filament-client-desktop/README.md#user-testing)
for the same candidate revision. Record the build, environment, checks
performed, outcome and unresolved defects. Rerun affected checks after a
fix. A missing run or untested platform leaves qualification pending.

The installed OS, native host, libraries and webview are part of the trusted
endpoint. Test results cover the builds and environments exercised. They
cannot detect a process modified after testing or establish what a remote
peer runs. Compromised endpoints can expose plaintext and keys. Keep this
limitation explicit when describing protection against a hostile server.

### Platform feasibility

All five [packaged targets](../../apps/filament-client-desktop/platform-support.json)
are required. Record differences between CI and the supported environment.

| Target | CI coverage | User testing |
| --- | --- | --- |
| macOS 15, Apple silicon and Intel | Build both architectures, launch from a mounted DMG and reject a changed sealed resource | Check installation, Keychain and WKWebView |
| Supported Windows 11 x86-64 | Install and start the MSI on a Windows Server runner | Check Windows 11, WebView2 and Credential Manager |
| Ubuntu 24.04 x86-64 | Install the Debian package and launch a separate AppImage copy | Check both formats, WebKitGTK and Secret Service |
| iOS 17+ arm64 | Install, restart and reinstall the app in the arm64 simulator | Check WKWebView and Keychain in the simulator or on a device |
| Android API 33+ arm64 | Inspect arm64 APK and AAB, then install, restart and reinstall an x86-64 emulator APK | Check WebView and Keystore in the emulator or on a device |

### Release and key safeguards

Keep production packages signed and verify the artifact, target, bundled
UI and update metadata. Retain rollback protection. Keep automatic updates
disabled until the update path passes review. For updates, retain the
proposed offline two-of-three release root and [TUF metadata workflow](https://theupdateframework.github.io/specification/latest/).
Verify successive root versions under both thresholds, expiry using trusted
time, revocation and the highest accepted security version. The proposed
24-hour metadata lifetime cannot be extended by replay. Protect version
floors across restore and require a trusted recovery path after their loss.
Never accept an in-band reset signed only by a suspect key.

Keep platform key custody, encrypted local storage, bounded native IPC,
bundled assets and the prohibition on remote application code. A renderer
cannot supply an eligibility verdict or arbitrary bytes to sign. CI and
test reports grant no keys, admission, messaging or media privileges.

### Peer execution

Assess peer attestation separately for each platform. It is outside the
baseline client qualification decision. Always check identity, possession
of the certified device key, current eligibility and authorization for
admission, recovery and key transfers. A passing build or a self-reported
client version cannot establish these facts.

If a future reviewed policy requires peer attestation, pin that requirement
in the release policy and guild genesis. Reject missing, copied, stale or
downgraded evidence. Verify the platform chain and revocations, and bind the
result to a fresh single-use challenge, purpose, deployment, scope, user,
device and certified MLS signing key. Retain the proposed challenge age
below 30 seconds and the separate five-second admission check. Keep raw
evidence and hardware identifiers out of the guild, witnesses, logs and UI.
Review privacy, availability and self-hosted distribution before adoption.

## Who can authorize a change?

1. **Verify first contact.** Compare the complete deployment, user ID and root
   fingerprint over an independent authenticated channel or in person. Pin the
   result in native storage. Require explicit verification for a changed root.
   An account login, friendship row, directory entry or QR supplied solely by
   the operator cannot establish identity. Keep automatic discovery disabled
   until audited inclusion, consistency and independent checkpoint comparison
   all work.
2. **Pin genesis.** Independently verify the founder and the fingerprint of
   the founder-authorized initial record, via a verified invitation or direct
   comparison. Bind deployment, guild, schema, founder root, initial owner,
   initial policy, peer requirements, optional recovery policy and complete
   witness configuration. Require the founder's signature and eligibility
   at creation. Verify genesis as the first log entry, then replay through
   the current owner even if the founder has left. Reject any other genesis
   for that scope. Bootstrap legacy guilds explicitly, with fresh groups.
   Import no server roster or historical authority.
3. **Replay authority.** Starting at genesis, verify each exact successor,
   predecessor digest, actor, device status, scope and effect under the prior
   policy. Check [6A](../../crates/filament-core/src/encrypted_channel.rs)
   against complete grants, denies, admissions and leaves. Read eligibility
   alone never releases a Welcome. Confirm the exact change in the verified
   native client. A web request has no signing authority.
4. **Transfer ownership.** Require the current owner and independently
   verified successor to sign the same transfer and acceptance, bound to
   both roots, guild, predecessor and next revision. Verify active devices
   and commit both approvals atomically. Pending acceptance conveys no power.
   Owner loss freezes ordinary governance. Only a valid preauthorized
   recovery can preserve the guild without the owner's signature.

A device certificate must also appear in the current root-authorized device
history. Require a unique device ID and key, a proven predecessor and an
eligible approving device for subsequent enrollments. Retire old keys and
tombstone removed devices. Reconcile every affected group. A replacement
requires separate approval even after pairing, restore or external recovery.

[QR pairing](../../crates/filament-e2ee/src/pairing.rs) can copy the root
secret. Treat loss of a root-bearing device as possible root compromise.
For routine rotation verify the [existing dual signatures and sequence](../../crates/filament-e2ee/src/identity.rs),
reverify the new pin and re-enroll devices. For suspected compromise freeze
the old identity, independently verify a fresh root on clean devices, revoke
old authorizations and rebuild affected groups. An old signature or backup
cannot prove continuity in that case. Apply the owner-loss rule to an
affected owner. Restore never lowers a trusted revision or renews freshness.

### Recovery after owner loss

Propose an opt-in recovery policy. Keep it disabled until separate security
and cryptographic review. Ordinary transfers still require both parties.

1. While control is intact, the verified owner names three distinct trusted
   administrators by pinned user and root, records their consent and commits
   the recovery policy through the normal witnessed history. Exclude the
   owner. A server role never designates a trustee. Bind the policy to this
   ownership term. Changing it requires a new owner-authorized revision
   before an incident. Never install or replace trustees during a freeze.
2. For loss, require **two of the three** preauthorized identities to approve
   the same replacement, plus independent acceptance by a verified eligible
   successor outside that set. Use individual approvals, without splitting
   or reconstructing any private key. Bind purpose, deployment, guild,
   policy and owner term, exact predecessor, next revision, old and new
   identities and roots, unique request and expiry. Count each identity once.
   Recheck current eligibility, device authorization and unrevoked pins at
   adoption. Reject stale, expired, duplicate or mixed requests.
3. Require fresh witness consensus on that exact successor transition. Race
   ordinary transfer and recovery against the same predecessor so only one
   can succeed. Notify members, consume the policy and retire the old owner's
   authority atomically. Suspend affected sends until every old owner leaf
   is removed and the new policy is bound. The successor must separately
   qualify for channel access and designate a new recovery set.
4. Trustees cannot read history, obtain keys, change witnesses or grant
   channel access through recovery. Two colluding trustees and a willing
   successor could seize governance. Disclose this risk at setup. Suspicion
   of forged history, compromised anchors or broken continuity prevents
   recovery in place. If the policy is absent or unusable and no ordinary
   transfer is possible, require independently verified new genesis and
   fresh groups. There is no server override.

## How does an isolated client learn about revocation?

Use one pinned set of **four independently operated witnesses** per
protected deployment. Each verifies and durably records authorized changes.
Clients require **three matching confirmations** for the same committed
state. A founder selects the set and each client independently verifies its
configuration version, operator identities, keys and endpoints at genesis.
Require distinct administration, custody, hosting and recovery control from
one another and from Filament. Multiple URLs under common control count as
one operator. Self-hosters may use outside operators. No Filament-operated
central service is required. A deployment without enough independent
operators cannot qualify under this proposal.

### Why three of four?

| Candidate | One unavailable operator | One dishonest operator |
| --- | --- | --- |
| One witness | Stops renewal | Can conceal changes |
| Two of three | Can renew | Two quorums can intersect only at the dishonest signer |
| Three of four | Three remaining witnesses can renew if they agree | Any two quorums share at least two members, including at least one honest member under the fault assumption |

Assume at most one faulty operator in total. Network partitions can still
halt progress. The overlap argument requires honest replicas to persist
their decisions and never certify conflicting histories. A vote count alone
does not implement consensus. Require an independently reviewed Byzantine
fault tolerant replication system with durable finality, linearizable reads,
view changes and safe reconfiguration. See [Castro and Liskov](https://www.usenix.org/conference/osdi-99/practical-byzantine-fault-tolerance).
[Transparency log cosigning](https://c2sp.org/tlog-witness%40v1.1.0)
checks consistency but cannot by itself ensure direct publication or current
reads. Keep the service disabled until a suitable implementation is reviewed.

### Write and read protocol

1. **Publish directly.** Submit the same authorized operation and expected
   predecessor heads to the pinned set independently of Filament. The
   replicated service validates prior authority and commits one atomic
   transition across affected logs. Keep one append-only history per
   identity, guild and group. All participants use this same set. A device
   revocation advances identity history even while groups are offline.
   A group entry binds purpose, group, epoch, policy revision, roster
   commitment and chosen Commit. Clients verify MLS privately. An invalid
   winning Commit suspends the group.
2. **Define effectiveness.** A change takes effect at durable consensus
   finality. Require three distinct matching confirmations of the finalized
   operation and heads before reporting success. A timeout leaves pending
   work blocked. Query for inclusion or retry the identical operation
   idempotently. Revalidate concurrent losing intents against the committed
   predecessor. A ban applies before eviction finishes. Old keys are excluded
   only on converged later epochs. An uncommitted intent has no global bound.
3. **Read directly.** Start one bounded round over pinned [TLS 1.3](https://www.rfc-editor.org/rfc/rfc8446.html#section-8)
   without early data, redirects or caching. Send one unpredictable challenge
   to the four witnesses in parallel. Require a linearizable committed view
   and three distinct signatures matching the same configuration, challenge,
   session, purpose, scope, prior heads, finality reference and complete set
   of current guild, group and relevant identity heads. Include candidates
   and current leaves. Never combine partial answers across rounds or scopes.
   Discard duplicates, unknown signers and stale responses. One dissenting
   response cannot override a valid quorum. A verified conflict between two
   finalized histories triggers quarantine even if a newer quorum responds.
4. **Check continuity and completeness.** Pin log identity, size, root and
   last accepted revision for each scope. Use a reviewed implementation of
   [RFC 9162 §2.1](https://www.rfc-editor.org/rfc/rfc9162.html#section-2.1)
   inclusion and consistency proofs. Verify the latest entry at index
   `size - 1` in each nonempty log. Equal sizes require identical roots.
   Growth requires a consistency proof and replay of every missing transition
   from the pinned predecessor. Inclusion alone cannot prove currency, and
   consistency cannot prove authority. Verify the exact set of required heads
   again against the resulting policy. Reject omissions, duplicates and
   unrelated scopes. Requery if the set changes while catching up.
5. **Adopt atomically.** Compare the complete authorized roster, policy
   commitment and selected Commit with staged MLS state. Persist the
   verified prefix, high-water marks, pending restrictions and MLS state
   together before any acknowledgment or release. If a newer authenticated
   head lacks a body, persist a separate block and observed head. Keep the
   accepted prefix unchanged. A restart cannot clear the block.
   Release only a winning Welcome after checking its exact recipients again.
   A fresh response about a divergent or unreconciled group grants no access.

Each operator learns relationships, timing and governance data required
to validate changes. Four operators expand that exposure. Never send them
application content, raw attestation, MLS secrets or epoch authenticators.
Decline policies that cannot disclose this metadata safely. More than one
faulty operator can defeat the assumptions. Compare checkpoints and
[MLS epoch authenticators](https://www.rfc-editor.org/rfc/rfc9420.html#section-8.7)
privately between verified peers at the same scope and epoch over an
[independent path](https://www.rfc-editor.org/rfc/rfc9750.html#section-5.2).

Rotate a witness key or change operators only through reviewed consensus
reconfiguration. Require owner approval, separate old and new quorums over
the same handoff and final heads, independent pin verification and durable
retirement of the old configuration. Preserve all floors. Never mix
configurations, shrink the quorum on failure or replace a lost quorum
through owner recovery.

Quarantine conflicting certified successors, certified rollback, broken
consistency or mismatched epoch authenticators durably. Block dependent
groups and preserve evidence for investigation. Resume only after explicit
review of a unique extension of the pinned history. If quorum is permanently
lost or continuity cannot be established, require a new verified genesis
and groups. Never choose the highest reported revision as a repair.

### Maximum age at use

These are proposed upper bounds for an otherwise authorized action. Measure
elapsed time from **first dispatch in the round**, including network delay and
verification, using a trusted monotonic clock. Expire at equality. Apply the
earliest applicable deadline, including existing stricter limits. Never add
clock skew, retries or an outage grace period.

| Action | Maximum age of the independent snapshot | On expiry |
| --- | --- | --- |
| Post, edit, react, delete, pin, issue notifications, display or index new events, upload or download attachments, retry queued work | 30 s | Suspend live processing and recheck at each release or chunk |
| Change authority, enroll, pair, admit, Add, release or accept a Welcome, commit, recover, restore, export or transfer history or keys | 5 s | Require a new operation-bound check for each attempt and before disclosure |
| Join a call, derive or install media keys, publish, subscribe or continue rendering media | 5 s | Stop the media path at the deadline, discard queued frames and require fresh checks before resuming |
| Read previously verified, retained local history | No witness check | Require valid device credentials, intact local pins and retention checks. Hide records with uncertain expiry |
| Fetch and validate repair material, apply a verified restriction, lock or erase local secrets | No witness check | Permit bounded repair without granting access, issuing new secrets or clearing a block |

Refresh active messaging views after 15 seconds and active calls after
2 seconds. Allow one outstanding round per scope, at most four parallel
requests and a single 2-second timeout for the entire round. A failed
refresh never extends an earlier valid window. Consume each challenge once.
Discard live evidence on restart, restore, reconnect, sleep, clock uncertainty
or rollback. Verify the deadline again before
irreversible work. A known denial, missing predecessor or pending eviction
takes precedence immediately. Invalid local credentials or local revocation
lock keys, including history. An adopted peer policy must deny admission
when its required evidence is missing. Unsupported or unknown operations stay disabled.

For example, suppose a sender dispatches separate messaging and media checks
at second 0 and receives both at second 1. A ban becomes effective just
afterward. An isolated sender stops messaging by second 30 and media by second 5.
Learning of the ban at second 2 stops both then. An old response replayed at
second 29 buys no time. The bound applies to new local use. It
cannot retract ciphertext, keys or plaintext already disclosed.

### Load and outage trials

For one active scope, 200 devices polling four witnesses every 15 seconds
produce about 53 requests per second across the set. At two-second media
refresh the same device count produces 400 per second. These are estimates
before replies, proof transfer, replication or retries. Synchronizing all
clients creates a burst of 800 requests. Bound concurrent scopes, distribute
refreshes earlier within the budget and coalesce identical local demand.

The [controlled clock test](../../crates/filament-core/src/encrypted_channel/tests/trust/witnesses.rs)
models staggered dispatch, one unavailable witness and then loss of quorum
for 2, 20 and 200 devices. All simulated clients stopped at their original
deadlines. This establishes no installed throughput or latency measurements.

In 6F exercise 2, 20 and 200 leaves, multiple channels, mobile sleep and
handoff, simultaneous reconnects, one unavailable witness, a slow third
response, two unavailable witnesses and a partition during revocation.
Record p50, p95 and p99 round latency, verification CPU, bandwidth, battery
cost and suspended time. Measure the interval from finalized revocation to
the last protected use. Fail the trial on any action at or beyond expiry,
renewal without quorum or use after known loss. Missing the two-second
round budget must fail closed. Tune load and scheduling within the limits.

## Review and implementation gates

- [x] Record the five required targets and the decision to investigate peer
      evidence, independent witnesses and preauthorized recovery.
- [ ] Review any proposed peer policy, the release threshold, witness
      implementation and quorum assumptions, recovery authority and measured
      deadlines before enabling the corresponding capabilities.
- [ ] Before any signed format, review canonical bytes, domain separation by
      object and purpose, versions, exact identifiers, bounded decoding,
      positive and rejection vectors, and fail-closed behavior for unknown,
      duplicate, trailing and noncanonical data. Use vetted implementations.
      This ADR introduces no wire object, dependency or privileged command.
- [ ] Before networking, cap encoded proof sizes, chain lengths, verification
      work, concurrent scopes, fanout, retries and rates per IP, identity and
      device. Keep the [existing transport limits](../../plans/PLAN_E2EE_HOSTILE_SERVER.md#regression-suite-and-release-evidence).
      Reject incomplete or over-budget evidence before granting any capability.
- [ ] Pass CI and user testing on all five targets in 6C. Test replay in 6D,
      all MLS transitions in 6E, and actual partitions, witness faults,
      restore, crashes and clock failures in 6F. Require independent review,
      migration rehearsals and separate call qualification in 6G.
