//! Freeze the public contract independently of the test-only encrypted evaluator.

use filament_core::{
    apply_channel_overrides, apply_channel_overwrite_legacy, base_permissions_legacy,
    compute_base_permissions, ChannelPermissionOverwrite, Permission, PermissionSet, Role,
};

#[test]
fn permission_names_and_stored_bit_positions_are_stable() {
    use Permission::{
        BanMember, CreateMessage, DeleteMessage, ManageChannelOverrides, ManageIpBans,
        ManageMemberRoles, ManageRoles, ManageWorkspaceRoles, PublishScreenShare, PublishVideo,
        SubscribeStreams, ViewAuditLog,
    };
    for (bit, (permission, name)) in [
        (ManageRoles, "manage_roles"),
        (ManageMemberRoles, "manage_member_roles"),
        (ManageWorkspaceRoles, "manage_workspace_roles"),
        (ManageChannelOverrides, "manage_channel_overrides"),
        (DeleteMessage, "delete_message"),
        (BanMember, "ban_member"),
        (ViewAuditLog, "view_audit_log"),
        (ManageIpBans, "manage_ip_bans"),
        (CreateMessage, "create_message"),
        (PublishVideo, "publish_video"),
        (PublishScreenShare, "publish_screen_share"),
        (SubscribeStreams, "subscribe_streams"),
    ]
    .into_iter()
    .enumerate()
    {
        let mut mask = PermissionSet::empty();
        mask.insert(permission);
        assert_eq!(mask.bits(), 1 << bit);
        assert_eq!(serde_json::to_value(permission).unwrap(), name);
        assert_eq!(
            serde_json::from_value::<Permission>(name.into()).unwrap(),
            permission
        );
    }
    assert!(serde_json::from_str::<Permission>(r#""view_channel""#).is_err());
    assert_eq!(base_permissions_legacy(Role::Member).bits(), 0x900);
    assert_eq!(base_permissions_legacy(Role::Moderator).bits(), 0xff2);
    assert_eq!(base_permissions_legacy(Role::Owner).bits(), 0xfff);
}

#[test]
fn plaintext_overrides_keep_their_existing_precedence() {
    let post = PermissionSet::from_bits(0x100);
    let allow = ChannelPermissionOverwrite {
        allow: post,
        ..Default::default()
    };
    let deny = ChannelPermissionOverwrite {
        deny: post,
        ..Default::default()
    };
    let base = compute_base_permissions(&[post, PermissionSet::from_bits(0x800)]);
    assert_eq!(
        apply_channel_overwrite_legacy(base, Some(deny)).bits(),
        0x800
    );
    for roles in [[allow, deny], [deny, allow]] {
        assert_eq!(
            apply_channel_overrides(false, base, Some(&deny), &roles, None),
            base
        );
        assert_eq!(
            apply_channel_overrides(false, base, None, &roles, Some(&deny)).bits(),
            0x800
        );
        assert_eq!(
            apply_channel_overrides(true, base, None, &roles, Some(&deny)).bits(),
            u64::MAX
        );
    }
}
