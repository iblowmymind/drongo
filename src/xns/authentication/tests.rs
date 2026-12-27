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
    assert_eq!(check(&dir, &strong(&dir, "John Smith", "secret", -1200)), Err(Problem::VerifierExpired));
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
fn a_server_being_installed_learns_that_its_domain_is_served() {
    // Services 11.2 asks for credentials as "*" of the domain typed for
    // the new server: any but "no such key" says it is served.
    let dir = directory();
    let ask = |domain: &str| {
        let any = Name::new("*", domain, "Xerox");
        let mut w = Writer::default();
        any.write(&mut w);
        any.write(&mut w);
        call(&dir, 2, 1, &w.long(1).done())
    };
    assert!(matches!(ask("Dunnock"), Outcome::Return(_)));
    assert_eq!(ask("Nowhere"), call_error(CallProblem::StrongKeyDoesNotExist, WhichArg::Initiator));
}

/// Credentials and verifier as a call carries them.
fn put(w: &mut Writer, c: &Credentials) {
    match c {
        Credentials::Strong { value, verifier } => {
            w.word(1).word(value.len() as u16);
            for v in value {
                w.word(*v);
            }
            w.word(verifier.len() as u16);
            for v in verifier {
                w.word(*v);
            }
        }
        Credentials::Simple { name, verifier } => {
            let mut n = Writer::default();
            name.write(&mut n);
            let nb = n.done();
            w.word(0).word((nb.len() / 2) as u16).bytes(&nb).word(1).word(verifier.unwrap_or(0));
        }
    }
}

fn simple(user: &str, password: &str) -> Credentials {
    Credentials::Simple { name: Name::new(user, "Dunnock", "Xerox"), verifier: Some(hash(password)) }
}

fn key_call(dir: &Directory, procedure: u16, c: &Credentials, rest: impl FnOnce(&mut Writer)) -> Outcome {
    let mut w = Writer::default();
    put(&mut w, c);
    rest(&mut w);
    call(dir, 2, procedure, &w.done())
}

#[test]
fn a_user_changes_their_own_simple_key_with_simple_credentials() {
    let dir = directory();
    assert_eq!(key_call(&dir, 7, &simple("John Smith", "secret"), |w| { w.word(hash("newer")); }), Outcome::Return(Vec::new()));
    assert_eq!(dir.db.simple_key(&Name::new("John Smith", "Dunnock", "Xerox")), Some(hash("newer")));
}

/// SDS 14 AuthenticateCallerForDelete and ...ForCreate refuse simple
/// credentials before anything else; a strong key's Change does too.
#[test]
fn creating_or_deleting_any_key_or_changing_a_strong_one_takes_strong_credentials() {
    let dir = directory();
    let tom = || { let mut n = Writer::default(); Name::new("Tom Sawyer", "Dunnock", "Xerox").write(&mut n); n.done() };
    let refused = auth_error(Problem::InappropriateCredentials);
    assert_eq!(key_call(&dir, 8, &simple("Tom Sawyer", "fence"), |w| { w.bytes(&tom()); }), refused, "DeleteSimpleKey");
    assert_eq!(key_call(&dir, 6, &simple("Tom Sawyer", "fence"), |w| { w.bytes(&tom()).word(1); }), refused, "CreateSimpleKey");
    assert_eq!(key_call(&dir, 4, &simple("Tom Sawyer", "fence"), |w| { w.word(0).word(0).word(0).word(0); }), refused, "ChangeStrongKey");
    assert!(dir.db.simple_key(&Name::new("Tom Sawyer", "Dunnock", "Xerox")).is_some());
}

