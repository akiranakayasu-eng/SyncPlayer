use syncplayer_proto::sp2;

const VEC: &str = include_str!("../../../docs/design/sync2-vectors.json");

fn hex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}
fn enc(b: &[u8]) -> String {
    b.iter().map(|x| format!("{:02x}", x)).collect()
}

#[test]
fn matches_vectors() {
    let v: serde_json::Value = serde_json::from_str(VEC).unwrap();
    let pass = v["passphrase"].as_str().unwrap();
    assert_eq!(enc(&sp2::pbkdf2_key(pass, 600_000)), v["pbkdf2"]["K"].as_str().unwrap());
    let k = sp2::derive(pass, 600_000);
    assert_eq!(enc(&k.k_auth), v["hkdf"]["K_auth(info=auth)"].as_str().unwrap());
    assert_eq!(enc(&k.k_aead), v["hkdf"]["K_aead(info=aead)"].as_str().unwrap());
    assert_eq!(enc(&k.room), v["hkdf"]["room(info=room,8)"].as_str().unwrap());

    let u = &v["udp"];
    let mut sender = [0u8; 8];
    sender.copy_from_slice(&hex(u["sender"].as_str().unwrap()));
    let n = u["n"].as_u64().unwrap();
    let body = u["body_utf8"].as_str().unwrap().as_bytes();
    let d = sp2::seal(&k, &sender, n, body);
    assert_eq!(enc(&d), u["datagram"].as_str().unwrap());
    let o = sp2::open(&k, &d).unwrap();
    assert_eq!((o.sender, o.n, o.body.as_slice()), (sender, n, body));
    let mut bad = d.clone();
    *bad.last_mut().unwrap() ^= 1;
    assert!(sp2::open(&k, &bad).is_none());
    let other = sp2::derive("AAAA-BBBB-CC", 1000);
    assert!(sp2::open(&other, &d).is_none());

    let t = &v["tcp"];
    let (c, s) = (hex(t["c"].as_str().unwrap()), hex(t["s"].as_str().unwrap()));
    assert_eq!(enc(&sp2::server_proof(&k, &c, &s)), t["srv_proof"].as_str().unwrap());
    assert_eq!(enc(&sp2::client_proof(&k, &c, &s)), t["cli_proof"].as_str().unwrap());
    let ks = sp2::session_key(&k, &c, &s);
    assert_eq!(enc(&ks), t["K_s(info=c||s)"].as_str().unwrap());
    let pt = t["plaintext_utf8"].as_str().unwrap().as_bytes();
    let rec = sp2::seal_record(&ks, 0, 0, pt);
    assert_eq!(enc(&rec), t["record0"].as_str().unwrap());
    assert_eq!(sp2::open_record(&ks, 0, 0, &rec[4..]).unwrap(), pt);
    assert!(sp2::open_record(&ks, 0, 1, &rec[4..]).is_none());
}
