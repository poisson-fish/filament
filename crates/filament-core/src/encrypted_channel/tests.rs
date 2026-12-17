use super::*;

mod trust;

const FIRST: ChannelId = ChannelId(Ulid(1));
const SECOND: ChannelId = ChannelId(Ulid(2));
const WRITER: RoleId = RoleId::Custom(Ulid(10));
const READER: RoleId = RoleId::Custom(Ulid(11));

fn user(id: u128) -> UserId {
    UserId(Ulid(id))
}

fn device(owner: u128, id: u128) -> Device {
    Device {
        user: user(owner),
        id: DeviceId::try_from(Ulid(id).to_string()).unwrap(),
    }
}

fn permissions(values: &[Permission]) -> PermissionSet {
    let mut result = PermissionSet::empty();
    for &value in values {
        result.insert(value);
    }
    result
}

fn grants(view: ViewChannel, values: &[Permission]) -> Grants {
    Grants {
        view,
        permissions: permissions(values),
    }
}

fn overwrite(view: Option<ViewChannel>, allow: &[Permission], deny: &[Permission]) -> Override {
    Override {
        view,
        actions: ChannelPermissionOverwrite {
            allow: permissions(allow),
            deny: permissions(deny),
        },
    }
}

fn fixture() -> Guild {
    use Permission::{BanMember, CreateMessage, DeleteMessage, ManageMemberRoles};
    use ViewChannel::{Denied, Granted};
    let leaves = [device(1, 1), device(2, 2), device(3, 3), device(3, 4)];
    let mut members = BTreeMap::<_, Member>::new();
    for leaf in leaves {
        members
            .entry(leaf.user)
            .or_default()
            .current_devices
            .insert(leaf.id);
    }
    members
        .get_mut(&user(2))
        .unwrap()
        .roles
        .insert(RoleId::Moderator);
    let channel = Channel {
        leaves: leaves.into(),
        admitted: leaves.into(),
        ..Channel::default()
    };
    Guild {
        owner: user(1),
        policy: EncryptedChannelPolicy::Unrestricted,
        everyone: grants(Granted, &[CreateMessage]),
        roles: [
            (
                RoleId::Moderator,
                GuildRole {
                    position: 100,
                    grants: grants(Granted, &[ManageMemberRoles, BanMember, DeleteMessage]),
                },
            ),
            (
                WRITER,
                GuildRole {
                    position: 20,
                    grants: grants(Denied, &[CreateMessage]),
                },
            ),
            (
                READER,
                GuildRole {
                    position: 10,
                    grants: grants(Granted, &[]),
                },
            ),
        ]
        .into(),
        members,
        channels: [(FIRST, channel.clone()), (SECOND, channel)].into(),
    }
}

fn first(guild: &mut Guild) -> &mut Channel {
    guild.channels.get_mut(&FIRST).unwrap()
}

#[test]
fn channel_layers_resolve_read_and_post_independently() {
    use Permission::CreateMessage;
    use Target::{Everyone, Member, Role};
    use ViewChannel::{Denied, Granted};

    let mut guild = fixture();
    guild.everyone = grants(Denied, &[]);
    guild.members.get_mut(&user(3)).unwrap().roles = [READER, WRITER].into();
    let deny = overwrite(Some(Denied), &[], &[CreateMessage]);
    let allow = overwrite(Some(Granted), &[CreateMessage], &[]);
    let write_only = overwrite(Some(Denied), &[CreateMessage], &[]);
    let read_only = overwrite(Some(Granted), &[], &[CreateMessage]);
    let cases = [
        (
            1,
            vec![(Everyone, deny), (Member(user(1)), deny)],
            Granted,
            true,
        ),
        (2, vec![(Everyone, deny)], Denied, false),
        (2, vec![(Everyone, allow)], Granted, true),
        (3, vec![], Granted, true),
        (
            3,
            vec![(Everyone, deny), (Role(READER), allow)],
            Granted,
            true,
        ),
        (
            3,
            vec![(Role(READER), deny), (Role(WRITER), allow)],
            Denied,
            false,
        ),
        (
            3,
            vec![(Role(WRITER), deny), (Role(READER), allow)],
            Denied,
            false,
        ),
        (
            3,
            vec![(Role(WRITER), deny), (Member(user(3)), allow)],
            Granted,
            true,
        ),
        (
            3,
            vec![(Role(READER), allow), (Member(user(3)), write_only)],
            Denied,
            false,
        ),
        (3, vec![(Member(user(3)), read_only)], Granted, false),
        (
            3,
            vec![(Role(RoleId::Moderator), deny), (Member(user(2)), deny)],
            Granted,
            true,
        ),
    ];
    for (subject, overrides, expected_read, expected_post) in cases {
        first(&mut guild).overrides = overrides.into_iter().collect();
        let result = guild.evaluate().unwrap();
        let access = result[&FIRST].access[&user(subject)];
        assert_eq!(access.read, expected_read);
        assert_eq!(access.actions.create_message, expected_post);
    }
}

