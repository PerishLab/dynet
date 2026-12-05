use super::admission::Admission;
use super::call::Call;
use crate::control::Payload;
use crate::inbound::Held;
use crate::inbound::evidence::{Evidence, Resolution, dns};
use crate::resolver::{Answer, Chain};
use serde_json::{Value, json};
use std::sync::Mutex;

fn policy(suffix: &str, fallback: &str) -> Held {
    let loaded = crate::manifest::load(
        &json!({
            "version": 1,
            "nodes": [{"label": "fixture/silent", "protocol": "vmess", "server": "127.0.0.1",
                "port": 1, "uuid": "6f1c2a3b-0000-4000-8000-000000000001", "udp": true}],
            "clusters": [{"name": "proxy", "nodes": ["fixture/silent"]},
                {"name": "default", "pool": "proxy"}],
            "rules": [{"suffix": suffix, "cluster": "proxy"}],
            "fallback": fallback,
        })
        .to_string(),
    )
    .unwrap();
    Held::new(
        Payload {
            loaded,
            upstream: "127.0.0.53".parse().unwrap(),
            retain: 86400,
            projection: None,
        },
        None,
    )
    .unwrap()
}

fn ask(held: &Held, name: &str) -> Call {
    let framed = crate::resolver::ask(name, 1).unwrap();
    Call::new(held, framed[2..].to_vec(), "127.0.0.1:1".parse().unwrap()).unwrap()
}

#[test]
fn isolation() {
    let held = policy("proxy.invalid", "direct");
    let proxy = ask(&held, "node.proxy.invalid");
    let direct = ask(&held, "domestic.invalid");
    let admission = Admission::new(None);
    let permits: Vec<_> = (0..16).map(|_| admission.enter(&proxy).unwrap()).collect();
    assert!(admission.enter(&proxy).is_none());
    let direct = admission.enter(&direct).unwrap();
    drop(permits);
    assert!(admission.enter(&proxy).is_some());
    drop(direct);
}

#[test]
fn direct() {
    let held = policy("proxy.invalid", "direct");
    let call = ask(&held, "domestic.invalid");
    let admission = Admission::new(None);
    let permits: Vec<_> = (0..16).map(|_| admission.enter(&call).unwrap()).collect();
    assert!(admission.enter(&call).is_none());
    drop(permits);
    assert!(admission.enter(&call).is_some());
}

#[test]
fn snapshot() {
    let held = policy("proxy.invalid", "direct");
    let direct = ask(&held, "domestic.invalid");
    let proxy = ask(&held, "node.proxy.invalid");
    let later = policy("domestic.invalid", "direct");
    let claimed = ask(&later, "domestic.invalid");
    assert!(claimed.cluster.is_some());
    drop(held);
    assert!(direct.cluster.is_none());
    assert_eq!(proxy.cluster.unwrap().get(), "proxy");
}

#[test]
fn fallback() {
    for (fallback, cluster, source) in [
        ("direct", None, "upstream"),
        ("default", Some("default"), "cluster"),
    ] {
        let mode = if cluster.is_some() {
            "cluster"
        } else {
            "direct"
        };
        let mut held = policy("proxy.invalid", fallback);
        held.generation = 1;
        let call = ask(&held, "domestic.invalid");
        assert_eq!(call.cluster.as_ref().map(dynet_core::Name::get), cluster);
        assert!(call.rule.is_none());

        let claimed = ask(&held, "node.proxy.invalid");
        assert_eq!(claimed.cluster.unwrap().get(), "proxy");
        assert!(claimed.rule.is_some());

        let reply = Chain {
            addresses: vec![Answer {
                address: "192.0.2.1".parse().unwrap(),
                life: 60,
            }],
            ..Chain::default()
        }
        .project(&call.asked, &call.query)
        .unwrap();
        let rows = Mutex::new(Vec::<Value>::new());
        dns(
            &|event| {
                let Evidence::Line(line) = event else {
                    panic!("missing DNS evidence");
                };
                rows.lock()
                    .unwrap()
                    .push(serde_json::from_str(line).unwrap());
            },
            Resolution {
                query: &call.query,
                generation: call.generation,
                rule: call.rule.as_ref(),
                cluster: call.cluster.as_ref(),
                source: call.source.get(),
            },
            Some(&reply),
        );
        let rows = rows.into_inner().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["rule"], "default");
        assert_eq!(rows[0]["source"], source);
        assert_eq!(rows[1]["address"], "192.0.2.1");
        for row in rows {
            assert_eq!(row["policy"], mode);
            assert_eq!(row.get("cluster"), cluster.map(|name| json!(name)).as_ref());
        }
    }
}

#[test]
fn malformed() {
    let held = policy("proxy.invalid", "direct");
    assert!(Call::new(&held, vec![0; 12], "127.0.0.1:1".parse().unwrap()).is_err());
}

#[test]
fn seating() {
    let tcp = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
    let address = tcp.local_addr().unwrap();
    let std::net::SocketAddr::V4(address) = address else {
        panic!()
    };
    assert!(super::seat(address).is_err());
    let udp = std::net::UdpSocket::bind(address).unwrap();
    drop(tcp);
    assert!(super::seat(address).is_err());
    drop(udp);
    let sockets = super::seat(address).unwrap();
    assert_eq!(
        sockets.0.local_addr().unwrap(),
        sockets.1.local_addr().unwrap()
    );
    assert!(crate::host::Veil::attended(*address.ip(), address.port()));
    drop(sockets.1);
    assert!(!crate::host::Veil::attended(*address.ip(), address.port()));
}
