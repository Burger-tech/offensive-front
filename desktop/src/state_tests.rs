use super::*;
use rand::{RngCore, SeedableRng};
use serde_json::json;

// Drive the real publisher and receiver through in-memory channels, without
// scheduling a socket reader or duplicating the snapshot schema here.
fn wire() -> (
    Wire,
    mpsc::Sender<Vec<u8>>,
    tokio::sync::mpsc::Receiver<Vec<u8>>,
) {
    let (tx, outgoing) = tokio::sync::mpsc::channel(2);
    let (incoming, rx) = mpsc::channel();
    (
        Wire {
            tx,
            rx,
            control: None,
            _online: None,
        },
        incoming,
        outgoing,
    )
}

fn decode(bytes: Vec<u8>) -> Result<State, ()> {
    let (wire, incoming, _outgoing) = wire();
    // Skip the greeting: start the client where a full or delta snapshot is expected.
    let fresh = serde_json::from_slice::<serde_json::Value>(&bytes)
        .ok()
        .and_then(|v| v.get("fresh")?.as_bool())
        .unwrap_or(true);
    let stage = if fresh {
        Stage::Initial
    } else {
        Stage::Playing(atlas().choice)
    };
    incoming.send(bytes).unwrap();
    Client(wire, std::cell::Cell::new(stage))
        .receive()
        .map_err(|_| ())?
        .ok_or(())
}

fn publish(g: &Game, fresh: bool) -> Vec<u8> {
    let (wire, _incoming, mut outgoing) = wire();
    let mut host = Host::default();
    host.guests[2] = Some(Guest {
        sent_replay: false,
        verifier: None,
        wire,
        fresh,
        rejected: false,
    });
    let mut humans = [false; N + 1];
    humans[1] = true;
    humans[2] = true;
    host.publish(g, &mut humans, 3, false, &Exchange::default());
    outgoing.try_recv().unwrap()
}

#[test]
fn full_and_delta_snapshots_round_trip() {
    let mut g = Game::desktop();
    g.eras = true;
    assert!(g.command(1, "attack", atlas().capitals[0] + 40, 35));
    g.desktop_tick(&[true; N + 1]);
    assert!(!g.delta.is_empty());
    for fresh in [true, false] {
        let s = decode(publish(&g, fresh)).unwrap();
        assert_eq!((s.seat, s.speed, s.steps, s.fresh), (2, 3, 1, fresh));
        assert!(s.eras && s.humans[2] && !s.humans[3]);
        assert_eq!(
            serde_json::to_value(s.realms).unwrap(),
            serde_json::to_value(&g.realms).unwrap()
        );
        if fresh {
            assert_eq!(s.runs.unwrap(), g.runs());
            assert!(s.tiles.is_empty());
        } else {
            assert!(s.runs.is_none());
            assert_eq!(s.tiles, g.delta);
        }
    }
}

#[test]
fn random_bytes_and_truncated_snapshots_are_rejected() {
    let bytes = publish(&Game::desktop(), true);
    assert!(decode(bytes.clone()).is_ok());
    let mut rng = rand::rngs::StdRng::seed_from_u64(5175);
    for size in (0..256).chain([1024, 4096, 65536, 16_000_001]) {
        let mut data = vec![0; size];
        rng.fill_bytes(&mut data);
        assert!(decode(data).is_err(), "accepted {size} random bytes");
    }
    for end in (0..bytes.len()).step_by(31).chain([bytes.len() - 1]) {
        assert!(
            decode(bytes[..end].to_vec()).is_err(),
            "accepted prefix of length {end}"
        );
    }
}

#[test]
fn invalid_indices_lengths_and_runs_are_rejected() {
    let valid: serde_json::Value =
        serde_json::from_slice(&publish(&Game::desktop(), true)).unwrap();
    let code = atlas().capitals[0] * 16 + 1;
    for (field, value) in [
        // Seat 1 is valid: an elected host can hand the original host its nation back.
        ("/seat", json!(0)),
        ("/seat", json!(N + 1)),
        ("/winner", json!(N + 1)),
        ("/speed", json!(2)),
        ("/difficulty", json!(3)),
        ("/humans", json!([])),
        ("/realms", json!([])),
        ("/tiles", json!([TILES * 16 + 1])),
        ("/runs", json!(null)),
        ("/runs", json!([[code, 0]])),
        ("/runs", json!([[code, usize::MAX]])),
        ("/runs", json!([[code, 1], [code, 1]])),
        ("/runs", json!([[code - 1, 1]])),
        ("/runs", json!([[usize::MAX, 1]])),
        ("/realms/1/ports", json!([TILES])),
        ("/realms/1/ports", json!(vec![atlas().capitals[0]; 201])),
        ("/realms/1/forts", json!([usize::MAX])),
    ] {
        let mut invalid = valid.clone();
        *invalid.pointer_mut(field).unwrap() = value;
        assert!(
            decode(serde_json::to_vec(&invalid).unwrap()).is_err(),
            "accepted invalid {field}"
        );
    }
}

#[test]
fn oversized_frame_disconnects_before_payload_is_sent() {
    let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
    let client = Client::connect(listener.local_addr().unwrap()).unwrap();
    let (mut peer, _) = listener.accept().unwrap();
    peer.write_all(&16_000_001u32.to_be_bytes()).unwrap();
    assert!(matches!(
        client.0.rx.recv_timeout(Duration::from_secs(3)),
        Err(mpsc::RecvTimeoutError::Disconnected)
    ));
    assert!(client.receive().is_err());
}