#[test]
fn guild_authority_uses_prior_rank_and_grants_only() {
    use Permission::{BanMember, ManageMemberRoles, ManageWorkspaceRoles};
    let mut guild = fixture();
    let (owner, actor, target) = (user(1), user(2), user(3));
    assert!(guild.may_assign(actor, target, WRITER));
    assert!(guild.may_moderate(actor, target));
    assert!(guild.may_assign(owner, target, RoleId::Moderator));
    assert!(guild.may_moderate(owner, actor));
    assert!(!guild.may_assign(actor, owner, WRITER));
    assert!(!guild.may_moderate(actor, owner));
    assert!(!guild.may_assign(actor, actor, WRITER));
    assert!(!guild.may_assign(actor, actor, RoleId::Moderator));
    assert!(!guild.may_moderate(actor, actor));
    assert!(!guild.may_assign(actor, target, RoleId::Moderator));
    assert!(!guild.may_assign(target, actor, WRITER));

    // A lower-ranked role still cannot delegate a power its grantor lacks.
    guild
        .roles
        .get_mut(&WRITER)
        .unwrap()
        .grants
        .permissions
        .insert(ManageWorkspaceRoles);
    assert!(!guild.may_assign(actor, target, WRITER));
    guild.roles.get_mut(&WRITER).unwrap().grants.permissions = PermissionSet::empty();
    guild.roles.get_mut(&WRITER).unwrap().position = 101;
    assert!(!guild.may_assign(actor, actor, WRITER));
    assert!(!guild.may_assign(actor, target, WRITER));
    guild
        .members
        .get_mut(&target)
        .unwrap()
        .roles
        .insert(RoleId::Moderator);
    assert!(!guild.may_assign(actor, target, READER));
    assert!(!guild.may_moderate(actor, target));

    // Channel overrides cannot create guild authority, even over a lower rank.
    guild.members.get_mut(&target).unwrap().roles.clear();
    guild
        .roles
        .get_mut(&RoleId::Moderator)
        .unwrap()
        .grants
        .permissions = PermissionSet::empty();
    first(&mut guild).overrides.insert(
        Target::Member(actor),
        overwrite(None, &[ManageMemberRoles, BanMember], &[]),
    );
    assert!(!guild.may_assign(actor, target, READER));
    assert!(!guild.may_moderate(actor, target));
}

#[test]
fn read_only_moderator_remains_present_and_can_moderate() {
    let mut guild = fixture();
    guild.policy = EncryptedChannelPolicy::RequireModeratorMembership;
    first(&mut guild).overrides.insert(
        Target::Role(RoleId::Moderator),
        overwrite(None, &[], &[Permission::CreateMessage]),
    );
    let result = guild.evaluate().unwrap();
    let channel = &result[&FIRST];
    let moderator = channel.access[&user(2)];
    assert_eq!(moderator.read, ViewChannel::Granted);
    assert!(moderator.actions.delete_message);
    assert!(!channel.can_post(device(2, 2)));
    assert!(channel.can_post(device(3, 3)));
    assert!(guild.may_moderate(user(2), user(3)));
    assert!(channel.membership.remove.is_empty());
    assert!(channel.blocks.is_empty());
    assert!(result[&SECOND].can_post(device(2, 2)));
}

