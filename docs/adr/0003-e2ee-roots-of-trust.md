# ADR 0003 — Trust decisions for encrypted guild channels

**Phase 6B · Direction approved on 2026-12-16 · Implementation review open**

A device must verify its running software, its own identity, the authority
for the channel and the actual MLS audience before sending. A known
revocation stops affected use immediately. If the operator hides a committed
revocation, the proposed maximum ages for independent evidence are **30
seconds for messages** and **5 seconds for admissions and media**.

| Maintainer decision | Next evidence needed |
| --- | --- |
| Require macOS, Windows, Linux, iOS and Android | Verify installed builds on all five. Evaluate peer attestation separately on each platform |
| Remove reliance on a single witness | Test a three-of-four quorum under delay, partitions, conflicting responses and key changes |
| Allow owners to preauthorize administrator recovery | Review a two-of-three approval policy with separate acceptance by the successor |
| Retain the proposed time limits for testing | Measure load, latency and outages on installed clients before release |

The quorum sizes are design candidates. The [local fixtures](../../crates/filament-core/src/encrypted_channel/tests/trust.rs)
use assumed authenticated inputs. No target qualifies for protected guilds
yet. [6C–6G](../../plans/PLAN_E2EE_HOSTILE_SERVER.md) cover implementation,
review and release evidence.

## Scope and existing decisions

Assume the operator controls accounts, TLS termination for Filament, storage,
delivery, mirrors and signaling. Members can act maliciously with genuine
credentials. We trust independently provisioned platform and release roots,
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

### Local execution

