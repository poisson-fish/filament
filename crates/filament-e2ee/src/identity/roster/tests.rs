use super::*;
use crate::{
    create_authorized_pairing_transfer, create_passphrase_backup, generate_key_package_batch,
    persist_root_identity, restore_authorized_backup, ConversationAudience,
    ExternalCommitRecoveryInfo, HistorySyncReceiver, HistorySyncSender, InMemoryKeyStore,
    LocalKeyStore, MlsClientState, MlsConversation, PairingReceiver, ScannedHistorySyncOffer,
    ScannedPairingOffer, StoreKey, DEFAULT_HISTORY_SYNC_TTL_SECS, DEFAULT_PAIRING_TTL_SECS,
};
use filament_core::GroupId;

const SCOPE: [u8; 32] = [7; 32];
const NOW: i64 = 1_800_000_000;

fn setup() -> (RootIdentityKey, MlsDevice, MlsDevice, DeviceRoster) {
    let root = RootIdentityKey::generate();
    let user = UserId::new();
    let first = MlsDevice::generate(user, DeviceId::new(), &root).unwrap();
    let second = MlsDevice::generate(user, DeviceId::new(), &root).unwrap();
    let roster = DeviceRoster::bootstrap(SCOPE, &root, &first).unwrap();
    (root, first, second, roster)
}

#[test]
fn authenticated_prefix_is_bound_to_both_signers_and_deployment() {
    let (root, a, b, mut roster) = setup();
    assert!(DeviceRoster::bootstrap([0; 32], &root, &a).is_err());
    assert!(roster.enroll(&root, &b, b.certificate()).is_err());
    assert!(roster
        .enroll(&RootIdentityKey::generate(), &a, b.certificate())
        .is_err());
    let proof = roster.enroll(&root, &a, b.certificate()).unwrap();
    let fork = roster.revoke(&root, &a, a.device_id()).unwrap();
    assert_eq!(proof.len(), RECORD_BYTES);
    for i in [0, 1, 3, 8, 36, 62, 88, 121, 184, 248, 311] {
        let mut changed = proof.clone();
        changed[i] ^= 1;
        assert!(roster.apply(&changed).is_err());
    }
    assert!(roster.apply(&proof[..311]).is_err());
    assert!(roster.apply(&[proof.as_slice(), &[0]].concat()).is_err());
    assert_eq!(roster.pin().revision(), 1);
    let mut alternate = DeviceRoster::restore(roster.pin(), roster.history()).unwrap();
    alternate.apply(&fork).unwrap();
    let head = roster.apply(&proof).unwrap();
    assert!(roster.apply(&proof).is_err());
    assert!(roster.apply(&fork).is_err());
    assert!(DeviceRoster::restore(head, alternate.history()).is_err());
    assert!(DeviceRoster::restore(head, &roster.history()[..RECORD_BYTES]).is_err());
    assert!(DeviceRoster::restore(head, &vec![0; MAX_HISTORY_BYTES + 1]).is_err());
    assert!(DeviceRoster::restore(
        RosterPin {
            deployment: [9; 32],
            ..head
        },
        roster.history()
    )
    .is_err());
    let restored = DeviceRoster::restore(head, roster.history()).unwrap();
    assert!(restored.permits(&a) && restored.permits(&b));
}

#[test]
fn retired_identifiers_and_keys_cannot_return_or_authorize_successors() {
    let (root, a, b, mut roster) = setup();
    roster
        .apply(&roster.enroll(&root, &a, b.certificate()).unwrap())
        .unwrap();
    let stale = roster.revoke(&root, &b, a.device_id()).unwrap();
    roster
        .apply(&roster.revoke(&root, &b, b.device_id()).unwrap())
        .unwrap();
    let mut restored = DeviceRoster::restore(roster.pin(), roster.history()).unwrap();
    assert!(!restored.permits(&b));
    assert!(restored.apply(&stale).is_err());
    assert!(restored.revoke(&root, &b, a.device_id()).is_err());
    assert!(restored.revoke(&root, &a, b.device_id()).is_err());
    let impostor = MlsDevice::generate(a.user_id(), b.device_id(), &root).unwrap();
    let recycled = root
        .certify_device(
            a.user_id(),
            DeviceId::new(),
            b.certificate()
                .device_signature_pubkey
                .as_slice()
                .try_into()
                .unwrap(),
        )
        .unwrap();
    for cert in [b.certificate(), impostor.certificate(), &recycled] {
        assert!(restored.enroll(&root, &a, cert).is_err());
    }
    restored
        .apply(&restored.revoke(&root, &a, a.device_id()).unwrap())
        .unwrap();
    assert!(!restored.permits(&a));
    assert!(restored.enroll(&root, &a, impostor.certificate()).is_err());
}

