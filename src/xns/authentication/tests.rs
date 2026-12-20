use super::*;
use crate::xns::clearinghouse::tests::directory;

#[test]
fn the_simple_key_folds_case_and_takes_the_remainder_mod_65357() {
    assert_eq!(hash(""), 0);
    assert_eq!(hash("a"), 97);
    assert_eq!(hash("A"), 97);
    assert_eq!(u32::from(hash("ab")), (97u32 << 16 | 98) % 65357);
}

/// What a workstation does: get strong credentials for `user` to the
/// server, open them with its own key, and make a verifier for now.
fn strong(dir: &Directory, user: &str, password: &str, skew: i64) -> Credentials {
    strong_to(dir, user, password, skew, &dir.server)
}

/// The same, for credentials to `recipient`.
fn strong_to(dir: &Directory, user: &str, password: &str, skew: i64, recipient: &Name) -> Credentials {
    let mut w = Writer::default();
    Name::new(user, "Dunnock", "Xerox").write(&mut w);
    recipient.write(&mut w);
    w.long(0xfeed);
    let Outcome::Return(r) = call(dir, 2, 1, &w.done()) else { panic!("GetStrongCredentials returns") };
    let mut r = Reader::new(&r);
    let sealed = bytes(&r.words().unwrap());
    let pkg = crypto::cbcc_decrypt(&crypto::strong_key(password), &sealed).unwrap();
    let mut p = Reader::new(&pkg);
    assert_eq!(p.word().unwrap(), 1, "strong credentials");
    let value = p.words().unwrap();
    assert_eq!(p.long().unwrap(), 0xfeed, "the nonce comes back");
    assert!(Name::read(&mut p).unwrap().same(recipient));
    let ck = block(&[p.word().unwrap(), p.word().unwrap(), p.word().unwrap(), p.word().unwrap()]).unwrap();
    let t = (now(dir) + skew) as u32;
    let mut stamp = [0u8; 8];
    stamp[..4].copy_from_slice(&t.to_be_bytes());
    for (s, h) in stamp.iter_mut().zip(dir.address.host) {
        *s ^= h;
    }
    let verifier = block_words(crypto::ecb_encrypt(&ck, stamp)).to_vec();
    Credentials::Strong { value, verifier }
}

#[test]
fn strong_credentials_from_the_service_prove_who_the_caller_is() {
    let dir = directory();
    let c = strong(&dir, "John Smith", "secret", 0);
    let a = check(&dir, &c).unwrap();
    assert_eq!(a.name, Some(Name::new("John Smith", "Dunnock", "Xerox")));
    assert!(a.conversation.is_some());
}

#[test]
fn credentials_to_the_clearinghouse_services_well_known_name_are_good_at_this_server() {
    // ViewPoint 2.0's Installer logs on by asking for credentials to
    // Clearinghouse Service:CHServers:CHServers and calling with them.
    let dir = directory();
    let c = strong_to(&dir, "John Smith", "secret", 0, &clearinghouse_well_known());
    assert_eq!(check(&dir, &c).unwrap().name, Some(Name::new("John Smith", "Dunnock", "Xerox")));
}

#[test]
fn a_stale_strong_verifier_or_tampered_credentials_are_refused() {
    let dir = directory();
    assert_eq!(check(&dir, &strong(&dir, "John Smith", "secret", -3600)), Err(Problem::VerifierExpired));
    let Credentials::Strong { mut value, verifier } = strong(&dir, "John Smith", "secret", 0) else { unreachable!() };
    value[0] ^= 0x40;
    assert!(check(&dir, &Credentials::Strong { value, verifier }).is_err());
}

#[test]
fn credentials_for_someone_without_a_strong_key_are_refused() {
    let dir = directory();
    let mut w = Writer::default();
    Name::new("Nobody", "Dunnock", "Xerox").write(&mut w);
    dir.server.write(&mut w);
    w.long(1);
    assert_eq!(call(&dir, 2, 1, &w.done()), call_error(CallProblem::StrongKeyDoesNotExist, WhichArg::Initiator));
}

#[test]
fn a_user_changes_their_own_simple_key_but_not_anothers() {
    let dir = directory();
    let mut w = Writer::default();
    w.word(0);
    let mut n = Writer::default();
    Name::new("John Smith", "Dunnock", "Xerox").write(&mut n);
    let nb = n.done();
    w.word((nb.len() / 2) as u16).bytes(&nb).word(1).word(hash("secret")).word(hash("newer"));
    assert_eq!(call(&dir, 2, 7, &w.done()), Outcome::Return(Vec::new()));
    assert_eq!(dir.db.simple_key(&Name::new("John Smith", "Dunnock", "Xerox")), Some(hash("newer")));
    let mut w = Writer::default();
    w.word(0).word((nb.len() / 2) as u16).bytes(&nb).word(1).word(hash("newer"));
    Name::new("Tom Sawyer", "Dunnock", "Xerox").write(&mut w);
    assert_eq!(call(&dir, 2, 8, &w.done()), call_error(CallProblem::AccessRightsInsufficient, WhichArg::Client));
}

/// The SDS File Service takes a verifier up to ten hours old and any from
/// the future (ProcessStrongAuth); others keep the window either way.
#[test]
fn a_file_service_takes_a_verifier_hours_old_or_from_the_future_but_not_older_than_ten_hours() {
    let dir = directory();
    let fs = Freshness::NotOlderThan(36_000);
    let at = |skew| check_for(&dir, &strong(&dir, "John Smith", "secret", skew), &dir.server, fs);
    assert!(at(-3600).is_ok(), "an hour behind");
    assert!(at(7200).is_ok(), "two hours ahead");
    assert_eq!(at(-36_100), Err(Problem::VerifierExpired));
    assert_eq!(check(&dir, &strong(&dir, "John Smith", "secret", 7200)), Err(Problem::VerifierInvalid), "the usual window either way");
}

/// Services 11.2 AuthRecipientImpl: ten minutes either way; a verifier
/// from further ahead, or more than two days behind, is invalid rather
/// than expired.
#[test]
fn a_verifier_ten_minutes_off_passes_later_ones_are_invalid_and_earlier_ones_expired() {
    let dir = directory();
    let at = |skew| check(&dir, &strong(&dir, "John Smith", "secret", skew)).map(|_| ());
    assert_eq!(at(-590), Ok(()));
    assert_eq!(at(590), Ok(()));
    assert_eq!(at(700), Err(Problem::VerifierInvalid));
    assert_eq!(at(-700), Err(Problem::VerifierExpired));
    assert_eq!(at(-3 * 24 * 3600), Err(Problem::VerifierInvalid));
}

/// The verifier a server returns is the client's time plus one, sealed
/// with the conversation key as the client sealed its own.
#[test]
fn the_returned_strong_verifier_is_the_clients_time_plus_one() {
    let dir = directory();
    let c = strong(&dir, "John Smith", "secret", 0);
    let a = check(&dir, &c).unwrap();
    let back = a.reply_verifier(&dir).unwrap();
    let mut stamp = crypto::ecb_decrypt(&a.conversation.unwrap(), block(&back).unwrap());
    for (s, h) in stamp.iter_mut().zip(dir.address.host) {
        *s ^= h;
    }
    let sent = a.stamp.unwrap();
    let t = |b: &Block| u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
    assert_eq!(t(&stamp), t(&sent) + 1);
    assert_eq!(stamp[4..], sent[4..]);
    assert_eq!(Agent { name: None, conversation: None, stamp: None }.reply_verifier(&dir), None, "simple credentials echo theirs");
}
