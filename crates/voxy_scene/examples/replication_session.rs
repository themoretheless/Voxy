//! CPU-only authoritative replication session: full snapshot, delta, retry and reconnect.
use std::collections::BTreeMap;
use voxy_scene::{
    ObjectId, ReplicationClient, ReplicationServer, SceneDocument, SceneObject, SnapshotBaseline,
    SnapshotUpdate, TickSnapshot,
};

fn document(x: f32) -> SceneDocument {
    SceneDocument {
        version: 1,
        objects: vec![SceneObject {
            id: ObjectId("player".into()),
            parent: None,
            name: String::new(),
            active: true,
            translation: [x, 0.0, 0.0],
            precise_translation_bits: None,
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            components: BTreeMap::new(),
        }],
    }
}

fn main() {
    let mut server = ReplicationServer::new(4, 1024 * 1024);
    for (tick, x) in [(1, 0.0), (2, 1.0), (3, 2.0)] {
        server
            .publish(TickSnapshot::from_document(tick, document(x)).expect("snapshot"))
            .expect("publish");
    }
    let mut client = ReplicationClient::new();
    assert_eq!(client.request(), SnapshotBaseline::Full);
    client
        .accept(server.reply(client.request()).expect("full"))
        .expect("accept full");
    assert_eq!(client.confirmed().expect("confirmed").tick, 3);
    server
        .publish(TickSnapshot::from_document(4, document(3.0)).expect("snapshot"))
        .expect("publish");
    let request = client.request();
    let dropped = server.reply(request).expect("delta");
    assert!(matches!(dropped, SnapshotUpdate::Delta(_)));
    std::mem::drop(dropped);
    client
        .accept(server.reply(request).expect("retry"))
        .expect("accept retry");
    client.reset();
    client
        .accept(server.reply(client.request()).expect("reconnect"))
        .expect("accept reconnect");
    println!(
        "replication: tick={} x={}",
        client.confirmed().expect("state").tick,
        client.confirmed().expect("state").document.objects[0].translation[0]
    );
}
