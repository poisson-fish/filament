use super::*;
use tuf::{
    crypto::{Ed25519PrivateKey, PrivateKey},
    metadata::{
        RootMetadataBuilder, SnapshotMetadataBuilder, TargetDescription, TargetsMetadataBuilder,
        TimestampMetadataBuilder,
    },
};

const TARGET: PackageTarget = PackageTarget::MacArm;
const MANIFEST: &[u8] = include_bytes!("manifest.fixture.json");

type Keys = [Ed25519PrivateKey; 3];

fn keys() -> Keys {
    std::array::from_fn(|_| {
        Ed25519PrivateKey::from_pkcs8(&Ed25519PrivateKey::pkcs8().unwrap()).unwrap()
    })
}

fn root(keys: &Keys, version: u32, previous: &[Ed25519PrivateKey]) -> Vec<u8> {
    let mut builder = RootMetadataBuilder::new()
        .version(version)
        .root_threshold(2)
        .targets_threshold(2)
        .timestamp_key(keys[0].public().clone())
        .snapshot_key(keys[1].public().clone());
    for key in keys {
        builder = builder
            .root_key(key.public().clone())
            .targets_key(key.public().clone());
    }
    let mut signed = builder.signed::<Pouf1>(&keys[0]).unwrap();
    signed.add_signature(&keys[1]).unwrap();
    for key in previous {
        signed.add_signature(key).unwrap();
    }
    signed.to_raw().unwrap().as_bytes().to_vec()
}

struct Fixture {
    timestamp: Vec<u8>,
    snapshot: Vec<u8>,
    targets: Vec<u8>,
}

impl Fixture {
    fn bundle(&self) -> ReleaseMetadata<'_> {
        ReleaseMetadata {
            successors: &[],
            timestamp: &self.timestamp,
            snapshot: &self.snapshot,
            targets: &self.targets,
        }
    }

    fn new(
        keys: &Keys,
        version: u32,
        security: u64,
        revoked: bool,
        bytes: &[u8],
        lifetime: i64,
    ) -> Self {
        use std::collections::HashMap;
        let now = i64::try_from(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs(),
        )
        .unwrap();
        let custom = HashMap::from([
            ("issued_at".to_owned(), now.into()),
            ("security_version".to_owned(), security.into()),
            ("revoked".to_owned(), revoked.into()),
        ]);
        let target = TargetDescription::from_slice_with_custom(bytes, HASHES, custom).unwrap();
        let expiry = time::OffsetDateTime::from_unix_timestamp(now + lifetime)
            .unwrap()
            .format(&time::format_description::well_known::Rfc3339)
            .unwrap();
        let builder = TargetsMetadataBuilder::new()
            .version(version)
            .expires(expiry.parse().unwrap());
        let mut targets = if bytes.is_empty() {
            builder
        } else {
            builder.insert_target_description(TARGET.path().unwrap(), target)
        }
        .signed::<Pouf1>(&keys[0])
        .unwrap();
        targets.add_signature(&keys[1]).unwrap();
        let snapshot = SnapshotMetadataBuilder::from_targets(&targets, HASHES)
            .unwrap()
            .version(version)
            .signed::<Pouf1>(&keys[1])
            .unwrap();
        let timestamp = TimestampMetadataBuilder::from_snapshot(&snapshot, HASHES)
            .unwrap()
            .version(version)
            .signed::<Pouf1>(&keys[0])
            .unwrap();
        Self {
            timestamp: timestamp.to_raw().unwrap().as_bytes().to_vec(),
            snapshot: snapshot.to_raw().unwrap().as_bytes().to_vec(),
            targets: targets.to_raw().unwrap().as_bytes().to_vec(),
        }
    }
}