#[test]
fn a_role_cannot_delegate_hidden_channel_privileges() {
    use Permission::CreateMessage;
    use ViewChannel::{Denied, Granted};
    let mut guild = fixture();
    let (actor, target) = (user(2), user(3));
    let channel = first(&mut guild);
    channel
        .overrides
        .insert(Target::Everyone, overwrite(Some(Denied), &[], &[]));
    channel
        .overrides
        .insert(Target::Role(READER), overwrite(Some(Granted), &[], &[]));
    // The grantor cannot read the channel.
    assert!(!guild.may_assign(actor, target, READER));
    first(&mut guild).overrides.insert(
        Target::Member(actor),
        overwrite(Some(Granted), &[], &[CreateMessage]),
    );
    // The target's dormant CreateMessage bit would become usable.
    assert!(!guild.may_assign(actor, target, READER));
    first(&mut guild).overrides.insert(
        Target::Role(READER),
        overwrite(Some(Granted), &[], &[CreateMessage]),
    );
    assert!(guild.may_assign(actor, target, READER));
    guild.members.get_mut(&actor).unwrap().banned = true;
    assert!(!guild.may_assign(actor, target, READER));
    assert!(!guild.may_moderate(actor, target));
}

#[test]
fn device_deltas_and_send_blocks_are_scoped_to_affected_channels() {
    use SendBlock::PendingRemoval;
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Change {
        None,
        LoseWrite,
        LoseReadHere,
        LoseReadEverywhere,
        Ban,
        Leave,
        Revoke,
    }
    use Change::{Ban, Leave, LoseReadEverywhere, LoseReadHere, LoseWrite, Revoke};

    let a = device(3, 3);
    let b = device(3, 4);
    let both = BTreeSet::from([a, b]);
    let none = BTreeSet::new();
    let one = BTreeSet::from([a]);
    for (change, here, there) in [
        (Change::None, &none, &none),
        (LoseWrite, &none, &none),
        (LoseReadHere, &both, &none),
        (LoseReadEverywhere, &both, &both),
        (Ban, &both, &both),
        (Leave, &both, &both),
        (Revoke, &one, &one),
    ] {
        let mut guild = fixture();
        match change {
            Change::None => (),
            LoseWrite => {
                first(&mut guild).overrides.insert(
                    Target::Member(a.user),
                    overwrite(None, &[], &[Permission::CreateMessage]),
                );
            }
            LoseReadHere => {
                first(&mut guild).overrides.insert(
                    Target::Member(a.user),
                    overwrite(Some(ViewChannel::Denied), &[], &[]),
                );
            }
            LoseReadEverywhere => guild.everyone.view = ViewChannel::Denied,
            Ban => guild.members.get_mut(&a.user).unwrap().banned = true,
            Leave => {
                guild.members.remove(&a.user);
            }
            Revoke => {
                guild
                    .members
                    .get_mut(&a.user)
                    .unwrap()
                    .current_devices
                    .remove(&a.id);
            }
        }
        let decisions = guild.evaluate().unwrap();
        for (id, expected) in [(FIRST, here), (SECOND, there)] {
            let decision = &decisions[&id];
            let retained = guild.channels[&id]
                .leaves
                .difference(expected)
                .copied()
                .collect();
            assert_eq!(
                decision.membership,
                MembershipDelta {
                    remove: expected.clone(),
                    retain: retained,
                    ..MembershipDelta::default()
                },
                "{change:?}"
            );
            assert_eq!(
                decision.blocks.contains(&PendingRemoval),
                !expected.is_empty()
            );
            assert_eq!(decision.can_post(device(1, 1)), expected.is_empty());
            assert_eq!(
                decision.can_post(b),
                expected.is_empty() && !(id == FIRST && change == LoseWrite)
            );
        }
        // Only an authenticated roster reflecting every removal clears the block.
        for (id, removed) in [(FIRST, here), (SECOND, there)] {
            guild
                .channels
                .get_mut(&id)
                .unwrap()
                .leaves
                .retain(|leaf| !removed.contains(leaf));
        }
        let reconciled = guild.evaluate().unwrap();
        assert!(reconciled
            .values()
            .all(|channel| channel.can_post(device(1, 1))));
        if change == Revoke {
            assert!(reconciled
                .values()
                .all(|channel| channel.can_post(b) && !channel.can_post(a)));
        }
    }
}

