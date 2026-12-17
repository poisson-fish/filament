//! Phase 6A, local encrypted guild-channel policy. Inputs represent a complete,
//! already authenticated snapshot. Nothing here authenticates server claims,
//! performs MLS operations or defines a wire encoding.

use std::collections::{BTreeMap, BTreeSet};

use ulid::Ulid;

use crate::{
    apply_channel_overrides, base_permissions_legacy, can_assign_role, can_moderate_member,
    compute_base_permissions, ChannelPermissionOverwrite, DeviceId, EncryptedChannelPolicy,
    Permission, PermissionSet, Role, UserId,
};

mod tests;

// Bound the whole fixture, including users/devices awaiting admission. Core
// cannot depend on the downstream protocol or server crates for their caps.
const MAX_CHANNELS: usize = 64;
const MAX_USERS: usize = 100;
const MAX_LEAVES: usize = 200;
const MAX_DEVICES_PER_USER: usize = 100;
const MAX_ROLES: usize = 64;
const MAX_ASSIGNMENTS: usize = 16;
const MAX_OVERRIDES: usize = 164;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct ChannelId(Ulid);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum RoleId {
    Moderator,
    Custom(Ulid),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Target {
    Everyone,
    Role(RoleId),
    Member(UserId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Device {
    user: UserId,
    id: DeviceId,
}

/// Deliberately absent from `Permission`, `PermissionSet` and serde.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ViewChannel {
    Denied,
    Granted,
}

#[derive(Clone, Copy)]
struct Grants {
    view: ViewChannel,
    permissions: PermissionSet,
}

struct GuildRole {
    position: i32,
    grants: Grants,
}

#[derive(Default)]
struct Member {
    banned: bool,
    roles: BTreeSet<RoleId>,
    // Positive list. Revoked, unverified and unknown devices are all absent.
    current_devices: BTreeSet<DeviceId>,
}

#[derive(Clone, Copy, Default)]
struct Override {
    view: Option<ViewChannel>,
    actions: ChannelPermissionOverwrite,
}

#[derive(Clone, Default)]
struct Channel {
    overrides: BTreeMap<Target, Override>,
    // Explicit authorizations valid at this revision, independent of the
    // actual roster. Never seed this set from leaves or read eligibility.
    admitted: BTreeSet<Device>,
    leaves: BTreeSet<Device>,
}

struct Guild {
    policy: EncryptedChannelPolicy,
    owner: UserId,
    everyone: Grants,
    roles: BTreeMap<RoleId, GuildRole>,
    members: BTreeMap<UserId, Member>,
    channels: BTreeMap<ChannelId, Channel>,
}

#[derive(Debug, PartialEq, Eq)]
enum InvalidFixture {
    Disabled,
    Limit,
    UnknownRole,
    InvalidPermissions,
    AmbiguousDevice,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Actions {
    create_message: bool,
    delete_message: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Access {
    read: ViewChannel,
    actions: Actions,
}

#[derive(Debug, Default, PartialEq, Eq)]
struct MembershipDelta {
    retain: BTreeSet<Device>,
    remove: BTreeSet<Device>,
    add: BTreeSet<Device>,
    // Informational only. These devices cannot receive a Welcome.
    needs_admission: BTreeSet<Device>,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum SendBlock {
    PendingRemoval,
    PendingAdd,
    MissingModerator(UserId),
    TooFewUsers,
}

#[derive(Debug, PartialEq, Eq)]
struct Decision {
    access: BTreeMap<UserId, Access>,
    membership: MembershipDelta,
    blocks: BTreeSet<SendBlock>,
}

impl Decision {
    fn can_post(&self, sender: Device) -> bool {
        self.blocks.is_empty()
            && self.membership.retain.contains(&sender)
            && self
                .access
                .get(&sender.user)
                .is_some_and(|access| access.actions.create_message)
    }
}

impl Guild {
    fn validate(&self) -> Result<(), InvalidFixture> {
        if !self.policy.allows_encrypted_channels() {
            return Err(InvalidFixture::Disabled);
        }
        // Everyone and owner are implicit, never assignable role IDs.
        if self.channels.len() > MAX_CHANNELS
            || self.members.len() > MAX_USERS
            || self.roles.len() > MAX_ROLES - 2
        {
            return Err(InvalidFixture::Limit);
        }
        let known = base_permissions_legacy(Role::Owner).bits();
        if self.everyone.permissions.bits() & !known != 0
            || self
                .roles
                .values()
                .any(|role| role.grants.permissions.bits() & !known != 0)
        {
            return Err(InvalidFixture::InvalidPermissions);
        }
        let mut devices = BTreeSet::new();
        for member in self.members.values() {
            if member.roles.len() > MAX_ASSIGNMENTS
                || member.current_devices.len() > MAX_DEVICES_PER_USER
            {
                return Err(InvalidFixture::Limit);
            }
            if member.roles.iter().any(|id| !self.roles.contains_key(id)) {
                return Err(InvalidFixture::UnknownRole);
            }
            if member.current_devices.iter().any(|id| !devices.insert(*id)) {
                return Err(InvalidFixture::AmbiguousDevice);
            }
        }
        for channel in self.channels.values() {
            if channel.leaves.len() > MAX_LEAVES
                || channel.admitted.len() > MAX_LEAVES
                || channel.overrides.len() > MAX_OVERRIDES
            {
                return Err(InvalidFixture::Limit);
            }
            for (target, rule) in &channel.overrides {
                if matches!(target, Target::Role(id) if !self.roles.contains_key(id)) {
                    return Err(InvalidFixture::UnknownRole);
                }
                let allow = rule.actions.allow.bits();
                let deny = rule.actions.deny.bits();
                if allow & deny != 0 || (allow | deny) & !known != 0 {
                    return Err(InvalidFixture::InvalidPermissions);
                }
            }
            for roster in [&channel.leaves, &channel.admitted] {
                let mut ids = BTreeSet::new();
                let mut counts = BTreeMap::new();
                for leaf in roster {
                    if !ids.insert(leaf.id) {
                        return Err(InvalidFixture::AmbiguousDevice);
                    }
                    let count = counts.entry(leaf.user).or_insert(0);
                    *count += 1;
                    if *count > MAX_DEVICES_PER_USER || counts.len() > MAX_USERS {
                        return Err(InvalidFixture::Limit);
                    }
                }
            }
        }
        Ok(())
    }

    fn base(&self, roles: &BTreeSet<RoleId>) -> Grants {
        let mut masks = vec![self.everyone.permissions];
        let mut view = self.everyone.view;
        for id in roles {
            let role = &self.roles[id];
            masks.push(role.grants.permissions);
            if role.grants.view == ViewChannel::Granted {
                view = ViewChannel::Granted;
            }
        }
        Grants {
            view,
            permissions: compute_base_permissions(&masks),
        }
    }

    fn rank(&self, member: &Member) -> i32 {
        member
            .roles
            .iter()
            .map(|id| self.roles[id].position)
            .max()
            .unwrap_or(0)
    }

    fn actors(&self, actor: UserId, target: UserId) -> Option<(&Member, &Member)> {
        if actor == target || self.validate().is_err() {
            return None;
        }
        let actor = self.members.get(&actor)?;
        let target = self.members.get(&target)?;
        (!actor.banned && !target.banned).then_some((actor, target))
    }

    fn may_moderate(&self, actor: UserId, target: UserId) -> bool {
        let Some((member, other)) = self.actors(actor, target) else {
            return false;
        };
        can_moderate_member(
            self.base(&member.roles)
                .permissions
                .contains(Permission::BanMember),
            self.rank(member),
            actor == self.owner,
            self.rank(other),
            target == self.owner,
        )
    }

    fn may_assign(&self, actor: UserId, target: UserId, id: RoleId) -> bool {
        let Some((member, other)) = self.actors(actor, target) else {
            return false;
        };
        let Some(role) = self.roles.get(&id) else {
            return false;
        };
        let base = self.base(&member.roles);
        let can_manage = base.permissions.contains(Permission::ManageMemberRoles);
        if target == self.owner
            || other.roles.len() >= MAX_ASSIGNMENTS
            || other.roles.contains(&id)
            || !can_assign_role(
                can_manage,
                self.rank(member),
                actor == self.owner,
                self.rank(other).max(role.position),
            )
        {
            return false;
        }
        if actor == self.owner {
            return true;
        }
        // Check delegation under the prior guild policy and in every channel.
        // A seemingly empty role can still carry a channel-specific grant.
        if role.grants.permissions.bits() & !base.permissions.bits() != 0
            || (role.grants.view == ViewChannel::Granted && base.view == ViewChannel::Denied)
        {
            return false;
        }
        let mut proposed = other.roles.clone();
        proposed.insert(id);
        self.channels.values().all(|channel| {
            let before = self.effective(channel, target, &other.roles);
            let after = self.effective(channel, target, &proposed);
            let authority = self.effective(channel, actor, &member.roles);
            // A new read grant can unlock an existing, previously unusable
            // write bit. Check the newly usable actions as well as raw grants.
            let gains_read =
                before.view == ViewChannel::Denied && after.view == ViewChannel::Granted;
            let added = if gains_read {
                after.permissions.bits()
            } else {
                after.permissions.bits() & !before.permissions.bits()
            };
            added & !authority.permissions.bits() == 0
                && (authority.view == ViewChannel::Granted || (added == 0 && !gains_read))
        })
    }

    fn effective(&self, channel: &Channel, user: UserId, roles: &BTreeSet<RoleId>) -> Grants {
        let base = self.base(roles);
        let everyone = channel.overrides.get(&Target::Everyone);
        let member = channel.overrides.get(&Target::Member(user));
        let mut role_view = None;
        let (mut allow, mut deny) = (0, 0);
        for rule in roles
            .iter()
            .filter_map(|id| channel.overrides.get(&Target::Role(*id)))
        {
            if role_view != Some(ViewChannel::Denied) && rule.view.is_some() {
                role_view = rule.view;
            }
            allow |= rule.actions.allow.bits();
            deny |= rule.actions.deny.bits();
        }
        // Match the server's normalize_layer and v26 SQL. Denies win across
        // roles at the same level, then a member override takes precedence.
        let combined = ChannelPermissionOverwrite {
            allow: PermissionSet::from_bits(allow & !deny),
            deny: PermissionSet::from_bits(deny),
        };
        let view = member
            .and_then(|rule| rule.view)
            .or(role_view)
            .or_else(|| everyone.and_then(|rule| rule.view))
            .unwrap_or(base.view);
        Grants {
            view: if user == self.owner {
                ViewChannel::Granted
            } else {
                view
            },
            permissions: apply_channel_overrides(
                user == self.owner,
                base.permissions,
                everyone.map(|rule| &rule.actions),
                &[combined],
                member.map(|rule| &rule.actions),
            ),
        }
    }

    fn access(&self, channel: &Channel, user: UserId, member: &Member) -> Access {
        let effective = self.effective(channel, user, &member.roles);
        if member.banned || effective.view == ViewChannel::Denied {
            return Access {
                read: ViewChannel::Denied,
                actions: Actions::default(),
            };
        }
        Access {
            read: ViewChannel::Granted,
            actions: Actions {
                create_message: effective.permissions.contains(Permission::CreateMessage),
                delete_message: effective.permissions.contains(Permission::DeleteMessage),
            },
        }
    }

    fn evaluate(&self) -> Result<BTreeMap<ChannelId, Decision>, InvalidFixture> {
        self.validate()?;
        Ok(self
            .channels
            .iter()
            .map(|(&id, channel)| (id, self.decide(channel)))
            .collect())
    }

    fn decide(&self, channel: &Channel) -> Decision {
        let mut membership = MembershipDelta::default();
        let mut access = BTreeMap::new();
        let mut blocks = BTreeSet::new();
        let mut represented = BTreeSet::new();
        for (&user, member) in &self.members {
            let rights = self.access(channel, user, member);
            access.insert(user, rights);
            if rights.read == ViewChannel::Granted {
                for &id in &member.current_devices {
                    let device = Device { user, id };
                    if !channel.admitted.contains(&device) {
                        membership.needs_admission.insert(device);
                    } else if channel.leaves.contains(&device) {
                        membership.retain.insert(device);
                        represented.insert(user);
                    } else {
                        membership.add.insert(device);
                    }
                }
            }
            // A ban revokes access immediately. It cannot silently waive an
            // outstanding moderator requirement in this policy snapshot.
            if self.policy.requires_moderator_membership()
                && member.roles.contains(&RoleId::Moderator)
                && !represented.contains(&user)
            {
                blocks.insert(SendBlock::MissingModerator(user));
            }
        }

        // Start with actual leaves so even a departed/unknown user is evicted.
        // A pending Add cannot satisfy a presence or minimum-user constraint.
        membership.remove = channel
            .leaves
            .difference(&membership.retain)
            .copied()
            .collect();
        if !membership.remove.is_empty() {
            blocks.insert(SendBlock::PendingRemoval);
        }
        if !membership.add.is_empty() {
            blocks.insert(SendBlock::PendingAdd);
        }
        if represented.len() < 2 {
            blocks.insert(SendBlock::TooFewUsers);
        }
        Decision {
            access,
            membership,
            blocks,
        }
    }
}