#[test]
fn signed_package_rejects_changed_measurement_rollback_and_withdrawal_after_restart() {
    let keys = keys();
    let anchor = root(&keys, 1, &[]);
    let mut floor = ReleaseFloor::provision(TARGET, &anchor, 5).unwrap();
    let manifest = std::env::var_os("FILAMENT_TEST_MACOS_MANIFEST")
        .map_or_else(|| MANIFEST.to_vec(), |file| std::fs::read(file).unwrap());
    let release = Fixture::new(&keys, 1, 6, false, &manifest, 3600);
    let mut saved = Vec::new();
    floor
        .verify(&anchor, &release.bundle(), &manifest, |bytes| {
            saved = bytes.to_vec();
            Ok(())
        })
        .unwrap();
    let mut restored = ReleaseFloor::restore(TARGET, &saved).unwrap();
    assert!(ReleaseFloor::restore(PackageTarget::Windows, &saved).is_err());
    assert!(ReleaseFloor::restore(TARGET, &[]).is_err());
    let mut changed = manifest.clone();
    changed[0] ^= 1;
    assert_eq!(
        restored.verify(&anchor, &release.bundle(), &changed, |_| Ok(())),
        Err(ReleaseError::Mismatch)
    );
    let downgrade = Fixture::new(&keys, 2, 5, false, &manifest, 3600);
    assert_eq!(
        restored.verify(&anchor, &downgrade.bundle(), &manifest, |_| Ok(())),
        Err(ReleaseError::Rollback)
    );
    let revoked = Fixture::new(&keys, 3, 6, true, &manifest, 3600);
    assert_eq!(
        restored.verify(&anchor, &revoked.bundle(), &manifest, |bytes| {
            saved = bytes.to_vec();
            Ok(())
        }),
        Err(ReleaseError::Revoked)
    );
    let mut restored = ReleaseFloor::restore(TARGET, &saved).unwrap();
    assert_eq!(
        restored.verify(&anchor, &release.bundle(), &manifest, |_| Ok(())),
        Err(ReleaseError::Rollback)
    );
    let reissue = Fixture::new(&keys, 4, 6, false, &manifest, 3600);
    assert_eq!(
        restored.verify(&anchor, &reissue.bundle(), &manifest, |_| Ok(())),
        Err(ReleaseError::Rollback)
    );
}

#[test]
fn rotation_requires_both_thresholds_exact_successor_and_durable_write() {
    let old = keys();
    let new = keys();
    let anchor = root(&old, 1, &[]);
    let mut floor = ReleaseFloor::provision(TARGET, &anchor, 1).unwrap();
    let release = Fixture::new(&new, 2, 2, false, MANIFEST, 3600);
    for bad in [root(&new, 2, &old[..1]), root(&new, 3, &old[..2])] {
        let bundle = ReleaseMetadata {
            successors: &[&bad],
            ..release.bundle()
        };
        assert!(floor
            .verify(&anchor, &bundle, MANIFEST, |_| panic!())
            .is_err());
    }
    let next = root(&new, 2, &old[..2]);
    let bundle = ReleaseMetadata {
        successors: &[&next],
        ..release.bundle()
    };
    floor
        .verify(&anchor, &bundle, MANIFEST, |_| Ok(()))
        .unwrap();
    assert_eq!(
        floor.verify(&anchor, &bundle, MANIFEST, |_| panic!()),
        Err(ReleaseError::Rollback)
    );
    assert_eq!(
        floor.verify(&next, &release.bundle(), MANIFEST, |_| Err(
            ReleaseError::Unavailable
        )),
        Err(ReleaseError::Unavailable)
    );
    let retired = Fixture::new(&old, 3, 3, false, MANIFEST, 3600);
    assert!(floor
        .verify(&next, &retired.bundle(), MANIFEST, |_| panic!())
        .is_err());
}

#[test]
fn mixed_expired_oversized_and_noncanonical_metadata_fail_closed() {
    let keys = keys();
    let anchor = root(&keys, 1, &[]);
    let mut floor = ReleaseFloor::provision(TARGET, &anchor, 1).unwrap();
    let fresh = Fixture::new(&keys, 1, 1, false, MANIFEST, 3600);
    let mut mixed = Fixture::new(&keys, 1, 2, false, MANIFEST, 3600);
    mixed.targets.clone_from(&fresh.targets);
    let mut garbage = Fixture::new(&keys, 1, 1, false, MANIFEST, 3600);
    garbage.timestamp.push(b' ');
    for bad in [
        mixed,
        garbage,
        Fixture::new(&keys, 1, 1, false, MANIFEST, -1),
        Fixture::new(&keys, 1, 1, false, MANIFEST, MAX_LIFETIME + 1),
    ] {
        assert!(floor
            .clone()
            .verify(&anchor, &bad.bundle(), MANIFEST, |_| Ok(()))
            .is_err());
    }
    let oversized = ReleaseMetadata {
        timestamp: &vec![0; MAX_ROLE_BYTES + 1],
        ..fresh.bundle()
    };
    assert!(floor
        .verify(&anchor, &oversized, MANIFEST, |_| panic!())
        .is_err());
    floor.checked_at = i64::MAX;
    assert_eq!(
        floor.verify(&anchor, &fresh.bundle(), MANIFEST, |_| panic!()),
        Err(ReleaseError::Rollback)
    );
}