#[test]
fn read_grants_and_visible_leaves_do_not_authorize_admission() {
    let mut guild = fixture();
    let new = device(4, 5);
    let other = device(4, 6);
    guild.members.insert(
        new.user,
        Member {
            current_devices: [new.id, other.id].into(),
            ..Member::default()
        },
    );
    guild.everyone.view = ViewChannel::Denied;
    let decisions = guild.evaluate().unwrap();
    assert!(!decisions[&FIRST].membership.needs_admission.contains(&new));

    guild.everyone.view = ViewChannel::Granted;
    let decisions = guild.evaluate().unwrap();
    for decision in decisions.values() {
        assert_eq!(decision.membership.needs_admission, [new, other].into());
        assert!(decision.membership.add.is_empty());
        assert!(!decision.can_post(new));
        assert!(decision.can_post(device(1, 1)));
    }

    first(&mut guild).admitted.insert(new);
    let decisions = guild.evaluate().unwrap();
    assert_eq!(decisions[&FIRST].membership.add, [new].into());
    assert_eq!(decisions[&FIRST].membership.needs_admission, [other].into());
    assert_eq!(decisions[&FIRST].blocks, [SendBlock::PendingAdd].into());
    assert!(!decisions[&FIRST].can_post(new));
    assert!(decisions[&SECOND].membership.add.is_empty());

    first(&mut guild).leaves.insert(new);
    let decisions = guild.evaluate().unwrap();
    assert!(decisions[&FIRST].can_post(new));
    assert!(!decisions[&SECOND].can_post(new));
    // An injected sibling and an owner without admission must both leave.
    first(&mut guild).leaves.insert(other);
    first(&mut guild).admitted.remove(&device(1, 1));
    let decisions = guild.evaluate().unwrap();
    assert_eq!(
        decisions[&FIRST].membership.remove,
        [other, device(1, 1)].into()
    );
    assert!(!decisions[&FIRST].can_post(new));
}

#[test]
fn moderator_and_minimum_constraints_never_preserve_an_unauthorized_leaf() {
    use SendBlock::{MissingModerator, PendingAdd, PendingRemoval, TooFewUsers};
    let mut guild = fixture();
    guild.policy = EncryptedChannelPolicy::RequireModeratorMembership;
    let moderator = device(2, 2);
    first(&mut guild).leaves.remove(&moderator);
    let decisions = guild.evaluate().unwrap();
    assert_eq!(
        decisions[&FIRST].blocks,
        [MissingModerator(moderator.user), PendingAdd].into()
    );
    assert!(decisions[&SECOND].blocks.is_empty());

    // Two devices of the same user cannot replace the final peer.
    guild.members.remove(&user(1));
    guild
        .members
        .get_mut(&moderator.user)
        .unwrap()
        .current_devices
        .clear();
    let decisions = guild.evaluate().unwrap();
    let decision = &decisions[&SECOND];
    assert_eq!(decision.membership.remove, [device(1, 1), moderator].into());
    assert_eq!(
        decision.membership.retain,
        [device(3, 3), device(3, 4)].into()
    );
    assert_eq!(
        decision.blocks,
        [
            PendingRemoval,
            TooFewUsers,
            MissingModerator(moderator.user)
        ]
        .into()
    );
    assert!(!decision.can_post(device(3, 3)));
    assert!(decisions[&FIRST].membership.add.is_empty());
}

#[test]
fn two_user_channel_stays_suspended_after_the_last_peer_is_removed() {
    let mut guild = fixture();
    let peer = device(2, 2);
    let owner = device(1, 1);
    first(&mut guild).leaves = [owner, peer].into();
    first(&mut guild).admitted = [owner, peer].into();
    assert!(guild.evaluate().unwrap()[&FIRST].can_post(owner));
    guild.members.get_mut(&peer.user).unwrap().banned = true;
    let decisions = guild.evaluate().unwrap();
    assert_eq!(decisions[&FIRST].membership.remove, [peer].into());
    assert!(decisions[&FIRST].blocks.contains(&SendBlock::TooFewUsers));
    first(&mut guild).leaves.remove(&peer);
    let decisions = guild.evaluate().unwrap();
    assert_eq!(decisions[&FIRST].blocks, [SendBlock::TooFewUsers].into());
    assert!(!decisions[&FIRST].can_post(owner));
}

