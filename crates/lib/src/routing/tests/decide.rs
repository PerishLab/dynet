use super::{Course, Ground, Refusal, Sight, Told, decide};
use crate::{Bearing, Domain, Ledger, Manifest, Name};
use serde_json::json;

fn manifest(fallback: &str) -> Manifest {
    Manifest::read(
        &json!({
            "version": 1,
            "nodes": [
                {"label": "fixture/stream", "protocol": "vmess", "server": "node.example",
                 "port": 443, "uuid": "00000000-0000-0000-0000-000000000000"},
                {"label": "fixture/drained", "protocol": "vmess", "server": "other.example",
                 "port": 443, "uuid": "00000000-0000-0000-0000-000000000000"},
            ],
            "clusters": [
                {"name": "stream", "nodes": ["fixture/stream"]},
                {"name": "off", "nodes": ["fixture/stream"], "disabled": true},
                {"name": "empty", "nodes": ["fixture/drained"]},
                {"name": "shared", "pool": "stream"},
            ],
            "rules": [{"exact": "claimed.example", "cluster": "stream"}],
            "drain": {"nodes": ["fixture/drained"]},
            "fallback": fallback,
        })
        .to_string(),
    )
    .unwrap()
}

#[test]
fn fallback() {
    let mut ledger = Ledger::default();
    let issued = "192.0.2.1".parse().unwrap();
    let claimed = Domain::new("claimed.example").unwrap();
    let stream = Name::new("stream").unwrap();
    ledger.record(issued, (&claimed, &stream), (60, 0));
    for address in [issued, "192.0.2.2".parse().unwrap()] {
        let sight = Sight {
            told: Told::read("unclaimed.example", false),
            address,
            bearing: Bearing::Stream,
        };
        let direct = decide(&manifest("direct"), &ledger, &sight);
        assert_eq!(direct.course(), &Course::Direct);
        assert_eq!(direct.ground(), Ground::Unclaimed);
        let managed = decide(&manifest("shared"), &ledger, &sight);
        assert_eq!(
            managed.course(),
            &Course::Through(Name::new("shared").unwrap())
        );
        assert_eq!(managed.ground(), Ground::Fallback);
    }
}

#[test]
fn refusals() {
    for (cluster, bearing, refusal) in [
        ("off", Bearing::Stream, Refusal::Disabled),
        ("empty", Bearing::Stream, Refusal::Empty),
        ("stream", Bearing::Datagram, Refusal::Unborne),
    ] {
        let sight = Sight {
            told: Told::read("unclaimed.example", false),
            address: "192.0.2.1".parse().unwrap(),
            bearing,
        };
        let decision = decide(&manifest(cluster), &Ledger::default(), &sight);
        assert_eq!(decision.ground(), Ground::Fallback);
        assert_eq!(
            decision.course(),
            &Course::Refused(Name::new(cluster).unwrap(), refusal)
        );
    }
}
