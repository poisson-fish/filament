//! Bounded identity log. A certificate proves issuance, never continued eligibility.
//! Each operation needs both the identity root and an exact live predecessor signer.
//! The log is portable. Its trusted head must live outside the portable backup.

pub mod contact;

use std::collections::HashMap;

use ed25519_dalek::{Signature, Signer as _, VerifyingKey};
use filament_core::{DeviceCertificate, DeviceId, UserId};
use openmls_traits::signatures::Signer as _;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tls_codec::{Deserialize as _, Serialize as _, TlsDeserialize, TlsSerialize, TlsSize};

use super::{verify_device_certificate, RootIdentityKey};
use crate::{MlsDevice, PinnedUserIdentity, MAX_MLS_DEVICES_PER_USER};

const ROOT_TAG: &[u8] = b"filament:e2ee:roster:root:v1\0";
const DEVICE_TAG: &[u8] = b"filament:e2ee:roster:approval:v1\0";
const HEAD_TAG: &[u8] = b"filament:e2ee:roster:head:v1\0";
const RECORD_BYTES: usize = 312;
const MAX_RECORDS: usize = 2 * MAX_MLS_DEVICES_PER_USER;
pub const MAX_HISTORY_BYTES: usize = RECORD_BYTES * MAX_RECORDS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RosterError {
    #[error("invalid device history")]
    Invalid,
    #[error("stale or conflicting device history")]
    Conflict,
    #[error("device is not authorized")]
    Ineligible,
    #[error("device history persistence failed")]
    Unavailable,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RosterPin {
    deployment: [u8; 32],
    #[serde(with = "canonical_user")]
    user: UserId,
    root: [u8; 32],
    revision: u16,
    digest: [u8; 32],
}

mod canonical_user {
    use super::UserId;
    use serde::{de::Error as _, Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(user: &UserId, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(user)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<UserId, D::Error> {
        let raw = String::deserialize(deserializer)?;
        UserId::try_from(raw.clone())
            .ok()
            .filter(|id| id.to_string() == raw)
            .ok_or_else(|| D::Error::custom("invalid identity"))
    }
}

impl RosterPin {
    #[must_use]
    pub const fn deployment(self) -> [u8; 32] {
        self.deployment
    }

    #[must_use]
    pub const fn revision(self) -> u16 {
        self.revision
    }

    fn payload(self, tag: &[u8], data: &[u8]) -> Vec<u8> {
        [
            tag,
            &self.deployment,
            self.user.to_string().as_bytes(),
            &self.root,
            data,
        ]
        .concat()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, TlsSerialize, TlsDeserialize, TlsSize)]
#[repr(u8)]
enum Action {
    Enroll = 1,
    Revoke = 2,
}

#[derive(TlsSerialize, TlsDeserialize, TlsSize)]
struct Change {
    version: u8,
    action: Action,
    revision: u16,
    previous: [u8; 32],
    signer: [u8; 26],
    subject: [u8; 26],
    key: [u8; 32],
    certificate: [u8; 64],
}

#[derive(TlsSerialize, TlsDeserialize, TlsSize)]
struct SignedChange {
    change: Change,
    root_signature: [u8; 64],
    approval: [u8; 64],
}

struct Entry {
    certificate: DeviceCertificate,
    key: [u8; 32],
    revoked: bool,
}

/// An authenticated prefix, not a freshness proof. The owner serializes changes to this log.
pub struct DeviceRoster {
    pin: RosterPin,
    entries: HashMap<DeviceId, Entry>,
    history: Vec<u8>,
}

fn device_id(value: &[u8; 26]) -> Result<DeviceId, RosterError> {
    let id = DeviceId::try_from(
        std::str::from_utf8(value)
            .map_err(|_| RosterError::Invalid)?
            .to_owned(),
    )
    .map_err(|_| RosterError::Invalid)?;
    if id.to_string().as_bytes() != value {
        return Err(RosterError::Invalid);
    }
    Ok(id)
}

fn verify(key: &[u8; 32], payload: &[u8], signature: &[u8; 64]) -> Result<(), RosterError> {
    VerifyingKey::from_bytes(key)
        .map_err(|_| RosterError::Invalid)?
        .verify_strict(payload, &Signature::from_bytes(signature))
        .map_err(|_| RosterError::Invalid)
}

impl DeviceRoster {
    fn empty(mut pin: RosterPin) -> Self {
        pin.digest = [0; 32];
        pin.revision = 0;
        Self {
            pin,
            entries: HashMap::new(),
            history: Vec::new(),
        }
    }

    /// Create genesis only during explicit, independently verified first enrollment.
    ///
    /// # Errors
    /// Rejects an invalid scope, certificate, or signer.
    pub fn bootstrap(
        deployment: [u8; 32],
        root: &RootIdentityKey,
        first: &MlsDevice,
    ) -> Result<Self, RosterError> {
        if deployment == [0; 32] {
            return Err(RosterError::Invalid);
        }
        let mut this = Self::empty(RosterPin {
            deployment,
            user: first.user_id(),
            root: root.public_key_bytes(),
            revision: 0,
            digest: [0; 32],
        });
        let proof = this.sign(root, first, Action::Enroll, first.certificate())?;
        this.apply(&proof)?;
        Ok(this)
    }

    /// Rebuild the exact independently pinned prefix. Never adopt a head from the backup.
    ///
    /// # Errors
    /// Rejects a missing, truncated, forked, oversized or rolled back log.
    pub fn restore(pin: RosterPin, history: &[u8]) -> Result<Self, RosterError> {
        if pin.deployment == [0; 32]
            || history.is_empty()
            || history.len() > MAX_HISTORY_BYTES
            || history.len() != usize::from(pin.revision) * RECORD_BYTES
        {
            return Err(RosterError::Conflict);
        }
        let mut this = Self::empty(pin);
        for record in history.chunks_exact(RECORD_BYTES) {
            this.apply(record)?;
        }
        if this.pin != pin {
            return Err(RosterError::Conflict);
        }
        Ok(this)
    }

    #[must_use]
    pub const fn pin(&self) -> RosterPin {
        self.pin
    }

    #[must_use]
    pub fn history(&self) -> &[u8] {
        &self.history
    }

    #[must_use]
    pub const fn identity(&self) -> PinnedUserIdentity {
        PinnedUserIdentity::new(self.pin.user, self.pin.root)
    }

    #[must_use]
    pub fn permits(&self, device: &MlsDevice) -> bool {
        device.root_key_public() == &self.pin.root && self.permits_certificate(device.certificate())
    }

    #[must_use]
    pub fn permits_certificate(&self, certificate: &DeviceCertificate) -> bool {
        certificate.device_id.len() == 26
            && DeviceId::try_from(certificate.device_id.clone()).is_ok_and(|id| {
                self.entries
                    .get(&id)
                    .is_some_and(|entry| !entry.revoked && &entry.certificate == certificate)
            })
    }

    pub(crate) fn active_count(&self) -> usize {
        self.entries.values().filter(|entry| !entry.revoked).count()
    }

    pub(crate) const fn head_digest(&self) -> [u8; 32] {
        self.pin.digest
    }

    pub(crate) fn same_deployment(&self, other: &Self) -> bool {
        self.pin.deployment == other.pin.deployment
    }

    pub(crate) fn permits_key(&self, id: DeviceId, key: &[u8]) -> bool {
        self.entries
            .get(&id)
            .is_some_and(|entry| !entry.revoked && entry.key == key)
    }

    pub(crate) fn unused(&self, id: DeviceId) -> bool {
        self.entries.len() < MAX_MLS_DEVICES_PER_USER && !self.entries.contains_key(&id)
    }

    /// Authorize a particular certified key after independent approval of the new endpoint.
    ///
    /// # Errors
    /// Rejects ghost devices, reused keys or identifiers, and inactive approvers.
    pub fn enroll(
        &self,
        root: &RootIdentityKey,
        signer: &MlsDevice,
        certificate: &DeviceCertificate,
    ) -> Result<Vec<u8>, RosterError> {
        self.sign(root, signer, Action::Enroll, certificate)
    }

    /// Retire a credential irrevocably in this root's log, including self-revocation.
    ///
    /// # Errors
    /// Rejects an unknown or retired device or an ineligible signer.
    pub fn revoke(
        &self,
        root: &RootIdentityKey,
        signer: &MlsDevice,
        subject: DeviceId,
    ) -> Result<Vec<u8>, RosterError> {
        let entry = self.entries.get(&subject).ok_or(RosterError::Ineligible)?;
        self.sign(root, signer, Action::Revoke, &entry.certificate)
    }

    fn sign(
        &self,
        root: &RootIdentityKey,
        signer: &MlsDevice,
        action: Action,
        cert: &DeviceCertificate,
    ) -> Result<Vec<u8>, RosterError> {
        if root.public_key_bytes() != self.pin.root
            || signer.user_id() != self.pin.user
            || signer.root_key_public() != &self.pin.root
            || cert.user_id != self.pin.user.to_string()
            || (self.pin.revision != 0 && !self.permits(signer))
        {
            return Err(RosterError::Ineligible);
        }
        let change = Change {
            version: 1,
            action,
            revision: self.pin.revision + 1,
            previous: self.pin.digest,
            signer: signer
                .device_id()
                .to_string()
                .as_bytes()
                .try_into()
                .map_err(|_| RosterError::Invalid)?,
            subject: cert
                .device_id
                .as_bytes()
                .try_into()
                .map_err(|_| RosterError::Invalid)?,
            key: cert
                .device_signature_pubkey
                .as_slice()
                .try_into()
                .map_err(|_| RosterError::Invalid)?,
            certificate: cert
                .root_key_signature
                .as_slice()
                .try_into()
                .map_err(|_| RosterError::Invalid)?,
        };
        self.validate(&change)?;
        let body = change
            .tls_serialize_detached()
            .map_err(|_| RosterError::Invalid)?;
        let root_signature = root
            .signing_key
            .sign(&self.pin.payload(ROOT_TAG, &body))
            .to_bytes();
        let approval = signer
            .signer()
            .sign(&self.pin.payload(DEVICE_TAG, &body))
            .map_err(|_| RosterError::Invalid)?
            .try_into()
            .map_err(|_| RosterError::Invalid)?;
        SignedChange {
            change,
            root_signature,
            approval,
        }
        .tls_serialize_detached()
        .map_err(|_| RosterError::Invalid)
    }

    fn validate(
        &self,
        change: &Change,
    ) -> Result<(DeviceId, [u8; 32], DeviceCertificate), RosterError> {
        let signer = device_id(&change.signer)?;
        let subject = device_id(&change.subject)?;
        if change.version != 1
            || change.revision != self.pin.revision + 1
            || change.previous != self.pin.digest
        {
            return Err(RosterError::Conflict);
        }
        let key = if self.pin.revision == 0 && signer == subject && change.action == Action::Enroll
        {
            change.key
        } else {
            self.entries
                .get(&signer)
                .filter(|e| !e.revoked)
                .ok_or(RosterError::Ineligible)?
                .key
        };
        let cert = DeviceCertificate::try_new(
            self.pin.user.to_string(),
            subject.to_string(),
            change.key.to_vec(),
            change.certificate.to_vec(),
        )
        .map_err(|_| RosterError::Invalid)?;
        match change.action {
            Action::Enroll
                if self.unused(subject)
                    && !self.entries.values().any(|e| e.key == change.key)
                    && change.key != self.pin.root
                    && VerifyingKey::from_bytes(&change.key).is_ok_and(|k| !k.is_weak()) =>
            {
                verify_device_certificate(
                    &self.pin.root,
                    self.pin.user,
                    subject,
                    &change.key,
                    &change.certificate,
                )
                .map_err(|_| RosterError::Invalid)?;
            }
            Action::Revoke
                if self
                    .entries
                    .get(&subject)
                    .is_some_and(|e| !e.revoked && e.certificate == cert) => {}
            _ => return Err(RosterError::Ineligible),
        }
        Ok((subject, key, cert))
    }

    /// Validate one exact successor. Persist the returned head outside any portable backup
    /// before releasing capabilities. Invalid input never mutates the log.
    ///
    /// # Errors
    /// Rejects unknown formats, noncanonical IDs, replay, gaps and invalid signatures.
    pub fn apply(&mut self, record: &[u8]) -> Result<RosterPin, RosterError> {
        if record.len() != RECORD_BYTES || usize::from(self.pin.revision) >= MAX_RECORDS {
            return Err(RosterError::Invalid);
        }
        let signed =
            SignedChange::tls_deserialize_exact(record).map_err(|_| RosterError::Invalid)?;
        let (subject, key, certificate) = self.validate(&signed.change)?;
        let body = signed
            .change
            .tls_serialize_detached()
            .map_err(|_| RosterError::Invalid)?;
        verify(
            &self.pin.root,
            &self.pin.payload(ROOT_TAG, &body),
            &signed.root_signature,
        )?;
        verify(&key, &self.pin.payload(DEVICE_TAG, &body), &signed.approval)?;
        self.entries.insert(
            subject,
            Entry {
                certificate,
                key: signed.change.key,
                revoked: signed.change.action == Action::Revoke,
            },
        );
        self.history.extend_from_slice(record);
        self.pin.revision = signed.change.revision;
        self.pin.digest = Sha256::digest(self.pin.payload(HEAD_TAG, record)).into();
        Ok(self.pin)
    }
}

#[cfg(test)]
mod tests;
