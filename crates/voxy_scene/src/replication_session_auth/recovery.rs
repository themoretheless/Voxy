use super::*;
use crate::SceneDocument;
use std::borrow::Cow;

fn snapshot(tick: u64) -> TickSnapshot {
    TickSnapshot::from_document(
        tick,
        SceneDocument {
            version: 1,
            objects: Vec::new(),
        },
    )
    .unwrap()
}

#[test]
fn key_generation_and_debug_output_are_usable() {
    let a = ReplicationKey::generate();
    let b = ReplicationKey::generate();
    assert_ne!(a.0, b.0);
    assert_eq!(format!("{a:?}"), "ReplicationKey([redacted])");
}

#[test]
fn failed_delta_does_not_spend_a_valid_reply_nonce() {
    let mut server = ReplicationServer::new(4, 2048);
    let mut client = ReplicationClient::new();
    let key = ReplicationKey::from_bytes([29; 32]);
    server.publish(snapshot(10)).unwrap();
    server.publish(snapshot(11)).unwrap();
    let base = snapshot(10);
    let baseline = SnapshotBaseline::Confirmed {
        tick: base.tick,
        state_crc32c: base.state_crc32c,
    };
    let delta = server.reply_authenticated(baseline, 8, &key).unwrap();
    assert!(client.accept_authenticated(delta, &key).is_err());
    assert_eq!(client.last_nonce(), None);
    let retry = server
        .reply_authenticated(client.request(), 8, &key)
        .unwrap();
    client.accept_authenticated(retry, &key).unwrap();
    assert_eq!(client.confirmed(), Some(&snapshot(11)));
}

#[test]
fn full_requires_a_valid_digest_and_cannot_move_the_confirmed_tick_backwards() {
    let mut client = ReplicationClient::new();
    client.accept(owned_full(snapshot(10))).unwrap();
    let mut bad = snapshot(11);
    bad.state_crc32c ^= 1;
    assert!(client.accept(owned_full(bad)).is_err());
    assert!(
        client
            .accept(SnapshotUpdate::Full(Cow::Owned(snapshot(9))))
            .is_err()
    );
    assert_eq!(client.confirmed(), Some(&snapshot(10)));
    // Retransmitting an identical image after a dropped acknowledgement is fine.
    client.accept(owned_full(snapshot(10))).unwrap();
}

#[test]
fn no_confirmation_means_no_up_to_date_acknowledgement() {
    let mut client = ReplicationClient::new();
    assert!(client.accept(SnapshotUpdate::UpToDate).is_err());
    assert!(client.confirmed().is_none());
}

#[test]
fn publish_must_preserve_last_good_state_after_a_malformed_snapshot() {
    let mut server = ReplicationServer::new(1, 2048);
    server.publish(snapshot(2)).unwrap();
    let mut bad = snapshot(3);
    bad.state_crc32c ^= 1;
    assert!(server.publish(bad).is_err());
    let SnapshotUpdate::Full(confirmed) = server.reply(SnapshotBaseline::Full).unwrap() else {
        panic!("lost last good snapshot");
    };
    assert_eq!(confirmed.tick, 2);
}

#[test]
fn invalid_direct_deltas_do_not_pass_just_because_the_crc_matches() {
    let base = snapshot(5);
    let mut client = ReplicationClient::new();
    client.accept(owned_full(base.clone())).unwrap();
    let mut delta = crate::SceneSnapshotDelta::diff(&base, &snapshot(6));
    delta.target_tick = 4;
    assert!(client.accept(SnapshotUpdate::Delta(delta)).is_err());
    assert_eq!(client.confirmed(), Some(&base));
}