Provision a trusted installer or OS verifier independently of Filament. Pin
an offline release root with a two-of-three threshold held by separate
custodians. Follow [The Update Framework client workflow](https://theupdateframework.github.io/specification/latest/)
for root, timestamp, snapshot and targets metadata. Require each successive
root version to satisfy both old and new thresholds. Check expiry with
trusted time, platform, architecture, package digest, bundled UI, approved
native dependencies, verifier policy and a monotonic security version floor.
Check the release and revocation policy at launch. Require signed freshness
metadata with a lifetime of at most 24 hours and refresh before expiry.
Replaying the same metadata cannot extend that deadline. This separate
window bounds exposure to a withdrawn build. A local hash or package
signature alone cannot establish which code runs.

The OS or an independent verifier must enforce code integrity from launch
through key use. Cover the Rust host, loaded libraries, webview runtime,
bundled assets, debug/injection policy and update path. Recheck before
unlock, on resume, on code or policy change and before protected use.
Invalidate handles, stop media and pending releases, clear transient secrets
and close the store on failure. A renderer may request a typed operation.
It cannot select a verifier, supply a verdict, access evidence or sign bytes.

Keep the highest verified versions outside restorable application data.
After reinstall or loss of the protected record, require independent current
floors and fresh enrollment before reopening protected state. Revoke a
compromised delegate through its parent, raise the floor and requalify
affected installations. Loss of the root threshold or platform trust requires
an independent clean install with replacement anchors and credential recovery.
Do not accept an in-band reset signed only by a suspect root.

### Platform feasibility

All five [packaged targets](../../apps/filament-client-desktop/platform-support.json)
are required. The assessment below uses vendor documentation. The last
column lists what Filament still needs to demonstrate on real installations.
No individual signal establishes end-to-end control of the running client.

| Target | Evidence available to investigate | Required probe and gap |
| --- | --- | --- |
| macOS 15, Apple silicon and Intel | [Hardened Runtime and library validation](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.security.cs.disable-library-validation). [App Attest is unavailable on Mac](https://developer.apple.com/documentation/devicecheck/dcappattestservice/issupported). [Managed Device Attestation](https://support.apple.com/en-euro/guide/security/sec8a37b4cb2/web) covers Apple silicon Macs only | Verify host, loaded libraries, WKWebView, bundle and Keychain on both architectures. A managed device assertion cannot establish coverage for ordinary Macs or Intel |
| Supported Windows 11 x86-64 | [Device Health Attestation](https://learn.microsoft.com/en-us/windows/security/operating-system-security/system-security/protect-high-value-assets-by-controlling-the-health-of-windows-10-based-devices) covers measured boot. [App Control](https://learn.microsoft.com/en-us/windows/security/threat-protection/windows-defender-application-control/select-types-of-rules-to-create) governs binary trust | Test enforced policy, MSI, WebView2 updates, assets and Credential Manager. Boot measurements alone cannot identify the active app or its MLS key |
| Ubuntu 24.04 x86-64 | [Linux IMA and TPM quotes](https://keylime.readthedocs.io/en/latest/user_guide/runtime_ima.html) can support remote file measurements under an installed policy | Check loader, WebKitGTK, assets, Secret Service and both deb and AppImage paths. Establish which files are measured and which are enforced. Test missing TPM or policy |
| iOS 17+ arm64 | [App Attest](https://developer.apple.com/documentation/devicecheck/validating-apps-that-connect-to-your-server) provides an app instance key and assertions over challenged requests on supported devices | Test signed device app and IPA, WKWebView, Keychain, replay and reinstall. Demonstrate how a separate App Attest key binds to the certified MLS key |
| Android API 33+ arm64 | [Play Integrity verdicts](https://developer.android.com/google/play/integrity/verdicts) and [request binding](https://developer.android.com/google/play/integrity/standard) cover recognized builds. [Keystore attestation](https://developer.android.com/privacy-and-security/security-key-attestation) describes a particular key | Test Play and direct APK distribution separately, native libraries, WebView and key binding. Check chain, security level and revocation. Do not assume Play recognition for a self-hosted build |

Require tamper, rollback, key denial and installed upgrade tests. Browsers,
debug builds and simulators cannot qualify. The iOS simulator remains useful
for CI. Both mobile platforms require signed packages and physical devices.
Keep automatic updates and calls subject to their own release gates.

### Peer execution

**Local verification is mandatory.** Peer attestation answers a separate
question about another device. Defer a universal peer requirement until
the five platform probes establish coverage, privacy costs, latency,
provider availability and support for self-hosted distribution. No platform
is approved to bypass an evidence requirement.

The 6C investigation must record what each verifier can actually attest.
Test enrollment, each admission including a sibling device, rejoin, recovery,
direct key or history transfer and call entry. In all cases require independent
identity verification, certified key possession, current device eligibility
and explicit authorization. Pin the reviewed evidence policy in the release
policy and guild genesis. Enforce the stricter applicable requirement.
An unreviewed platform, unknown policy or missing required evidence keeps
the operation unavailable. The operator and device cannot negotiate down.
Any future profile without remote attestation needs explicit review and must
disclose that peers cannot verify remote execution.

For an attested admission, an independent verifier checks the platform
chain, measurements and revocations against versioned endorsement roots
from the release policy. Require a fresh result bound to the relying party,
deployment, purpose, scope, user, device, certified MLS signing key, accepted
release and policy versions and a single-use unpredictable challenge. Verify
possession and platform binding of the key. Reject copied evidence, wrong
audiences and stale measurements. Require age below 30 seconds from challenge
issuance and a separate fresh authorization check at disclosure.
[RFC 9334 §10](https://www.rfc-editor.org/rfc/rfc9334.html#section-10)
describes the limitations of time-of-check evidence.

Record the admission policy and version. Recheck continued eligibility and
revocations for every live action. An offline member may retain admission
while eligible. There is no continuous assurance of remote execution.
Rotate verifier roots through the release policy. Withdrawal or compromise
invalidates affected results and blocks use until reappraisal or verified
eviction. Keep raw evidence and stable hardware identifiers out of the guild,
witnesses, logs and UI. The verifier can correlate requests or go offline.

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
| Read previously verified, retained local history | No witness check | Require trusted local execution, intact local pins and retention checks. Hide records with uncertain expiry |
| Fetch and validate repair material, apply a verified restriction, lock or erase local secrets | No witness check | Permit bounded repair without granting access, issuing new secrets or clearing a block |

Refresh active messaging views after 15 seconds and active calls after
2 seconds. Allow one outstanding round per scope, at most four parallel
requests and a single 2-second timeout for the entire round. A failed
refresh never extends an earlier valid window. Consume each challenge once.
Discard live evidence on restart, restore, reconnect, sleep, clock uncertainty
or rollback. Verify the deadline again before
irreversible work. A known denial, missing predecessor or pending eviction
takes precedence immediately. Failed local execution or local revocation
locks keys, including history. Missing required peer evidence denies
admission. Unsupported or unknown operations stay disabled.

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
- [ ] Review each platform's evidence policy, the release threshold, witness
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
- [ ] Qualify installed targets in 6C. Test authenticated replay in 6D,
      all MLS transitions in 6E, and actual partitions, witness faults,
      restore, crashes and clock failures in 6F. Require independent review,
      migration rehearsals and separate call qualification in 6G.