#[test]
fn welcome_and_recovery_check_all_leaves_without_consuming_live_state() {
    let (root, alice, _, mut ar) = setup();
    let (bob_root, bob, third, mut br) = setup();
    let kp = generate_key_package_batch(&bob, 1).unwrap().remove(0).blob;
    let id = GroupId::new();
    let (mut group, pending) =
        MlsConversation::create_two_member(id, &alice, br.identity(), &kp).unwrap();
    group.accept_pending_commit(&alice).unwrap();
    let state = MlsClientState {
        device: bob,
        conversations: vec![],
    };
    let other_scope = DeviceRoster::bootstrap([8; 32], &root, &alice).unwrap();
    let mut retired = DeviceRoster::restore(ar.pin(), ar.history()).unwrap();
    retired
        .apply(&ar.revoke(&root, &alice, alice.device_id()).unwrap())
        .unwrap();
    let welcome = pending.welcome_blob.as_deref().unwrap();
    let join = |r: &DeviceRoster| {
        state.join_authorized_welcome(id, ConversationAudience::DirectMessage, &[r, &br], welcome)
    };
    assert!(join(&retired).is_err());
    assert!(join(&other_scope).is_err());
    let joined = join(&ar).unwrap();
    assert!(group.verify_rosters(&[&ar, &ar]).is_err());
    assert!(group.verify_rosters(&[&ar]).is_err());
    let third_package = generate_key_package_batch(&third, 1)
        .unwrap()
        .remove(0)
        .blob;
    assert!(group
        .create_authorized_add_device(&alice, &[&ar, &br], third.user_id(), &third_package)
        .is_err());
    br.apply(
        &br.enroll(&bob_root, &joined.device, third.certificate())
            .unwrap(),
    )
    .unwrap();
    let add = group
        .create_authorized_add_device(&alice, &[&ar, &br], third.user_id(), &third_package)
        .unwrap();
    group.accept_pending_commit(&alice).unwrap();
    let info = ExternalCommitRecoveryInfo {
        group_id: id,
        epoch: add.epoch,
        suite: add.suite,
        group_info_blob: add.group_info_blob.unwrap(),
    };
    assert!(joined
        .prepare_authorized_recovery(&[&ar, &br], &info)
        .is_ok());
    br.apply(
        &br.revoke(&bob_root, &joined.device, third.device_id())
            .unwrap(),
    )
    .unwrap();
    assert!(joined
        .prepare_authorized_recovery(&[&ar, &br], &info)
        .is_err());
    assert!(group.verify_rosters(&[&ar, &br]).is_err());
    ar.apply(&ar.revoke(&root, &alice, alice.device_id()).unwrap())
        .unwrap();
    assert!(joined.conversations[0].verify_rosters(&[&ar, &br]).is_err());
}

#[test]
fn revoked_endpoint_cannot_receive_history_backup_or_pairing_secrets() {
    let (root, a, b, mut roster) = setup();
    let source = InMemoryKeyStore::new();
    persist_root_identity(&source, StoreKey::root_identity(), &root).unwrap();
    let dest = InMemoryKeyStore::new();
    let pass = "a sufficiently long test passphrase";
    let backup = create_passphrase_backup(&source, a.user_id(), pass).unwrap();
    let pairing = |id| {
        let receiver =
            PairingReceiver::begin(a.user_id(), id, NOW, DEFAULT_PAIRING_TTL_SECS).unwrap();
        ScannedPairingOffer::from_qr_payload(&receiver.qr_payload().unwrap(), NOW).unwrap()
    };
    assert!(
        create_authorized_pairing_transfer(&roster, &a, &root, &pairing(b.device_id()), NOW)
            .is_ok()
    );
    roster
        .apply(&roster.enroll(&root, &a, b.certificate()).unwrap())
        .unwrap();
    restore_authorized_backup(
        &InMemoryKeyStore::new(),
        &roster,
        &b,
        pass,
        backup.as_bytes(),
    )
    .unwrap();
    let mut rx = HistorySyncReceiver::begin(&b, NOW, DEFAULT_HISTORY_SYNC_TTL_SECS).unwrap();
    let offer =
        ScannedHistorySyncOffer::from_payload(&rx.offer_payload().unwrap(), &a, NOW).unwrap();
    let mut tx = HistorySyncSender::begin(&a, &source, offer).unwrap();
    let page = tx.next_authorized_page(&roster, &a, &source, NOW).unwrap();
    roster
        .apply(&roster.revoke(&root, &a, b.device_id()).unwrap())
        .unwrap();
    assert!(rx
        .import_authorized_page(&roster, &b, &dest, &page, NOW)
        .is_err());
    assert!(tx.next_authorized_page(&roster, &a, &source, NOW).is_err());
    assert!(
        create_authorized_pairing_transfer(&roster, &a, &root, &pairing(b.device_id()), NOW)
            .is_err()
    );
    assert!(
        create_authorized_pairing_transfer(&roster, &b, &root, &pairing(DeviceId::new()), NOW)
            .is_err()
    );
    assert!(restore_authorized_backup(&dest, &roster, &b, pass, backup.as_bytes()).is_err());
    assert!(dest.list_keys().unwrap().is_empty());
}
