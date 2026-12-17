//! Offline package review. No network transport, IPC command, updater or key unlock.
//! The caller supplies an independent anchor and a fresh measurement from verify-package.

use std::{
    collections::HashSet,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tuf::{
    crypto::{HashAlgorithm, SignatureScheme},
    metadata::{
        Metadata, MetadataDescription, MetadataPath, RawSignedMetadata,
        RawSignedMetadataSetBuilder, RootMetadata, TargetPath,
    },
    pouf::Pouf1,
    Database,
};

const MAX_ROLE_BYTES: usize = 64 * 1024;
const MAX_ROOT_UPDATES: usize = 16;
const MAX_FLOOR_BYTES: usize = 2048;
const MAX_LIFETIME: i64 = 86_400;
const HASHES: &[HashAlgorithm] = &[HashAlgorithm::Sha256];

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ReleaseError {
    #[error("invalid or expired release metadata")]
    Invalid,
    #[error("release history conflict or rollback")]
    Rollback,
    #[error("release revoked or missing")]
    Revoked,
    #[error("package does not match signed target")]
    Mismatch,
    #[error("release checkpoint unavailable")]
    Unavailable,
}

impl From<tuf::Error> for ReleaseError {
    fn from(_: tuf::Error) -> Self {
        Self::Invalid
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PackageTarget {
    MacArm,
    MacIntel,
    Ubuntu,
    Windows,
    Android,
    Ios,
}

impl PackageTarget {
    pub(super) fn names(self) -> (&'static str, &'static str) {
        match self {
            Self::MacArm => ("macos", "aarch64"),
            Self::MacIntel => ("macos", "x86_64"),
            Self::Ubuntu => ("linux", "x86_64"),
            Self::Windows => ("windows", "x86_64"),
            Self::Android => ("android", "aarch64"),
            Self::Ios => ("ios", "aarch64"),
        }
    }

    fn path(self) -> Result<TargetPath, ReleaseError> {
        let (os, arch) = self.names();
        Ok(TargetPath::new(format!(
            "filament/{os}/{arch}/manifest-v2.json"
        ))?)
    }
}

/// Complete offline TUF update, starting immediately after the independently pinned root.
pub struct ReleaseMetadata<'a> {
    pub successors: &'a [&'a [u8]],
    pub timestamp: &'a [u8],
    pub snapshot: &'a [u8],
    pub targets: &'a [u8],
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Head {
    version: u32,
    digest: [u8; 32],
}

impl Head {
    fn new(version: u32, bytes: &[u8]) -> Self {
        Self {
            version,
            digest: Sha256::digest(bytes).into(),
        }
    }

    fn check(self, next: Self) -> Result<(), ReleaseError> {
        if next.version < self.version
            || (next.version == self.version && self.digest != next.digest)
        {
            return Err(ReleaseError::Rollback);
        }
        Ok(())
    }
}

/// Store independently from the application, update mirror, `SQLCipher` and backups.
/// Never infer first use from a missing checkpoint.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReleaseFloor {
    schema: u8,
    target: PackageTarget,
    root: Head,
    roles: Option<[Head; 3]>,
    minimum: u64,
    accepted: Option<[u8; 32]>,
    checked_at: i64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReleasePolicy {
    security_version: u64,
    issued_at: i64,
    revoked: bool,
}

fn bounded<M: Metadata>(bytes: &[u8]) -> Result<RawSignedMetadata<Pouf1, M>, ReleaseError> {
    if bytes.is_empty() || bytes.len() > MAX_ROLE_BYTES {
        return Err(ReleaseError::Invalid);
    }
    let raw = RawSignedMetadata::<Pouf1, M>::new(bytes.to_vec());
    let parsed = raw.parse_untrusted()?;
    let signatures = parsed.signatures();
    if !(1..=6).contains(&signatures.len())
        || signatures
            .iter()
            .map(tuf::crypto::Signature::key_id)
            .collect::<HashSet<_>>()
            .len()
            != signatures.len()
        || parsed.to_raw()?.as_bytes() != bytes
    {
        return Err(ReleaseError::Invalid);
    }
    Ok(raw)
}

fn check_root(root: &RootMetadata) -> Result<(), ReleaseError> {
    let distinct =
        |keys: Vec<_>| keys.len() == 3 && keys.into_iter().collect::<HashSet<_>>().len() == 3;
    if root.root().threshold() != 2
        || root.targets().threshold() != 2
        || root.root().key_ids().len() != 3
        || root.targets().key_ids().len() != 3
        || !distinct(
            root.root_keys()
                .map(tuf::crypto::PublicKey::as_bytes)
                .collect(),
        )
        || !distinct(
            root.targets_keys()
                .map(tuf::crypto::PublicKey::as_bytes)
                .collect(),
        )
        || root.keys().len() > 12
        || root
            .keys()
            .values()
            .any(|k| k.scheme() != &SignatureScheme::Ed25519)
    {
        return Err(ReleaseError::Invalid);
    }
    Ok(())
}

impl ReleaseFloor {
    /// Explicit offline provisioning only. The independent minimum must survive reinstalls.
    ///
    /// # Errors
    /// Rejects malformed or under-signed anchors and zero security floors.
    pub fn provision(
        target: PackageTarget,
        anchor: &[u8],
        minimum: u64,
    ) -> Result<Self, ReleaseError> {
        let db = Database::from_trusted_root(&bounded(anchor)?)?;
        check_root(db.trusted_root())?;
        if minimum == 0 {
            return Err(ReleaseError::Invalid);
        }
        Ok(Self {
            schema: 1,
            target,
            root: Head::new(db.trusted_root().version(), anchor),
            minimum,
            roles: None,
            accepted: None,
            checked_at: 0,
        })
    }

    /// # Errors
    /// A missing or damaged native record requires independent recovery.
    pub fn restore(target: PackageTarget, record: &[u8]) -> Result<Self, ReleaseError> {
        if record.is_empty() || record.len() > MAX_FLOOR_BYTES {
            return Err(ReleaseError::Unavailable);
        }
        let floor: Self = serde_json::from_slice(record).map_err(|_| ReleaseError::Unavailable)?;
        if floor.schema != 1
            || floor.target != target
            || floor.minimum == 0
            || floor.root.version == 0
            || floor.checked_at < 0
            || floor.roles.is_none() != (floor.checked_at == 0)
            || floor
                .roles
                .is_some_and(|roles| roles.iter().any(|role| role.version == 0))
            || floor.encode()? != record
        {
            return Err(ReleaseError::Unavailable);
        }
        Ok(floor)
    }

    /// # Errors
    /// Fails if the checkpoint exceeds the native credential budget.
    pub fn encode(&self) -> Result<Vec<u8>, ReleaseError> {
        let bytes = serde_json::to_vec(self).map_err(|_| ReleaseError::Unavailable)?;
        if bytes.len() > MAX_FLOOR_BYTES {
            return Err(ReleaseError::Unavailable);
        }
        Ok(bytes)
    }

    /// Verify a newly measured manifest and persist each authenticated advance before use.
    /// The native caller must serialize writers and durably replace the checkpoint.
    ///
    /// # Errors
    /// Missing metadata, rollback, revocation, mismatched bytes and storage faults block use.
    pub fn verify(
        &mut self,
        current_root: &[u8],
        bundle: &ReleaseMetadata<'_>,
        measurement: &[u8],
        mut persist: impl FnMut(&[u8]) -> Result<(), ReleaseError>,
    ) -> Result<(), ReleaseError> {
        let now = i64::try_from(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|_| ReleaseError::Unavailable)?
                .as_secs(),
        )
        .map_err(|_| ReleaseError::Unavailable)?;
        if now < self.checked_at {
            return Err(ReleaseError::Rollback);
        }
        if bundle.successors.len() > MAX_ROOT_UPDATES
            || current_root.len() > MAX_ROLE_BYTES
            || measurement.len() > MAX_ROLE_BYTES
        {
            return Err(ReleaseError::Invalid);
        }
        if self.root.digest != <[u8; 32]>::from(Sha256::digest(current_root)) {
            return Err(ReleaseError::Rollback);
        }
        let mut db = Database::from_trusted_root(&bounded(current_root)?)?;
        if db.trusted_root().version() != self.root.version {
            return Err(ReleaseError::Rollback);
        }
        check_root(db.trusted_root())?;
        for successor in bundle.successors {
            db.update_root(&bounded(successor)?)?;
            check_root(db.trusted_root())?;
            // Do not re-enable a retired root when downstream metadata is missing.
            self.root = Head::new(db.trusted_root().version(), successor);
            persist(&self.encode()?)?;
        }
        let set = RawSignedMetadataSetBuilder::new()
            .timestamp(bounded(bundle.timestamp)?)
            .snapshot(bounded(bundle.snapshot)?)
            .targets(bounded(bundle.targets)?)
            .build();
        db.update_metadata(&set)?;
        let timestamp = db.trusted_timestamp().ok_or(ReleaseError::Invalid)?;
        let snapshot = db.trusted_snapshot().ok_or(ReleaseError::Invalid)?;
        let targets = db.trusted_targets().ok_or(ReleaseError::Invalid)?;
        // The offline Database API leaves download length and hash verification to us.
        if timestamp.snapshot()
            != &MetadataDescription::from_slice(bundle.snapshot, snapshot.version(), HASHES)?
            || snapshot.meta().get(&MetadataPath::targets())
                != Some(&MetadataDescription::from_slice(
                    bundle.targets,
                    targets.version(),
                    HASHES,
                )?)
            || !targets.delegations().roles().is_empty()
        {
            return Err(ReleaseError::Invalid);
        }
        let heads = [
            Head::new(timestamp.version(), bundle.timestamp),
            Head::new(snapshot.version(), bundle.snapshot),
            Head::new(targets.version(), bundle.targets),
        ];
        if let Some(previous) = self.roles {
            for (old, new) in previous.into_iter().zip(heads) {
                old.check(new)?;
            }
        }
        self.roles = Some(heads);
        self.checked_at = now;
        // A newer signed withdrawal must survive restart even if no package can run.
        let verdict = self.check_target(targets, measurement, now);
        persist(&self.encode()?)?;
        verdict
    }

    fn check_target(
        &mut self,
        targets: &tuf::metadata::TargetsMetadata,
        measurement: &[u8],
        now: i64,
    ) -> Result<(), ReleaseError> {
        let Some(description) = targets.targets().get(&self.target.path()?) else {
            // Advance only once for a missing previously accepted package.
            if self.accepted.is_some() {
                self.minimum = self.minimum.checked_add(1).ok_or(ReleaseError::Invalid)?;
                self.accepted = None;
            }
            return Err(ReleaseError::Revoked);
        };
        let policy: ReleasePolicy = serde_json::from_value(
            serde_json::to_value(description.custom()).map_err(|_| ReleaseError::Invalid)?,
        )
        .map_err(|_| ReleaseError::Invalid)?;
        let expires = targets.expires().timestamp();
        if policy.security_version == u64::MAX
            || policy.issued_at > now
            || expires <= now
            || expires
                .checked_sub(policy.issued_at)
                .is_none_or(|age| age > MAX_LIFETIME)
        {
            return Err(ReleaseError::Invalid);
        }
        let digest: [u8; 32] = description
            .hashes()
            .get(&HashAlgorithm::Sha256)
            .ok_or(ReleaseError::Invalid)?
            .value()
            .try_into()
            .map_err(|_| ReleaseError::Invalid)?;
        if policy.security_version < self.minimum {
            return Err(ReleaseError::Rollback);
        }
        if policy.revoked {
            self.minimum = policy
                .security_version
                .checked_add(1)
                .ok_or(ReleaseError::Invalid)?;
            self.accepted = None;
            return Err(ReleaseError::Revoked);
        }
        if policy.security_version == self.minimum && self.accepted.is_some_and(|old| old != digest)
        {
            return Err(ReleaseError::Rollback);
        }
        self.minimum = policy.security_version;
        self.accepted = Some(digest);
        if description.length() != measurement.len() as u64
            || digest != <[u8; 32]>::from(Sha256::digest(measurement))
        {
            return Err(ReleaseError::Mismatch);
        }
        let manifest: Manifest =
            serde_json::from_slice(measurement).map_err(|_| ReleaseError::Mismatch)?;
        manifest.verify(self.target)
    }
}

// Keep this closed schema aligned with tools/verify-package.mjs. Signed bytes are
// still hostile input. No path from this record is ever opened.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    schema_version: u8,
    platform: String,
    architecture: String,
    qualification_policy: String,
    local_execution: String,
    peer_attestation: String,
    update_artifacts_enabled: bool,
    remote_application_code_allowed: bool,
    web_bundle: WebBundle,
    artifacts: Vec<Artifact>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WebBundle {
    file_count: usize,
    bytes: u64,
    sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Artifact {
    path: String,
    kind: String,
    bytes: u64,
    sha256: String,
}

fn digest_hex(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

impl Manifest {
    fn verify(&self, target: PackageTarget) -> Result<(), ReleaseError> {
        let (os, arch) = target.names();
        let formats: &[(&str, &str, &str)] = match target {
            PackageTarget::MacArm | PackageTarget::MacIntel => {
                &[("app", "macos/", ".app/"), ("dmg", "dmg/", ".dmg")]
            }
            PackageTarget::Ubuntu => &[
                ("deb", "deb/", ".deb"),
                ("appimage", "appimage/", ".AppImage"),
            ],
            PackageTarget::Windows => &[("msi", "msi/", ".msi")],
            PackageTarget::Android => &[("apk", "apk/", ".apk"), ("aab", "bundle/", ".aab")],
            PackageTarget::Ios => &[("app", "", ".app/"), ("ipa", "", ".ipa")],
        };
        if self.platform != os
            || self.architecture != arch
            || self.schema_version != 2
            || self.qualification_policy != "ci_and_user_testing"
            || self.local_execution != "unqualified"
            || self.peer_attestation != "unreviewed"
            || self.remote_application_code_allowed
            || self.update_artifacts_enabled
            || !(1..=4096).contains(&self.web_bundle.file_count)
            || !(1..=128 * 1024 * 1024).contains(&self.web_bundle.bytes)
            || !digest_hex(&self.web_bundle.sha256)
            || self.artifacts.len() != formats.len()
        {
            return Err(ReleaseError::Mismatch);
        }
        for (artifact, &(kind, prefix, suffix)) in self.artifacts.iter().zip(formats) {
            let path = &artifact.path;
            let name = path
                .trim_end_matches('/')
                .rsplit('/')
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase();
            if artifact.kind != kind
                || !path.starts_with(prefix)
                || !path.ends_with(suffix)
                || path.len() > 512
                || path.contains(['\\', ':'])
                || path.chars().any(char::is_control)
                || path
                    .trim_end_matches('/')
                    .split('/')
                    .any(|part| matches!(part, "" | "." | ".."))
                || (target == PackageTarget::Android
                    && (!name.contains("release") || name.contains("debug")))
                || !(16..=1024 * 1024 * 1024).contains(&artifact.bytes)
                || !digest_hex(&artifact.sha256)
            {
                return Err(ReleaseError::Mismatch);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
