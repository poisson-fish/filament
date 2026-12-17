//! Isolated one-identity MLS groups. A roster change requires a fresh group.
//! Candidate checkpoints must be adopted durably before delivering output.
//! Neither a Welcome nor a synchronized preference can change a trust pin.
use super::{
    deserialize_transport_message, pad_transport_message, parse_and_verify_keypackage,
    sender_ratchet_configuration, validate_delivery_service_extensions, verify_member_credential,
    ConversationError as Error, CIPHERSUITE, MAX_MLS_DEVICES_PER_USER, MAX_WELCOME_BYTES,
    MESSAGE_TRANSPORT_PADDING_BUCKETS,
};
use crate::{
    persistence::{clone_client_state, encode_mls_client_state},
    DeviceRoster, MlsClientState, MlsDevice,
};
use filament_core::{DeviceId, GroupId as LocalGroupId, UserId};
use openmls::prelude::*;
use std::collections::{HashMap, HashSet};
use tls_codec::Deserialize as _;
use zeroize::Zeroizing;

const PURPOSE: &[u8] = b"filament:e2ee:self-sync:v1\0";

/// Closed non-authoritative values. No device, certificate, trusted root or friendship grants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preference {
    Notifications(bool),
    ContactMuted(UserId, bool),
}

impl Preference {
    fn encode(self) -> [u8; 29] {
        let mut data = [0; 29];
        data[0] = 1;
        let enabled = match self {
            Self::Notifications(value) => value,
            Self::ContactMuted(user, value) => {
                data[1] = 1;
                data[2..28].copy_from_slice(user.to_string().as_bytes());
                value
            }
        };
        data[28] = u8::from(enabled);
        data
    }

    fn decode(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() != 29 || bytes[0] != 1 || bytes[28] > 1 {
            return Err(Error::InvalidApplicationMessage);
        }
        let enabled = bytes[28] == 1;
        let value = match bytes[1] {
            0 => Self::Notifications(enabled),
            1 => {
                let user = std::str::from_utf8(&bytes[2..28])
                    .ok()
                    .and_then(|s| UserId::try_from(s.to_owned()).ok())
                    .ok_or(Error::InvalidApplicationMessage)?;
                Self::ContactMuted(user, enabled)
            }
            _ => return Err(Error::InvalidApplicationMessage),
        };
        if value.encode() != bytes {
            return Err(Error::InvalidApplicationMessage);
        }
        Ok(value)
    }
}

/// Opaque, separately pinned group identifier. The MLS identifier binds the
/// complete signed roster prefix and cannot collide with a DM's 26-byte ID.
#[derive(Clone, Copy)]
pub struct SelfSyncId {
    nonce: LocalGroupId,
    head: [u8; 32],
}

fn stage(state: &MlsClientState, roster: &DeviceRoster) -> Result<MlsClientState, Error> {
    if !roster.permits(&state.device) {
        return Err(Error::UntrustedCredential);
    }
    let refs = state.conversations.iter().collect::<Vec<_>>();
    encode_mls_client_state(&state.device, &refs)
        .and_then(|bytes| clone_client_state(&bytes))
        .map_err(|_| Error::CryptoError)
}

impl SelfSyncId {
    /// Restore only from a separately pinned identifier and its exact roster head.
    /// A server-provided group route cannot select the trusted identifier.
    ///
    /// # Errors
    /// Rejects a changed or unavailable identity log.
    pub fn from_pin(
        nonce: LocalGroupId,
        expected: crate::RosterPin,
        roster: &DeviceRoster,
    ) -> Result<Self, Error> {
        if expected != roster.pin() {
            return Err(Error::UntrustedCredential);
        }
        Ok(Self {
            nonce,
            head: roster.head_digest(),
        })
    }

    #[must_use]
    pub const fn nonce(self) -> LocalGroupId {
        self.nonce
    }

    fn group_id(self) -> GroupId {
        GroupId::from_slice(&[PURPOSE, self.nonce.to_string().as_bytes(), &self.head].concat())
    }