#[test]
fn decisions_are_identical_for_permuted_inputs() {
    use Permission::CreateMessage;
    let mut guild = fixture();
    guild.members.get_mut(&user(3)).unwrap().roles = [READER, WRITER].into();
    let channel = first(&mut guild);
    channel.overrides = [
        (Target::Role(WRITER), overwrite(None, &[CreateMessage], &[])),
        (Target::Role(READER), overwrite(None, &[], &[CreateMessage])),
    ]
    .into();
    channel.admitted.remove(&device(3, 3));
    channel.leaves.remove(&device(2, 2));
    let expected = guild.evaluate().unwrap();
    assert!(!expected[&FIRST].access[&user(3)].actions.create_message);
    assert_eq!(expected[&FIRST].membership.remove, [device(3, 3)].into());
    assert_eq!(expected[&FIRST].membership.add, [device(2, 2)].into());

    guild.roles = guild.roles.into_iter().rev().collect();
    guild.members = guild.members.into_iter().rev().collect();
    guild.channels = guild.channels.into_iter().rev().collect();
    for member in guild.members.values_mut() {
        member.roles = member.roles.iter().rev().copied().collect();
        member.current_devices = member.current_devices.iter().rev().copied().collect();
    }
    for channel in guild.channels.values_mut() {
        channel.overrides = channel.overrides.clone().into_iter().rev().collect();
        channel.leaves = channel.leaves.iter().rev().copied().collect();
        channel.admitted = channel.admitted.iter().rev().copied().collect();
    }
    assert_eq!(guild.evaluate().unwrap(), expected);
}

#[test]
fn a_partial_removal_does_not_unblock_sends_or_restore_access() {
    let mut guild = fixture();
    guild.members.get_mut(&user(3)).unwrap().banned = true;
    first(&mut guild).leaves.remove(&device(3, 3));
    let decisions = guild.evaluate().unwrap();
    assert_eq!(decisions[&FIRST].membership.remove, [device(3, 4)].into());
    assert!(decisions[&FIRST].membership.add.is_empty());
    assert!(!decisions[&FIRST].can_post(device(1, 1)));
    assert!(!decisions[&SECOND].can_post(device(1, 1)));
}

#[test]
fn invalid_or_ambiguous_snapshots_fail_as_a_whole() {
    use InvalidFixture::{AmbiguousDevice, Disabled, InvalidPermissions, UnknownRole};
    use Permission::CreateMessage;
    let mut guild = fixture();
    guild.policy = EncryptedChannelPolicy::Disabled;
    assert_eq!(guild.evaluate().unwrap_err(), Disabled);
    assert!(!guild.may_assign(user(1), user(3), WRITER));

    let mut guild = fixture();
    guild.roles.remove(&RoleId::Moderator);
    assert_eq!(guild.evaluate().unwrap_err(), UnknownRole);
    let mut guild = fixture();
    guild.everyone.permissions = PermissionSet::from_bits(1 << 12);
    assert_eq!(guild.evaluate().unwrap_err(), InvalidPermissions);
    let mut guild = fixture();
    first(&mut guild).overrides.insert(
        Target::Everyone,
        overwrite(None, &[CreateMessage], &[CreateMessage]),
    );
    assert_eq!(guild.evaluate().unwrap_err(), InvalidPermissions);
    let mut guild = fixture();
    first(&mut guild).leaves.insert(device(2, 3));
    assert_eq!(guild.evaluate().unwrap_err(), AmbiguousDevice);
    let mut guild = fixture();
    guild
        .members
        .get_mut(&user(3))
        .unwrap()
        .current_devices
        .insert(device(2, 2).id);
    assert_eq!(guild.evaluate().unwrap_err(), AmbiguousDevice);
}

