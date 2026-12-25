use super::*;
use crate::mail::format::{note, Heading};
use crate::mail::routing::{optional_item, Recipient};
use crate::mail::{heading, Body, Message};
use crate::prefix::Prefix;
use crate::server::Server;
use crate::store::now_unix;
use crate::xns::mail::report;
use crate::xns::mail::routing::{Mail, Router};
use std::sync::Arc;

fn agent(name: &str) -> Agent {
    Agent { name: name.into(), password: format!("{name} word") }
}

fn free_address() -> String {
    std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().to_string()
}

/// A gateway with the private domain `private`, and a user with a mailbox.
fn gateway(tag: &str, private: &str, user: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-x400-{tag}-{private}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    let s = Server::start(p).unwrap();
    s.chs.create_object(&Name::parse(user, &Name::default())).unwrap();
    s.mail.add_mailbox(user).unwrap();
    s.mail.set_x400_own(Some(&Own { selector: private.into(), address: free_address(), country: "US".into(), private: private.into(), agent: agent(private) })).unwrap();
    s
}

/// Make `to` a partner of `s`, which its private domain is reached through.
fn know(s: &Server, to: &Server) {
    let own = to.mail.x400_own().unwrap();
    let p = Partner { code: format!("{} agent", own.private), selector: own.selector, address: own.address, agent: own.agent, ..Partner::default() };
    s.mail.add_x400_partner(&p).unwrap().unwrap();
    let reach = Reach::Private { administration: " ".into(), private: own.private.clone() };
    s.mail.add_x400_domain(&MessageDomain { code: own.private, partner: p.code, country: "US".into(), reach }).unwrap().unwrap();
}

fn pair(tag: &str) -> (Arc<Server>, Arc<Server>) {
    let (a, b) = (gateway(tag, "NEAR", "Ann Lee:Drongo:Xerox"), gateway(tag, "FAR", "Jim Fox:Drongo:Xerox"));
    know(&a, &b);
    know(&b, &a);
    (a, b)
}

fn send(from: &Server) {
    let own = from.mail.x400_own().unwrap();
    for p in from.mail.x400_partners().unwrap() {
        agent::send(from, &own, &p);
    }
}

fn post(s: &Server, from: &str, to: &[&str], parts: &[(u32, Body)]) -> i64 {
    let here = Name::parse(&s.name(), &Name::default());
    let from = Name::parse(from, &Name::default());
    let to: Vec<Recipient> = (5..).zip(to).map(|(id, n)| Recipient { id, report: Report::All, ..(*n).into() }).collect();
    let router = Router { store: &s.mail, db: &s.chs, here: &here, network: None };
    for r in &to {
        assert_eq!(router.refusal(&from, r, true), None);
    }
    router.post(Mail { originator: Some(&from), return_to: Some(&from), contents_type: heading::STANDARD_MESSAGE, optional: &[0, 0], parts }, &to).unwrap()
}

fn got(s: &Server, mailbox: &str) -> Vec<Message> {
    s.mail.deliveries(mailbox).unwrap().into_iter().map(|d| d.message).collect()
}

const JIM: &str = "Jim Fox:Xerox%Drongo:US%%FAR";
const ANN: &str = "Ann Lee:Xerox%Drongo:US%%NEAR";

fn heading(from: &str, to: &str, subject: &str) -> (u32, Body) {
    (heading::HEADING_PART, Heading { originator: Some(from.into()), to: vec![to.into()], subject: subject.into(), ..Heading::default() }.encode().into())
}

