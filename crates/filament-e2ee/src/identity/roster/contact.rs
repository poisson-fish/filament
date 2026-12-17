//! Explicit mutual consent between independently verified roster heads.
//! Native-only review API. No directory, friendship DTO, IPC or automatic acceptance.
use super::{device_id, verify, DeviceRoster, MlsDevice, RosterError, RosterPin};
use openmls_traits::signatures::Signer as _;
use rand::{rngs::OsRng, RngCore as _};

const TAG: &[u8] = b"filament:e2ee:contact:consent:v1\0";
const PROOF_BYTES: usize = 26 + 64;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ContactChallenge([u8; 32]);

impl TryFrom<&[u8]> for ContactChallenge {
    type Error = RosterError;
    fn try_from(value: &[u8]) -> Result<Self, Self::Error> {
        let bytes = value.try_into().map_err(|_| RosterError::Invalid)?;
        if bytes == [0; 32] {
            return Err(RosterError::Invalid);
        }
        Ok(Self(bytes))
    }
}

impl ContactChallenge {
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

/// A comparison with an independent native pin authorizes a challenge only.
pub struct ContactVerification {
    local: RosterPin,
    peer: RosterPin,
    challenge: ContactChallenge,
}

/// Consumed when checking the peer's response. No reusable challenge or silent retry.
pub struct PendingConsent {
    local: ContactVerification,
    remote: ContactChallenge,
}

/// A relationship is scoped to the exact pair of verified heads.
/// Any roster change suspends it pending fresh consent.
pub struct MutualContact {
    local: RosterPin,
    peer: RosterPin,
}

impl MutualContact {
    #[must_use]
    pub fn is_current(&self, local: &DeviceRoster, peer: &DeviceRoster) -> bool {
        self.local == local.pin() && self.peer == peer.pin()
    }
}

fn consent_bytes(
    signer: RosterPin,
    other: RosterPin,
    first: ContactChallenge,
    second: ContactChallenge,
    id: &[u8; 26],
) -> Vec<u8> {
    // Each head digest already commits to the deployment, identity, root
    // and complete signed predecessor chain. Direction prevents reflection.
    signer.payload(
        TAG,
        &[
            signer.digest.as_slice(),
            &other.digest,
            &first.0,
            &second.0,
            id,
        ]
        .concat(),
    )
}

impl ContactVerification {
    /// The expected peer pin must come from an independent comparison or native journal.
    ///
    /// # Errors
    /// Rejects implicit trust, self contacts, shared roots and deployment mismatches.
    pub fn begin(
        local: &DeviceRoster,
        peer: &DeviceRoster,
        expected: RosterPin,
    ) -> Result<Self, RosterError> {
        if expected != peer.pin()
            || !local.same_deployment(peer)
            || local.pin.user == peer.pin.user
            || local.pin.root == peer.pin.root
        {
            return Err(RosterError::Conflict);
        }
        let mut nonce = [0; 32];
        OsRng
            .try_fill_bytes(&mut nonce)
            .map_err(|_| RosterError::Unavailable)?;
        Ok(Self {
            local: local.pin(),
            peer: peer.pin(),
            challenge: ContactChallenge::try_from(nonce.as_slice())?,
        })
    }

    #[must_use]
    pub const fn challenge(&self) -> ContactChallenge {
        self.challenge
    }

    /// Sign the typed relationship only after explicit local approval.
    ///
    /// # Errors
    /// Rejects stale state, reflected challenges and unapproved signers.
    pub fn approve(
        self,
        device: &MlsDevice,
        local: &DeviceRoster,
        peer: &DeviceRoster,
        remote: ContactChallenge,
    ) -> Result<(PendingConsent, [u8; PROOF_BYTES]), RosterError> {
        if self.local != local.pin()
            || self.peer != peer.pin()
            || !local.permits(device)
            || remote == self.challenge
        {
            return Err(RosterError::Ineligible);
        }
        let id = device
            .device_id()
            .to_string()
            .into_bytes()
            .try_into()
            .map_err(|_| RosterError::Invalid)?;
        let body = consent_bytes(self.local, self.peer, self.challenge, remote, &id);
        let signature = device
            .signer()
            .sign(&body)
            .map_err(|_| RosterError::Invalid)?;
        let proof = [id.as_slice(), &signature]
            .concat()
            .try_into()
            .map_err(|_| RosterError::Invalid)?;
        Ok((
            PendingConsent {
                local: self,
                remote,
            },
            proof,
        ))
    }
}

impl PendingConsent {
    /// # Errors
    /// Requires the other identity's active device and the exact two fresh challenges.
    pub fn finish(
        self,
        local: &DeviceRoster,
        peer: &DeviceRoster,
        proof: &[u8],
    ) -> Result<MutualContact, RosterError> {
        if proof.len() != PROOF_BYTES
            || local.pin() != self.local.local
            || peer.pin() != self.local.peer
        {
            return Err(RosterError::Conflict);
        }
        let id = proof[..26].try_into().map_err(|_| RosterError::Invalid)?;
        let signer = peer
            .entries
            .get(&device_id(&id)?)
            .filter(|e| !e.revoked)
            .ok_or(RosterError::Ineligible)?;
        let body = consent_bytes(
            peer.pin(),
            local.pin(),
            self.remote,
            self.local.challenge,
            &id,
        );
        verify(
            &signer.key,
            &body,
            proof[26..].try_into().map_err(|_| RosterError::Invalid)?,
        )?;
        Ok(MutualContact {
            local: local.pin(),
            peer: peer.pin(),
        })
    }
}