    fn validate(
        self,
        device: &MlsDevice,
        roster: &DeviceRoster,
        group: &MlsGroup,
    ) -> Result<(), Error> {
        if self.head != roster.head_digest()
            || !roster.permits(device)
            || !group.is_active()
            || group.group_id() != &self.group_id()
            || group.epoch().as_u64() != 1
            || group.ciphersuite() != CIPHERSUITE
            || group.pending_commit().is_some()
            || !(2..=MAX_MLS_DEVICES_PER_USER).contains(&roster.active_count())
        {
            return Err(Error::UnexpectedMembership);
        }
        validate_delivery_service_extensions(group, None)?;
        let roots = HashMap::from([(device.user_id(), *device.root_key_public())]);
        let mut ids = HashSet::new();
        for member in group.members() {
            let credential =
                verify_member_credential(&member.credential, &member.signature_key, &roots)?;
            if !roster.permits_key(credential.device_id, &member.signature_key)
                || !ids.insert(credential.device_id)
                || (member.index == group.own_leaf_index())
                    != (credential.device_id == device.device_id())
            {
                return Err(Error::UntrustedCredential);
            }
        }
        if ids.len() != roster.active_count() || !ids.contains(&device.device_id()) {
            return Err(Error::UnexpectedMembership);
        }
        Ok(())
    }

    /// Create an isolated group for exactly the other active devices of this identity.
    ///
    /// # Errors
    /// Missing, extra, duplicate, retired or unrelated KeyPackages block the entire operation.
    pub fn create(
        state: &MlsClientState,
        roster: &DeviceRoster,
        packages: &[Vec<u8>],
    ) -> Result<(Self, MlsClientState, Vec<u8>), Error> {
        if packages.is_empty()
            || packages.len() >= MAX_MLS_DEVICES_PER_USER
            || packages.len() + 1 != roster.active_count()
        {
            return Err(Error::UnexpectedMembership);
        }
        let candidate = stage(state, roster)?;
        let device = &candidate.device;
        let id = Self {
            nonce: LocalGroupId::new(),
            head: roster.head_digest(),
        };
        let mut keys = Vec::with_capacity(packages.len());
        let roots = HashMap::from([(device.user_id(), *device.root_key_public())]);
        let mut seen = HashSet::from([device.device_id()]);
        for bytes in packages {
            let key = parse_and_verify_keypackage(device, bytes, roster.identity())?;
            let leaf = key.leaf_node();
            let public = leaf.signature_key().as_slice();
            let member = verify_member_credential(leaf.credential(), public, &roots)?;
            if !roster.permits_key(member.device_id, public) || !seen.insert(member.device_id) {
                return Err(Error::UntrustedCredential);
            }
            keys.push(key);
        }
        let mut group = MlsGroup::builder()
            .with_group_id(id.group_id())
            .ciphersuite(CIPHERSUITE)
            .with_wire_format_policy(PURE_CIPHERTEXT_WIRE_FORMAT_POLICY)
            .use_ratchet_tree_extension(true)
            .sender_ratchet_configuration(sender_ratchet_configuration())
            .build(
                device.provider(),
                device.signer(),
                device.credential_with_key(),
            )
            .map_err(|_| Error::CryptoError)?;
        let (_, welcome, _) = group
            .add_members(device.provider(), device.signer(), &keys)
            .map_err(|_| Error::CryptoError)?;
        let bytes = welcome.to_bytes().map_err(|_| Error::SerializationFailed)?;
        if bytes.len() > MAX_WELCOME_BYTES {
            return Err(Error::LimitExceeded);
        }
        group
            .merge_pending_commit(device.provider())
            .map_err(|_| Error::CryptoError)?;
        id.validate(device, roster, &group)?;
        Ok((id, candidate, bytes))
    }