#[test]
fn mail_reaches_a_user_through_a_partner_and_can_be_answered() {
    let (a, b) = pair("answer");
    crate::mail::gateway::listen(&a);
    crate::mail::gateway::listen(&b);
    let file = b"a folder with things in it".to_vec();
    post(&a, "Ann Lee:Drongo:Xerox", &[JIM], &[heading("Ann Lee:Drongo:Xerox", JIM, "Caf\u{C2}e"), (heading::MULTINATIONAL_NOTE, note("At the caf\u{C2}e\rat five.").into()), (1, file.clone().into())]);
    assert_eq!(a.mail.gateway_queue_length(), 1);
    send(&a);
    assert_eq!((a.mail.gateway_queue_length(), a.mail.x400_partners().unwrap()[0].transfers.failure.clone()), (0, None));
    let mail = got(&b, "Jim Fox:Drongo:Xerox");
    assert_eq!(mail.len(), 1);
    let m = &mail[0];
    assert_eq!(m.originator, ANN);
    let part = |n| b.mail.part(m, n).unwrap();
    let h = Heading::decode(&part(0));
    assert_eq!((h.originator.as_deref(), h.to, h.subject.as_str()), (Some(ANN), vec!["Jim Fox:Drongo:Xerox".to_string()], "Caf\u{C2}e"));
    assert_eq!((m.parts[1].0, part(1)), (heading::MULTINATIONAL_NOTE, note("At the caf\u{C2}e\rat five.")));
    assert_eq!((m.parts[2].0, part(2)), (1, file));
    post(&b, "Jim Fox:Drongo:Xerox", &[ANN], &[heading("Jim Fox:Drongo:Xerox", ANN, "Re: Caf\u{C2}e")]);
    send(&b);
    let back = got(&a, "Ann Lee:Drongo:Xerox");
    assert_eq!(back.iter().map(|m| (m.originator.as_str(), m.contents_type)).filter(|m| m.1 == heading::STANDARD_MESSAGE).collect::<Vec<_>>(), [(JIM, heading::STANDARD_MESSAGE)]);
}