#[test]
fn signed_omission_retires_the_previous_version() {
    let keys = keys();
    let anchor = root(&keys, 1, &[]);
    let mut floor = ReleaseFloor::provision(TARGET, &anchor, 1).unwrap();
    for (v, bytes, result) in [
        (1, MANIFEST, Ok(())),
        (2, &[][..], Err(ReleaseError::Revoked)),
        (3, MANIFEST, Err(ReleaseError::Rollback)),
    ] {
        let release = Fixture::new(&keys, v, 2, false, bytes, 3600);
        assert_eq!(
            floor.verify(&anchor, &release.bundle(), MANIFEST, |_| Ok(())),
            result
        );
        floor = ReleaseFloor::restore(TARGET, &floor.encode().unwrap()).unwrap();
    }
}

#[test]
fn signed_target_must_match_the_closed_packaging_contract() {
    let keys = keys();
    let anchor = root(&keys, 1, &[]);
    for (pointer, bad) in [
        ("/web_bundle/file_count", 4097.into()),
        ("/web_bundle/sha256", "missing".into()),
        ("/artifacts/0/path", "macos/../bad.app/".into()),
        ("/artifacts/1/bytes", 0.into()),
        ("/architecture", "x86_64".into()),
        ("/local_execution", "qualified".into()),
        ("/remote_application_code_allowed", true.into()),
        ("/artifacts", serde_json::json!([])),
    ] {
        let mut manifest: serde_json::Value = serde_json::from_slice(MANIFEST).unwrap();
        *manifest.pointer_mut(pointer).unwrap() = bad;
        let bytes = serde_json::to_vec(&manifest).unwrap();
        let release = Fixture::new(&keys, 1, 2, false, &bytes, 3600);
        let mut floor = ReleaseFloor::provision(TARGET, &anchor, 1).unwrap();
        assert_eq!(
            floor.verify(&anchor, &release.bundle(), &bytes, |_| Ok(())),
            Err(ReleaseError::Mismatch)
        );
    }
}

#[test]
#[ignore = "requires an OS credential store and uses a disposable account"]
fn os_credential_preserves_withdrawal_and_rejects_silent_reprovisioning() {
    use crate::continuity::ReleaseCheckpoint;
    let account = filament_core::DeviceId::new().to_string();
    let entry = || keyring::Entry::new("com.filament.test.release", &account).unwrap();
    let open = || ReleaseCheckpoint::disposable(TARGET, entry());
    let keys = keys();
    let anchor = root(&keys, 1, &[]);
    let initial = ReleaseFloor::provision(TARGET, &anchor, 1).unwrap();
    let good = Fixture::new(&keys, 1, 1, false, MANIFEST, 3600);
    let revoked = Fixture::new(&keys, 2, 1, true, MANIFEST, 3600);
    let check = |f: &Fixture| open().verify(&anchor, &f.bundle(), MANIFEST);
    assert_eq!(check(&good), Err(ReleaseError::Unavailable));
    open().provision(&initial).unwrap();
    let first = check(&good);
    let withdrawal = check(&revoked);
    let reprovision = open().provision(&initial);
    let stale = check(&good);
    entry().delete_credential().unwrap();
    assert_eq!(first, Ok(()));
    assert_eq!(withdrawal, Err(ReleaseError::Revoked));
    assert_eq!(reprovision, Err(ReleaseError::Unavailable));
    assert_eq!(stale, Err(ReleaseError::Rollback));
    assert_eq!(check(&good), Err(ReleaseError::Unavailable));
}
