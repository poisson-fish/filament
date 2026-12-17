//! Native-only, single-writer checkpoints. No IPC entrypoint, network input or
//! automatic provisioning. A lost credential requires independent recovery.
//! Platform credentials alone cannot detect a rollback of the entire endpoint.

use filament_core::UserId;
use filament_e2ee::{DeviceRoster, LocalKeyStore, LocalStoreId, RosterError, RosterPin, StoreKey};
use keyring::Entry;
use sha2::{Digest, Sha256};
use std::sync::Mutex;

use crate::release::{PackageTarget, ReleaseError, ReleaseFloor, ReleaseMetadata};

static WRITER: Mutex<()> = Mutex::new(());
const MAX_PIN: usize = 1024;

fn replace(entry: &Entry, bytes: &[u8]) -> Result<(), ()> {
    entry.set_secret(bytes).map_err(|_| ())?;
    if entry.get_secret().map_err(|_| ())? != bytes {
        return Err(());
    }
    Ok(())
}

fn install(entry: &Entry, bytes: &[u8]) -> Result<(), ()> {
    match entry.get_secret() {
        Err(keyring::Error::NoEntry) => replace(entry, bytes),
        _ => Err(()),
    }
}

/// A release checkpoint is independent of any deployment, session or database.
pub struct ReleaseCheckpoint {
    target: PackageTarget,
    entry: Entry,
}

impl ReleaseCheckpoint {
    /// # Errors
    /// Fails when the platform store cannot be opened.
    pub fn open(target: PackageTarget) -> Result<Self, ReleaseError> {
        let (os, arch) = target.names();
        let entry = Entry::new("com.filament.release.v1", &format!("{os}-{arch}"))
            .map_err(|_| ReleaseError::Unavailable)?;
        Ok(Self { target, entry })
    }

    #[cfg(test)]
    pub(crate) fn disposable(target: PackageTarget, entry: Entry) -> Self {
        Self { target, entry }
    }

    /// Install an independently supplied checkpoint at initial setup or recovery.
    /// Never call this in response to a read error or with a mirror-supplied record.
    ///
    /// # Errors
    /// Existing, malformed or unavailable credentials fail closed.
    pub fn provision(&self, independent: &ReleaseFloor) -> Result<(), ReleaseError> {
        let _guard = WRITER.lock().map_err(|_| ReleaseError::Unavailable)?;
        let record = independent.encode()?;
        ReleaseFloor::restore(self.target, &record)?;
        install(&self.entry, &record).map_err(|()| ReleaseError::Unavailable)
    }

    /// Verify new offline evidence with the surviving platform floor.
    ///
    /// # Errors
    /// Rejects missing state, invalid metadata, rollback and failed writes.
    pub fn verify(
        &self,
        current_root: &[u8],
        bundle: &ReleaseMetadata<'_>,
        measurement: &[u8],
    ) -> Result<(), ReleaseError> {
        let _guard = WRITER.lock().map_err(|_| ReleaseError::Unavailable)?;
        let record = self
            .entry
            .get_secret()
            .map_err(|_| ReleaseError::Unavailable)?;
        ReleaseFloor::restore(self.target, &record)?.verify(
            current_root,
            bundle,
            measurement,
            |bytes| replace(&self.entry, bytes).map_err(|()| ReleaseError::Unavailable),
        )
    }
}

/// Bound to one native owner, deployment and subject. Never include the root or
/// revision in the lookup key, or substitution could select an empty slot.
pub struct RosterJournal {
    entry: Entry,
    key: StoreKey,
    deployment: [u8; 32],
    subject: UserId,
}

impl RosterJournal {
    /// # Errors
    /// Rejects invalid scopes or an unavailable native store.
    pub fn open(
        owner: LocalStoreId,
        deployment: [u8; 32],
        subject: UserId,
    ) -> Result<Self, RosterError> {
        if deployment == [0; 32] {
            return Err(RosterError::Invalid);
        }
        let digest = Sha256::new()
            .chain_update(owner.credential_account().as_bytes())
            .chain_update(deployment)
            .chain_update(subject.to_string().as_bytes())
            .finalize();
        let name = format!("roster:v1:{digest:x}");
        Ok(Self {
            entry: Entry::new("com.filament.roster.v1", &name)
                .map_err(|_| RosterError::Unavailable)?,
            key: StoreKey::new(name).map_err(|_| RosterError::Invalid)?,
            deployment,
            subject,
        })
    }

    /// Bootstrap only from a separately authenticated head and matching prefix.
    ///
    /// # Errors
    /// Existing state, wrong scopes, or an incomplete write block use.
    pub fn provision(
        &self,
        store: &dyn LocalKeyStore,
        independent: RosterPin,
        history: &[u8],
    ) -> Result<(), RosterError> {
        let _guard = WRITER.lock().map_err(|_| RosterError::Unavailable)?;
        let roster = DeviceRoster::restore(independent, history)?;
        self.check_scope(&roster)?;
        let bytes = encode_pin(independent)?;
        install(&self.entry, &bytes).map_err(|()| RosterError::Unavailable)?;
        store
            .store(self.key.clone(), history.to_vec())
            .map_err(|_| RosterError::Unavailable)
    }