#[test]
fn fixture_limits_are_checked_before_returning_any_decisions() {
    let mut guild = fixture();
    let channel = first(&mut guild);
    channel.leaves = (0..200).map(|i| device(i / 2 + 1, i + 1)).collect();
    channel.admitted.clone_from(&channel.leaves);
    channel.overrides = (0..164)
        .map(|i| (Target::Member(user(i)), Override::default()))
        .collect();
    assert!(guild.evaluate().is_ok());
    first(&mut guild)
        .overrides
        .insert(Target::Everyone, Override::default());
    assert_eq!(guild.evaluate().unwrap_err(), InvalidFixture::Limit);
    first(&mut guild).overrides.clear();
    first(&mut guild).leaves.insert(device(1, 201));
    assert_eq!(guild.evaluate().unwrap_err(), InvalidFixture::Limit);
    first(&mut guild).leaves.clear();
    first(&mut guild).admitted.insert(device(1, 201));
    assert_eq!(guild.evaluate().unwrap_err(), InvalidFixture::Limit);

    let mut guild = fixture();
    guild
        .members
        .extend((4..=100).map(|id| (user(id), Member::default())));
    assert!(guild.evaluate().is_ok());
    guild.members.insert(user(101), Member::default());
    assert_eq!(guild.evaluate().unwrap_err(), InvalidFixture::Limit);
    let mut guild = fixture();
    guild.members.get_mut(&user(3)).unwrap().current_devices =
        (10..=110).map(|id| device(3, id).id).collect();
    assert_eq!(guild.evaluate().unwrap_err(), InvalidFixture::Limit);
    let mut guild = fixture();
    guild.channels = (0..65)
        .map(|id| (ChannelId(Ulid(id)), Channel::default()))
        .collect();
    assert_eq!(guild.evaluate().unwrap_err(), InvalidFixture::Limit);
}

#[test]
fn guild_and_member_role_limits_cannot_be_bypassed_by_assignment() {
    let mut guild = fixture();
    for n in 100..159 {
        guild.roles.insert(
            RoleId::Custom(Ulid(n)),
            GuildRole {
                position: 1,
                grants: grants(ViewChannel::Denied, &[]),
            },
        );
    }
    let target = user(3);
    guild.members.get_mut(&target).unwrap().roles =
        (100..116).map(|n| RoleId::Custom(Ulid(n))).collect();
    assert!(guild.evaluate().is_ok());
    assert!(!guild.may_assign(guild.owner, target, WRITER));
    guild.members.get_mut(&target).unwrap().roles.insert(WRITER);
    assert_eq!(guild.evaluate().unwrap_err(), InvalidFixture::Limit);
    guild.members.get_mut(&target).unwrap().roles.clear();
    guild.roles.insert(
        RoleId::Custom(Ulid(159)),
        GuildRole {
            position: 1,
            grants: grants(ViewChannel::Denied, &[]),
        },
    );
    assert_eq!(guild.evaluate().unwrap_err(), InvalidFixture::Limit);
}

#[test]
fn a_required_moderator_must_have_an_authorized_leaf_even_after_reconciliation() {
    use SendBlock::{MissingModerator, PendingRemoval};
    let moderator = device(2, 2);
    for (banned, read, admitted) in [
        (true, ViewChannel::Granted, true),
        (false, ViewChannel::Denied, true),
        (false, ViewChannel::Granted, false),
    ] {
        let mut guild = fixture();
        guild.policy = EncryptedChannelPolicy::RequireModeratorMembership;
        guild.members.get_mut(&moderator.user).unwrap().banned = banned;
        let channel = first(&mut guild);
        channel.overrides.insert(
            Target::Member(moderator.user),
            overwrite(Some(read), &[], &[]),
        );
        if !admitted {
            channel.admitted.remove(&moderator);
        }
        let decisions = guild.evaluate().unwrap();
        assert_eq!(decisions[&FIRST].membership.remove, [moderator].into());
        assert_eq!(
            decisions[&FIRST].blocks,
            [PendingRemoval, MissingModerator(moderator.user)].into()
        );
        first(&mut guild).leaves.remove(&moderator);
        let decisions = guild.evaluate().unwrap();
        assert_eq!(
            decisions[&FIRST].blocks,
            [MissingModerator(moderator.user)].into()
        );
        assert!(!decisions[&FIRST].can_post(device(1, 1)));
        assert!(decisions[&FIRST].membership.add.is_empty());
        guild
            .members
            .get_mut(&moderator.user)
            .unwrap()
            .roles
            .clear();
        assert!(guild.evaluate().unwrap()[&FIRST].can_post(device(1, 1)));
    }
}