/// Only the owner or an administrator of the name's domain deletes a key
/// (accessRightsInsufficient [notApplicable] for anyone else); a key that is
/// not there is ...DoesNotExist [initiator]; Create's errors are badName,
/// domainForNewKeyUnknown, ...AlreadyRegistered, and other for want of rights.
#[test]
fn key_updates_answer_with_the_key_stores_errors() {
    let dir = directory();
    let name = |o: &str, d: &str| { let mut n = Writer::default(); Name::new(o, d, "Xerox").write(&mut n); n.done() };
    let john = strong(&dir, "John Smith", "secret", 0);
    let tom = strong(&dir, "Tom Sawyer", "fence", 0);
    assert_eq!(key_call(&dir, 8, &john, |w| { w.bytes(&name("Tom Sawyer", "Dunnock")); }), call_error(CallProblem::AccessRightsInsufficient, WhichArg::NotApplicable));
    assert_eq!(key_call(&dir, 8, &john, |w| { w.bytes(&name("Nobody", "Dunnock")); }), call_error(CallProblem::Other, WhichArg::NotApplicable));
    assert_eq!(key_call(&dir, 8, &john, |w| { w.bytes(&name("John Smith", "Dunnock")); }), Outcome::Return(Vec::new()), "the owner deletes their own");
    assert_eq!(key_call(&dir, 8, &john, |w| { w.bytes(&name("John Smith", "Dunnock")); }), call_error(CallProblem::SimpleKeyDoesNotExist, WhichArg::Initiator));
    assert_eq!(key_call(&dir, 6, &john, |w| { w.bytes(&name("John Smith", "Dunnock")).word(9); }), call_error(CallProblem::Other, WhichArg::NotApplicable), "not an administrator");
    assert_eq!(key_call(&dir, 6, &tom, |w| { w.bytes(&name("John Smith", "Dunnock")).word(9); }), Outcome::Return(Vec::new()));
    assert_eq!(key_call(&dir, 6, &tom, |w| { w.bytes(&name("John Smith", "Dunnock")).word(9); }), call_error(CallProblem::SimpleKeyAlreadyRegistered, WhichArg::NotApplicable));
    assert_eq!(key_call(&dir, 6, &john, |w| { w.bytes(&name("John Smith", "Dunnock")).word(9); }), call_error(CallProblem::SimpleKeyAlreadyRegistered, WhichArg::NotApplicable), "told before the caller's rights");
    let mut known = Writer::default();
    clearinghouse_well_known().write(&mut known);
    let known = known.done();
    assert_eq!(key_call(&dir, 6, &tom, |w| { w.bytes(&known).word(9); }), call_error(CallProblem::BadName, WhichArg::NotApplicable));
    assert_eq!(key_call(&dir, 6, &tom, |w| { w.bytes(&name("Nobody", "Dunnock")).word(9); }), call_error(CallProblem::BadName, WhichArg::NotApplicable));
    assert_eq!(key_call(&dir, 6, &tom, |w| { w.bytes(&name("Nobody", "Elsewhere")).word(9); }), call_error(CallProblem::DomainForNewKeyUnknown, WhichArg::NotApplicable));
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
    assert_eq!(check(&dir, &strong(&dir, "John Smith", "secret", 5400)), Err(Problem::VerifierInvalid), "the usual window either way");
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

/// The verifier a server returns is the client's ticks plus one (SDS
/// ProcessStrongAuth), sealed with the conversation key as the client
/// sealed its own.
#[test]
fn the_returned_strong_verifier_is_the_clients_ticks_plus_one() {
    let dir = directory();
    let c = strong(&dir, "John Smith", "secret", 0);
    let a = check(&dir, &c).unwrap();
    let back = a.reply_verifier(&dir).unwrap();
    let mut stamp = crypto::ecb_decrypt(&a.conversation.unwrap(), block(&back).unwrap());
    for (s, h) in stamp.iter_mut().zip(dir.address.host) {
        *s ^= h;
    }
    let sent = a.stamp.unwrap();
    assert_eq!(u64::from_be_bytes(stamp), u64::from_be_bytes(sent) + 1);
    let carried = Agent { stamp: Some([0, 0, 0, 7, 0xff, 0xff, 0xff, 0xff]), ..a.clone() }.reply_verifier(&dir).unwrap();
    let mut stamp = crypto::ecb_decrypt(&a.conversation.unwrap(), block(&carried).unwrap());
    for (s, h) in stamp.iter_mut().zip(dir.address.host) {
        *s ^= h;
    }
    assert_eq!(stamp, [0, 0, 0, 8, 0, 0, 0, 0], "ticks that wrap carry into the time");
    assert_eq!(Agent { name: None, conversation: None, stamp: None }.reply_verifier(&dir), None, "simple credentials echo theirs");
}

#[test]
fn a_refused_check_is_reported_with_how_far_the_workstation_clock_is_off() {
    let dir = directory();
    let told = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let t = told.clone();
    dir.counters.refusals.set(std::sync::Arc::new(move |m: &str| t.lock().unwrap().push(m.to_string())));
    let stale = strong(&dir, "John Smith", "secret", -3 * 3600 - 1200);
    let _ = check(&dir, &stale);
    let mut w = Writer::default();
    Name::new("Nobody", "Dunnock", "Xerox").write(&mut w);
    dir.server.write(&mut w);
    w.long(1);
    let _ = call(&dir, 2, 1, &w.done());
    let told = told.lock().unwrap().clone();
    assert_eq!(told.len(), 2, "{told:?}");
    assert!(told[0].ends_with("were refused: verifierExpired (the workstation's clock is 3 hours 20 minutes behind this server's)."), "{told:?}");
    assert!(told[1].ends_with("were refused: Nobody:Dunnock:Xerox has no strong key."), "{told:?}");
}

#[test]
fn a_verifier_off_by_a_whole_time_zone_is_taken_but_a_late_one_is_not() {
    // A workstation whose clock is in local time is three hours off GMT
    // in a zone three hours from it.
    let dir = directory();
    for skew in [-3 * 3600, -3 * 3600 + 30, 5 * 3600, -14 * 3600] {
        assert!(check(&dir, &strong(&dir, "John Smith", "secret", skew)).is_ok(), "{skew}");
    }
    for skew in [-3 * 3600 - 20 * 60, -1200, 5400, 2 * 24 * 3600] {
        assert!(check(&dir, &strong(&dir, "John Smith", "secret", skew)).is_err(), "{skew}");
    }
}

/// SDS 14 KeyStoreImpl Create/ChangeStrongKey first ask DESFace
/// CheckKeyParity; a key with any byte of even parity is badKey
/// [notApplicable] (Authentication2 CallProblem badKey).
#[test]
fn a_strong_key_with_a_byte_of_even_parity_is_bad_key() {
    let dir = directory();
    let john = strong(&dir, "John Smith", "secret", 0);
    let ck = check(&dir, &john).unwrap().conversation.unwrap();
    let sealed = |k: crate::chs::crypto::Block| block_words(crypto::ecb_encrypt(&ck, k));
    let mut weak = crypto::strong_key("newer");
    weak[3] ^= 1;
    assert_eq!(key_call(&dir, 4, &john, |w| { for x in sealed(weak) { w.word(x); } }), call_error(CallProblem::BadKey, WhichArg::NotApplicable));
    let good = crypto::strong_key("newer");
    assert!(odd_parity(&good), "a key made from a password has odd parity");
    assert_eq!(key_call(&dir, 4, &john, |w| { for x in sealed(good) { w.word(x); } }), Outcome::Return(Vec::new()));
}

#[test]
fn this_server_makes_its_own_strong_credentials_for_a_server_whose_key_it_keeps() {
    let dir = directory();
    let me = Name::new("Drongo", "Dunnock", "Xerox");
    let b = own_credentials(&dir.db, &me, &dir.server, dir.address.host, 0).expect("the server's key is here");
    let c = Credentials::read(&mut Reader::new(&b)).unwrap();
    assert!(matches!(c, Credentials::Strong { .. }));
    assert_eq!(check(&dir, &c).unwrap().name, Some(me), "the recipient opens them as from the initiator");
    assert_eq!(own_credentials(&dir.db, &dir.server, &Name::new("Nowhere", "Dunnock", "Xerox"), dir.address.host, 0), None);
}

/// SDS 14 GVDS `AuthServerOpsImpl.CheckSimpleCredentials`: strong
/// credentials are inappropriateCredentials; the user's simple key comes
/// from `KeyStoreImpl.GetInitiatorsSimpleKey`, whose failure (no such
/// user, no simple key) is CallError [simpleKeyDoesNotExist, initiator]
/// (`RaiseCallError` with argument 1, mapped by `GenerateCallError`);
/// otherwise the answer is whether the verifier is that key: a wrong
/// password is FALSE, not an error.
#[test]
fn check_simple_credentials_answers_false_for_a_wrong_password_and_an_error_for_no_key() {
    let dir = directory();
    let check = |c: &Credentials| {
        let mut w = Writer::default();
        put(&mut w, c);
        call(&dir, 2, 2, &w.done())
    };
    assert_eq!(check(&simple("John Smith", "secret")), Outcome::Return(Writer::default().bool(true).done()));
    assert_eq!(check(&simple("John Smith", "wrong")), Outcome::Return(Writer::default().bool(false).done()));
    assert_eq!(check(&simple("Nobody", "secret")), call_error(CallProblem::SimpleKeyDoesNotExist, WhichArg::Initiator));
    assert_eq!(check(&Credentials::Simple { name: Name::default(), verifier: None }), call_error(CallProblem::SimpleKeyDoesNotExist, WhichArg::Initiator), "nobody's simple credentials name no key");
    assert_eq!(check(&strong(&dir, "John Smith", "secret", 0)), auth_error(Problem::InappropriateCredentials));
}

#[test]
fn version_3_of_check_simple_credentials_also_tells_the_distinguished_name() {
    let dir = directory();
    let mut args = Writer::default();
    put(&mut args, &simple("john smith", "secret"));
    let args = args.done();
    let mut results = Writer::default();
    Name::new("John Smith", "Dunnock", "Xerox").write(results.bool(true));
    assert_eq!(call(&dir, 3, 2, &args), Outcome::Return(results.done()));
    assert_eq!(call(&dir, 2, 2, &args), Outcome::Return(Writer::default().bool(true).done()));
}

#[test]
fn credentials_whose_conversation_key_is_not_of_odd_parity_are_refused() {
    let dir = directory();
    let sealed = |key: Block| {
        let mut w = Writer::default();
        w.bytes(&key).long((now(&dir) + 3600) as u32);
        Name::new("John Smith", "Dunnock", "Xerox").write(&mut w);
        let value = crypto::cbcc_encrypt(&dir.db.strong_key(&dir.server).unwrap(), &w.done());
        let mut stamp = [0u8; 8];
        stamp[..4].copy_from_slice(&(now(&dir) as u32).to_be_bytes());
        for (s, h) in stamp.iter_mut().zip(dir.address.host) {
            *s ^= h;
        }
        Credentials::Strong { value: value.chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect(), verifier: block_words(crypto::ecb_encrypt(&key, stamp)).to_vec() }
    };
    assert!(check(&dir, &sealed([1; 8])).is_ok());
    assert_eq!(check(&dir, &sealed([3; 8])), Err(Problem::CredentialsInvalid));
}

/// A Star whose own clock is 28 years back gets credentials of its own time,
/// and its verifiers are fresh by that; nobody else's of then are.
#[test]
fn a_workstation_with_a_clock_offset_is_known_by_its_own_time() {
    const YEARS: i64 = 10_227 * 86_400;
    let dir = directory();
    let star = Directory { shift: crate::time::Shift::seconds(-YEARS), ..Directory::clone(&dir) };
    assert!((now(&star) + YEARS - now(&dir)).abs() < 5);
    let c = strong(&star, "John Smith", "secret", 0);
    assert_eq!(check(&star, &c).unwrap().name, Some(Name::new("John Smith", "Dunnock", "Xerox")));
    assert_eq!(check(&dir, &c).map(|_| ()), Err(Problem::CredentialsExpired), "from a machine without one");
    assert_eq!(check(&star, &strong(&star, "John Smith", "secret", -700)).map(|_| ()), Err(Problem::VerifierExpired));
    assert!(check(&star, &strong(&star, "John Smith", "secret", YEARS)).is_err(), "the server's time is not its time");
    let c = simple("John Smith", "secret");
    assert!(check(&star, &c).is_ok(), "simple credentials have no time");
}