    fn check_scope(&self, roster: &DeviceRoster) -> Result<(), RosterError> {
        if roster.identity().user_id != self.subject || roster.pin().deployment() != self.deployment
        {
            return Err(RosterError::Conflict);
        }
        Ok(())
    }

    fn read(&self, store: &dyn LocalKeyStore) -> Result<DeviceRoster, RosterError> {
        let bytes = self
            .entry
            .get_secret()
            .map_err(|_| RosterError::Unavailable)?;
        if bytes.len() > MAX_PIN {
            return Err(RosterError::Invalid);
        }
        let pin = serde_json::from_slice(&bytes).map_err(|_| RosterError::Invalid)?;
        if encode_pin(pin)? != bytes {
            return Err(RosterError::Invalid);
        }
        let history = store
            .load(&self.key)
            .map_err(|_| RosterError::Unavailable)?;
        let roster = DeviceRoster::restore(pin, &history)?;
        self.check_scope(&roster)?;
        Ok(roster)
    }

    /// Read the pinned prefix for a serialized operation. Do not cache this
    /// snapshot as a freshness assertion or reuse it after any roster update.
    ///
    /// # Errors
    /// Missing, rolled back, malformed or conflicting state blocks access.
    pub fn load(&self, store: &dyn LocalKeyStore) -> Result<DeviceRoster, RosterError> {
        let _guard = WRITER.lock().map_err(|_| RosterError::Unavailable)?;
        self.read(store)
    }

    /// Advance the independent pin first. An interrupted database write leaves
    /// a detectable mismatch. Recovery must supply the exact signed prefix.
    ///
    /// # Errors
    /// Rejects invalid successors and any failure to persist either record.
    pub fn advance(&self, store: &dyn LocalKeyStore, proof: &[u8]) -> Result<(), RosterError> {
        let _guard = WRITER.lock().map_err(|_| RosterError::Unavailable)?;
        let mut current = self.read(store)?;
        let head = current.apply(proof)?;
        replace(&self.entry, &encode_pin(head)?).map_err(|()| RosterError::Unavailable)?;
        store
            .store(self.key.clone(), current.history().to_vec())
            .map_err(|_| RosterError::Unavailable)
    }
}

fn encode_pin(pin: RosterPin) -> Result<Vec<u8>, RosterError> {
    let bytes = serde_json::to_vec(&pin).map_err(|_| RosterError::Invalid)?;
    if bytes.len() > MAX_PIN {
        return Err(RosterError::Invalid);
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{OsStoreKeyProvider, SqlCipherKeyStore};
    use filament_core::DeviceId;
    use filament_e2ee::{MlsDevice, RootIdentityKey};

    struct Cleanup(Vec<Entry>);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            for entry in &self.0 {
                let _ = entry.delete_credential();
            }
        }
    }

    #[test]
    #[ignore = "requires a working OS credential store, uses unique disposable accounts"]
    fn os_credential_survives_reopen_and_detects_database_rollback() {
        let user = UserId::new();
        let id = LocalStoreId::new(user, DeviceId::new());
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.db");
        let db = || SqlCipherKeyStore::open(&path, &id, &OsStoreKeyProvider).unwrap();
        let journal = || RosterJournal::open(id, [9; 32], user).unwrap();
        let _cleanup = Cleanup(vec![
            journal().entry,
            Entry::new("com.filament.desktop.e2ee-store", &id.credential_account()).unwrap(),
        ]);
        let root = RootIdentityKey::generate();
        let device = MlsDevice::generate(user, id.device_id(), &root).unwrap();
        let roster = DeviceRoster::bootstrap([9; 32], &root, &device).unwrap();
        let store = db();
        assert!(journal().load(&store).is_err());
        journal()
            .provision(&store, roster.pin(), roster.history())
            .unwrap();
        drop(store);
        let store = db();
        assert!(journal().load(&store).unwrap().permits(&device));
        journal()
            .advance(
                &store,
                &roster.revoke(&root, &device, id.device_id()).unwrap(),
            )
            .unwrap();
        drop(store);
        let store = db();
        assert!(!journal().load(&store).unwrap().permits(&device));
        assert!(journal()
            .provision(&store, roster.pin(), roster.history())
            .is_err());
        store
            .store(journal().key, roster.history().to_vec())
            .unwrap();
        assert!(journal().load(&store).is_err());
        journal().entry.delete_credential().unwrap();
        assert!(journal().load(&store).is_err());
    }
}