    /// Join once using the independently selected group and authenticated roster.
    ///
    /// # Errors
    /// Wrong group, incomplete roster or consumed credentials fail without live state changes.
    pub fn join(
        self,
        state: &MlsClientState,
        roster: &DeviceRoster,
        bytes: &[u8],
    ) -> Result<MlsClientState, Error> {
        if bytes.is_empty() || bytes.len() > MAX_WELCOME_BYTES || self.head != roster.head_digest()
        {
            return Err(Error::MetadataMismatch);
        }
        let candidate = stage(state, roster)?;
        let device = &candidate.device;
        if MlsGroup::load(device.provider().storage(), &self.group_id())
            .map_err(|_| Error::CryptoError)?
            .is_some()
        {
            return Err(Error::GroupMismatch);
        }
        let message =
            MlsMessageIn::tls_deserialize_exact(bytes).map_err(|_| Error::SerializationFailed)?;
        let MlsMessageBodyIn::Welcome(welcome) = message.extract() else {
            return Err(Error::InvalidApplicationMessage);
        };
        if welcome.ciphersuite() != CIPHERSUITE {
            return Err(Error::MetadataMismatch);
        }
        let config = MlsGroupJoinConfig::builder()
            .wire_format_policy(PURE_CIPHERTEXT_WIRE_FORMAT_POLICY)
            .use_ratchet_tree_extension(true)
            .sender_ratchet_configuration(sender_ratchet_configuration())
            .build();
        let group = StagedWelcome::new_from_welcome(device.provider(), &config, welcome, None)
            .and_then(|staged| staged.into_group(device.provider()))
            .map_err(|_| Error::CryptoError)?;
        self.validate(device, roster, &group)?;
        Ok(candidate)
    }

    fn load(self, device: &MlsDevice, roster: &DeviceRoster) -> Result<MlsGroup, Error> {
        let group = MlsGroup::load(device.provider().storage(), &self.group_id())
            .map_err(|_| Error::CryptoError)?
            .ok_or(Error::GroupMismatch)?;
        self.validate(device, roster, &group)?;
        Ok(group)
    }

    /// # Errors
    /// A changed roster requires a fresh group before any further encryption.
    pub fn seal(
        self,
        state: &MlsClientState,
        roster: &DeviceRoster,
        value: Preference,
    ) -> Result<(MlsClientState, Vec<u8>), Error> {
        let candidate = stage(state, roster)?;
        let device = &candidate.device;
        let mut group = self.load(device, roster)?;
        let msg = group
            .create_message(device.provider(), device.signer(), &value.encode())
            .map_err(|_| Error::CryptoError)?;
        let bytes = pad_transport_message(msg.to_bytes().map_err(|_| Error::SerializationFailed)?)?;
        Ok((candidate, bytes))
    }

    /// # Errors
    /// Rejects stale state, foreign groups, replay, public messages and unknown values.
    pub fn open(
        self,
        state: &MlsClientState,
        roster: &DeviceRoster,
        bytes: &[u8],
    ) -> Result<(MlsClientState, DeviceId, Preference), Error> {
        if !MESSAGE_TRANSPORT_PADDING_BUCKETS.contains(&bytes.len()) {
            return Err(Error::LimitExceeded);
        }
        let msg = deserialize_transport_message(bytes)?
            .try_into_protocol_message()
            .map_err(|_| Error::InvalidApplicationMessage)?;
        if msg.wire_format() != WireFormat::PrivateMessage
            || msg.group_id() != &self.group_id()
            || msg.epoch().as_u64() != 1
            || msg.content_type() != ContentType::Application
        {
            return Err(Error::MetadataMismatch);
        }
        let candidate = stage(state, roster)?;
        let device = &candidate.device;
        let mut group = self.load(device, roster)?;
        let processed = group
            .process_message(device.provider(), msg)
            .map_err(|_| Error::CryptoError)?;
        let Sender::Member(index) = processed.sender() else {
            return Err(Error::UnexpectedMembership);
        };
        let member = group.member_at(*index).ok_or(Error::UnexpectedMembership)?;
        let roots = HashMap::from([(device.user_id(), *device.root_key_public())]);
        let sender = verify_member_credential(&member.credential, &member.signature_key, &roots)?;
        let ProcessedMessageContent::ApplicationMessage(data) = processed.into_content() else {
            return Err(Error::InvalidApplicationMessage);
        };
        let value = Preference::decode(&Zeroizing::new(data.into_bytes()))?;
        Ok((candidate, sender.device_id, value))
    }
}