/// Services 11.2 `MGWMessageConversionImplD`.
#[test]
fn a_sender_hears_from_the_partner_who_has_the_message_and_who_has_not() {
    let (a, b) = pair("report");
    crate::mail::gateway::listen(&a);
    crate::mail::gateway::listen(&b);
    let id = post(&a, "Ann Lee:Drongo:Xerox", &[JIM, "Nobody There:Xerox%Drongo:US%FAR"], &[heading("Ann Lee:Drongo:Xerox", JIM, "Lunch")]);
    send(&a);
    assert!(a.mail.message(id).unwrap().is_some(), "kept until its fate is known");
    assert!(got(&a, "Ann Lee:Drongo:Xerox").is_empty());
    send(&b);
    let mail = got(&a, "Ann Lee:Drongo:Xerox");
    let told: Vec<_> = mail
        .iter()
        .flat_map(|m| {
            assert_eq!(m.contents_type, heading::REPORT);
            let item = optional_item(&m.optional, report::ITEM).unwrap();
            let report::About::Recipients { delivered, failed } = report::Report::read(&item).unwrap().about().unwrap() else { panic!("a list's") };
            delivered.into_iter().map(|d| (d.who.to_string(), d.id, None)).chain(failed.into_iter().map(|f| (f.who.to_string(), f.id, Some(f.reason)))).collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(told, [(JIM.to_string(), 5, None), ("Nobody There:Xerox%Drongo:US%FAR".to_string(), 6, Some(0))]);
    assert!(a.mail.message(id).unwrap().is_none(), "and then it goes");
}

#[test]
fn a_partner_that_gives_the_wrong_password_is_refused_and_the_mail_stays() {
    let (a, b) = pair("password");
    crate::mail::gateway::listen(&b);
    let mut own = a.mail.x400_own().unwrap();
    own.agent.password = "guess".into();
    a.mail.set_x400_own(Some(&own)).unwrap();
    post(&a, "Ann Lee:Drongo:Xerox", &[JIM], &[heading("Ann Lee:Drongo:Xerox", JIM, "Lunch")]);
    send(&a);
    assert_eq!(a.mail.x400_partners().unwrap()[0].transfers.failure.as_deref(), Some("Authentication failure."));
    assert_eq!(a.mail.gateway_queue_length(), 1);
    assert!(got(&b, "Jim Fox:Drongo:Xerox").is_empty());
}

#[test]
fn a_message_that_comes_twice_is_delivered_once() {
    let (a, b) = pair("twice");
    crate::mail::gateway::listen(&b);
    let id = post(&a, "Ann Lee:Drongo:Xerox", &[JIM], &[heading("Ann Lee:Drongo:Xerox", JIM, "Lunch")]);
    send(&a);
    // As if the partner's answer had been lost.
    a.mail.queue_for_gateway(id, now_unix(), &JIM.into()).unwrap();
    send(&a);
    assert_eq!(a.mail.gateway_queue_length(), 0);
    assert_eq!(got(&b, "Jim Fox:Drongo:Xerox").len(), 1);
}

/// Make `s` unable to put anything in a table.
fn close(s: &Server, table: &str) {
    s.mail.db.lock().execute_batch(&format!("CREATE TRIGGER closed BEFORE INSERT ON {table} BEGIN SELECT RAISE(ABORT, 'closed'); END")).unwrap();
}

#[test]
fn a_message_whose_report_cannot_be_kept_is_still_delivered_once() {
    let (a, b) = pair("unreported");
    crate::mail::gateway::listen(&b);
    close(&b, "gateway_queue");
    post(&a, "Ann Lee:Drongo:Xerox", &[JIM], &[heading("Ann Lee:Drongo:Xerox", JIM, "Lunch")]);
    send(&a);
    send(&a);
    assert_eq!(a.mail.gateway_queue_length(), 0);
    assert_eq!(got(&b, "Jim Fox:Drongo:Xerox").len(), 1);
}

#[test]
fn a_partner_that_cannot_keep_a_message_is_not_asked_again_at_once() {
    let (a, b) = pair("full");
    crate::mail::gateway::listen(&b);
    close(&b, "deliveries");
    post(&a, "Ann Lee:Drongo:Xerox", &[JIM], &[heading("Ann Lee:Drongo:Xerox", JIM, "Lunch")]);
    send(&a);
    assert_eq!(a.mail.gateway_queue_length(), 1);
    assert_eq!(a.mail.x400_partners().unwrap()[0].transfers.failure.as_deref(), Some("RTS temporary problem."));
}

#[test]
fn the_message_domain_that_fits_best_takes_the_mail() {
    let s = crate::mail::gateway::tests::store("x400-fit");
    let partner = |code: &str| s.add_x400_partner(&Partner { code: code.into(), ..Partner::default() }).unwrap();
    for code in ["one", "two", "three"] {
        assert_eq!(partner(code), Ok(()));
    }
    assert_eq!(partner("ONE"), Err(Refused::CodeKnown));
    let add = |code: &str, partner: &str, reach| s.add_x400_domain(&MessageDomain { code: code.into(), partner: partner.into(), country: "US".into(), reach }).unwrap();
    assert_eq!(add("ATT", "one", Reach::Administration("ATTMAIL".into())), Ok(()));
    assert_eq!(add("MCI", "two", Reach::Administration("MCI".into())), Err(Refused::AdministrationExists));
    assert_eq!(add("Acme", "two", Reach::Private { administration: "ATTMAIL".into(), private: "ACME".into() }), Ok(()));
    assert_eq!(add("Labs", "three", Reach::Organization("Labs".into())), Ok(()));
    assert_eq!(add("Labs 2", "none", Reach::Organization("Labs".into())), Err(Refused::NoSuchPartner));
    let route = |n: &str| s.x400_route(&Name::parse(n, &Name::default())).map(|(_, p)| p);
    assert_eq!(route("Ann:O:US%ATTMAIL%OTHER").as_deref(), Some("one"));
    assert_eq!(route("Ann:O:US%ATTMAIL").as_deref(), Some("one"));
    assert_eq!(route("Ann:O:US%ATTMAIL%ACME").as_deref(), Some("two"));
    assert_eq!(route("Ann:O:us%acme").as_deref(), Some("two"));
    assert_eq!(route("Ann:Labs%West:US%ATTMAIL%ACME").as_deref(), Some("three"));
    assert_eq!(route("Ann:O:FR%ATTMAIL"), None);
    assert_eq!(route("Ann:Sales:Acme"), None);
    s.rename_x400("two", "deux").unwrap().unwrap();
    assert_eq!(route("Ann:O:US%ACME").as_deref(), Some("deux"));
    s.delete_x400_partner("one").unwrap().unwrap();
    assert_eq!(route("Ann:O:US%ATTMAIL"), None, "the domains behind a partner go with it");
}

#[test]
fn a_name_too_long_to_write_is_answered_all_the_same() {
    let s = crate::mail::gateway::tests::store("x400-long");
    let g = Gateway { country: "US".into(), administration: "ATTMAIL".into(), private: "A PRIVATE DOMAIN".into(), organization: "An organization with a name".into(), units: vec!["Research".into()], person: crate::mail::rname::Person::Free("Ann Lee".into()), specific: Vec::new() };
    let n = s.x400_name(&g);
    assert_eq!(n, s.x400_name(&g));
    assert!(!n.too_long());
    let kept = s.x400_named(&n).unwrap();
    assert_eq!((kept.private, kept.organization, kept.units, kept.person.parts()), (g.private, g.organization, g.units, g.person.parts()));
}
