//! Who is kept out, and when that is heeded.

use russh::keys::ssh_key::Fingerprint;

use super::*;
use crate::server::bans::Bans;

const ANN: Who = Who([1; 32]);
const BOB: Who = Who([2; 32]);

/// A key as `ssh-keygen -l` writes it.
fn key(who: Who) -> String {
    Fingerprint::Sha256(who.0).to_string()
}

#[test]
fn a_list_has_keys_and_networks_and_whatever_else_one_wants_to_remember() {
    let text = format!(
        "# whom, and why\n\n{} sold me an empty plot\n  192.0.2.7\n2001:db8:1::/48\tall of them\n",
        key(BOB)
    );
    let (bans, wrong) = Bans::read(&text);
    assert_eq!((bans.len(), wrong), (3, Vec::new()));
    let is_out = |who, from: &str| bans.has(who, Network::of(from.parse().unwrap()));
    assert!(is_out(BOB, "198.51.100.1"));
    assert!(!is_out(ANN, "198.51.100.1"));
    assert!(is_out(ANN, "192.0.2.7"));
    assert!(!is_out(ANN, "192.0.2.8"));
    assert!(is_out(ANN, "2001:db8:1:ffff::9"));
    assert!(!is_out(ANN, "2001:db8:2::9"));
}

#[test]
fn an_ipv4_ban_is_not_about_ipv6_and_everybody_can_be_kept_out() {
    let is_out = |list: &str, from: &str| {
        let (bans, _) = Bans::read(list);
        bans.has(ANN, Network::of(from.parse().unwrap()))
    };
    assert!(is_out("192.0.2.0/24", "192.0.2.9"));
    assert!(!is_out("192.0.2.0/24", "192.0.3.9"));
    assert!(is_out("0.0.0.0/0", "192.0.2.9"));
    assert!(!is_out("0.0.0.0/0", "c000:200::1"));
    assert!(is_out("::/0", "2001:db8::1"));
    assert!(!is_out("::/0", "192.0.2.9"));
    // One address of somebody who has all of its /64.
    assert!(is_out("2001:db8::5/128", "2001:db8::6"));
}

#[test]
fn a_line_that_makes_no_sense_is_named_and_the_others_count() {
    let short = &key(ANN)[..40];
    let text = format!("ANN\n192.0.2.7\n{short}\n192.0.2.0/99\n{}", key(BOB));
    let (bans, wrong) = Bans::read(&text);
    assert_eq!((bans.len(), wrong), (2, vec![1, 3, 4]));
}

#[tokio::test]
async fn a_list_is_heeded_when_it_changes_and_stays_when_it_cannot_be_read() {
    let folder = Folder::new("bans");
    let lobby = lobby(&folder);
    let file = folder.0.join("bans");
    let is_out = |who| lobby.admit(lobby.comer(who, house(0))).err() == Some(Denial::Banned);
    let mut last = Some(String::new());
    lobby.heed(&mut last).await;
    assert!(!is_out(BOB), "there is no list");

    // The remark is not in UTF-8.
    let old = [key(BOB).as_bytes(), b" d\xe9j\xe0 vu"].concat();
    std::fs::write(&file, old).unwrap();
    lobby.heed(&mut last).await;
    assert!(is_out(BOB) && !is_out(ANN));

    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    for _ in 0..2 {
        lobby.heed(&mut last).await;
        assert!(is_out(BOB) && last.is_none());
    }

    std::fs::remove_dir(&file).unwrap();
    std::fs::write(&file, "192.0.2.0").unwrap();
    lobby.heed(&mut last).await;
    assert!(is_out(BOB) && is_out(ANN), "that is house 0");
    std::fs::remove_file(&file).unwrap();
    lobby.heed(&mut last).await;
    assert!(!is_out(BOB) && !is_out(ANN));
}
