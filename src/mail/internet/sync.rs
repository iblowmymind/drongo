//! Bringing each linked account's new mail in, marking there what its owner
//! has read or answered, and sending what waits for the internet.

use super::imap::{self, Inbox, Open};
use super::outgoing::{self, Sender};
use super::smtp;
use super::{incoming, telling, tls, Account, Answers, Delivered, Found, Leaving, Link, Looked, Taken};
use crate::chs::Name;
use crate::mail::format::Heading;
use crate::mail::routing::Recipient;
use crate::mail::{heading, Store};
use crate::server::Server;
use crate::store::now_unix;
use crate::xns::mail::report::Reason;
use crate::xns::mail::routing::{postmaster, send_note, Router};
use std::io::{Read, Write};
use std::sync::Arc;

/// How often each account is looked at, and how long a message that could
/// not go now waits.
const EVERY: i64 = 60;
const LATER: i64 = 5 * 60;
/// How long until an account whose password was refused is tried again: a
/// provider may lock one that is tried all the time.
const REFUSED: i64 = 30 * 60;
/// The most messages of one account fetched at a time, so that others get
/// their turn.
const AT_A_TIME: usize = 200;
/// How often a message is asked for before its owner is told of it instead.
const MAX_TRIES: u32 = 5;
/// How far before the last look the mail is looked through again when the
/// provider has numbered it anew.
const OVERLAP: i64 = 2 * super::DAY;

const SOURCE: &str = "Mail Service";

/// What a trial of an account found.
pub struct Tried {
    inbox: Inbox,
    start: i64,
    found: Vec<u32>,
}

/// Names for the addresses of a message, kept by the store.
struct Book<'a>(&'a Store);

impl incoming::Names for Book<'_> {
    fn name(&mut self, address: &str) -> String {
        self.0.internet_name(address).unwrap_or_default()
    }
}

/// Log on to both servers of an account, and look what is there.  Nothing
/// is changed at either.
fn attempt(l: &Link, now: i64) -> imap::Result<Tried> {
    let mut read = imap::Client::greet(tls::to_read(&l.at.read)?)?;
    read.log_on(&l.login, &l.password)?;
    let inbox = read.open(Open::ReadOnly)?;
    let start = now - i64::from(l.days) * super::DAY;
    let found = if l.days == 0 { Vec::new() } else { read.since(imap::Day::of(start))? };
    read.log_out();
    let mut send = tls::to_send(&l.at.send)?;
    send.log_on(&l.login, &l.password)?;
    send.leave();
    Ok(Tried { inbox, start, found: found.into_iter().filter(|u| *u < inbox.next).collect() })
}

/// Link an account to a mailbox, once it was tried; else why not.
pub fn link(server: &Server, mailbox: &str, l: Link) -> Result<(), String> {
    let m = &server.mail;
    if !m.internet_allowed() {
        return Err("Internet mail is not turned on.".into());
    }
    if !m.has_mailbox(mailbox) {
        return Err(format!("{mailbox} has no mailbox."));
    }
    let l = l.tidy().map_err(|w| w.text().to_string())?;
    let tried = attempt(&l, now_unix()).map_err(|e| e.to_string())?;
    m.keep_account(&server.prefix.sealer, mailbox, &l, tried.inbox, tried.start, &tried.found).map_err(|e| e.to_string())?;
    server.log(SOURCE, &format!("{mailbox} linked an internet mail account."));
    Ok(())
}

/// Look at every account whose turn it is, each on its own thread, and send
/// what waits.
pub fn run_due(server: &Arc<Server>, now: i64) {
    let m = &server.mail;
    if !m.internet_allowed() {
        return;
    }
    for a in m.accounts().unwrap_or_default() {
        if !a.is_due(now) {
            continue;
        }
        let s = server.clone();
        std::thread::spawn(move || check(&s, &a));
    }
    for user in m.senders(now).unwrap_or_default() {
        let s = server.clone();
        std::thread::spawn(move || send_waiting(&s, &user, now));
    }
}

/// Bring in an account's new mail, and make the marks owed.
pub fn check(server: &Server, a: &Account) {
    let m = &server.mail;
    let Some(_busy) = m.internet.hold(&a.mailbox) else { return };
    // It may have changed while another thread was at it.
    let Ok(Some(a)) = m.account(&a.mailbox) else { return };
    let done = log_on(server, &a).and_then(|mut c| {
        let done = bring(server, &a, &mut c).and_then(|()| mark(server, &a, &mut c));
        c.log_out();
        done
    });
    let due = now_unix() + if matches!(done, Err(imap::Failure::LogOn(_))) { REFUSED } else { EVERY };
    let failure = done.err().map(|e| e.to_string());
    if failure.is_some() && failure != a.failure {
        server.log_failure(SOURCE, &format!("Internet mail of {}: {}", a.mailbox, failure.as_deref().unwrap_or_default()));
    }
    let _ = m.note_check(&a, now_unix(), due, failure.as_deref());
}

fn log_on(server: &Server, a: &Account) -> imap::Result<imap::Client<tls::Line>> {
    let mut c = imap::Client::greet(tls::to_read(&a.at.read)?)?;
    let password = server.mail.password(&server.prefix.sealer, a).ok_or_else(no_password)?;
    c.log_on(&a.login, &password)?;
    Ok(c)
}

fn no_password() -> imap::Failure {
    imap::Failure::Here("the password kept here can't be read".into())
}

fn own(e: crate::prefix::Error) -> imap::Failure {
    imap::Failure::Here(e.to_string())
}

/// Find what is new and bring it in.  The Inbox is open for reading only.
fn bring<S: Read + Write>(server: &Server, a: &Account, c: &mut imap::Client<S>) -> imap::Result<()> {
    let m = &server.mail;
    let inbox = c.open(Open::ReadOnly)?;
    if inbox.validity == a.seen.validity {
        if inbox.next > a.seen.next {
            let found = c.from(a.seen.next)?;
            // One that came since the Inbox was opened may be among them.
            let next = found.iter().map(|u| u.saturating_add(1)).max().unwrap_or(0).max(inbox.next);
            m.note_found(a, Inbox { next, ..inbox }, &found, Looked::On).map_err(own)?;
        }
    } else {
        // Every message has a new number.  Those since the last look are
        // gone through again; what was brought in is known by its header.
        let waiting = !m.to_fetch(&a.mailbox).map_err(own)?.is_empty();
        let from = if waiting { a.start } else { a.checked.unwrap_or(a.start) - OVERLAP };
        let found = c.since(imap::Day::of(from.max(a.start)))?;
        m.note_found(a, inbox, &found, Looked::Anew).map_err(own)?;
    }
    for f in m.to_fetch(&a.mailbox).map_err(own)?.into_iter().take(AT_A_TIME) {
        // Counted before, so that one that ends the connection each time
        // is not asked for for ever.
        m.tried(&a.mailbox, f.uid, f.tries + 1).map_err(own)?;
        let done = match one(m, a, c, inbox.validity, &f) {
            Ok(Delivered::NoRoom) => Err(imap::Failure::Here("the mailbox is full".into())),
            d => d,
        };
        match done {
            Ok(_) => {}
            // That is no fault of the message.
            Err(imap::Failure::Here(why)) => {
                m.tried(&a.mailbox, f.uid, f.tries).map_err(own)?;
                return Err(imap::Failure::Here(why));
            }
            // What is wrong with one message is not with the next.
            Err(imap::Failure::Refused(_)) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// Bring one message in, unless it came before.
fn one<S: Read + Write>(m: &Store, a: &Account, c: &mut imap::Client<S>, validity: u32, f: &Found) -> imap::Result<Delivered> {
    let uid = f.uid;
    let done = |()| Delivered::InMailbox;
    let mut book = Book(m);
    // Not even its header can be had: its owner is told that it is there.
    if f.tries >= 2 * MAX_TRIES {
        let known = telling(format!("numbered: {validity} {uid}").as_bytes());
        let made = incoming::not_fetched(&[], incoming::Why::Trouble, &a.mailbox, &a.address, &mut book);
        return m.bring_in(&Taken { account: a, validity, uid, telling: &known, came: crate::store::now_unix(), made: &made }).map_err(own);
    }
    // Without an answer it was moved or deleted at the provider.
    let Some(looks) = c.look(uid)? else { return m.not_to_fetch(&a.mailbox, uid).map(done).map_err(own) };
    let known = tell(&looks);
    if looks.came < f.not_before || m.came_before(a, &known, validity, uid).map_err(own)? {
        return m.not_to_fetch(&a.mailbox, uid).map(done).map_err(own);
    }
    let made = if looks.size > super::MAX_FETCH {
        incoming::not_fetched(&looks.telling, incoming::Why::Size(looks.size), &a.mailbox, &a.address, &mut book)
    } else if f.tries >= MAX_TRIES {
        incoming::not_fetched(&looks.telling, incoming::Why::Trouble, &a.mailbox, &a.address, &mut book)
    } else {
        let Some(raw) = c.fetch(uid)? else { return Ok(Delivered::InMailbox) };
        incoming::make(&raw, &a.mailbox, &mut book)
    };
    m.bring_in(&Taken { account: a, validity, uid, telling: &known, came: looks.came, made: &made }).map_err(own)
}

/// What tells a message from others.  Without an ID it takes when it came
/// and its size.
fn tell(l: &imap::Looks) -> Vec<u8> {
    let has_id = String::from_utf8_lossy(&l.telling).to_ascii_lowercase().lines().any(|l| l.strip_prefix("message-id:").is_some_and(|v| !v.trim().is_empty()));
    if has_id {
        return telling(&l.telling);
    }
    let mut all = l.telling.clone();
    all.extend(format!("\r\ncame: {} {}", l.came, l.size).bytes());
    telling(&all)
}

/// Make the marks owed.  Each is made only on the very message it is for:
/// the Inbox's numbers must be those it was noted with, and the message of
/// that number must have its header.
fn mark<S: Read + Write>(server: &Server, a: &Account, c: &mut imap::Client<S>) -> imap::Result<()> {
    let m = &server.mail;
    let marks = m.marks(a).map_err(own)?;
    if marks.is_empty() {
        return Ok(());
    }
    let inbox = c.open(Open::ToMark)?;
    for k in marks {
        // One with a number of an older numbering was not found again: it
        // is no longer in the Inbox, or came long ago.
        if k.validity == inbox.validity && c.look(k.uid)?.is_some_and(|l| tell(&l) == k.telling) {
            match c.mark(k.uid, k.flag) {
                Ok(()) | Err(imap::Failure::Refused(_)) => {}
                Err(e) => return Err(e),
            }
        }
        m.marked(a, &k).map_err(own)?;
    }
    Ok(())
}

/// Send what waits of a user's, one message after another.
pub fn send_waiting(server: &Server, user: &str, now: i64) {
    let m = &server.mail;
    let Some(_busy) = m.internet.hold(&format!("to send {user}")) else { return };
    // Those whose last line went, or was about to, when the answer was lost
    // or the server ended.
    for l in m.leaving(user, true, i64::MAX).unwrap_or_default() {
        unsure(server, &l);
    }
    for l in m.leaving(user, false, now).unwrap_or_default() {
        if let Err(e) = send(server, &l, now) {
            server.log_failure(SOURCE, &format!("Internet mail could not be sent: {e}."));
        }
    }
}

fn addresses(l: &Leaving) -> Vec<&str> {
    l.to.iter().map(|(_, a)| a.as_str()).collect()
}

fn heading_of(m: &Store, l: &Leaving) -> Heading {
    match l.message.parts.first() {
        Some((heading::HEADING_PART, _)) => m.part(&l.message, 0).map(|b| Heading::decode(&b)).unwrap_or_default(),
        Some(_) | None => Heading::default(),
    }
}

/// Tell the sender of a message that it may or may not have gone.
fn unsure(server: &Server, l: &Leaving) {
    let m = &server.mail;
    let subject = heading_of(m, l).subject;
    let to = addresses(l);
    let text = format!("The connection to the internet mail server ended while this message was being sent:\r\rSubject: {subject}\rTo: {}\r\rIt may or may not have gone.  It was not sent again.", to.join(", "));
    let postmaster = postmaster(&Name::parse(&server.name(), &Name::default())).to_string();
    let h = Heading { originator: Some(postmaster), to: vec![l.message.originator.clone()], subject: "Message that may not have been sent".into(), ..Heading::default() };
    match send_note(server, &h, None, heading::MULTINATIONAL_NOTE, &text, std::slice::from_ref(&l.message.originator)) {
        Ok(_) => drop(m.left(l, &to)),
        Err(e) => server.log_failure(SOURCE, &format!("Internet mail: {e}.")),
    }
}

/// These recipients get nothing: tell the sender, if they want to know.
fn refuse(server: &Server, l: &Leaving, to: &[&str], reason: Reason) -> crate::mail::Result<()> {
    let bad: Vec<Recipient> = l.to.iter().filter(|(_, a)| to.contains(&a.as_str())).map(|(r, _)| r.clone()).collect();
    let here = Name::parse(&server.name(), &Name::default());
    Router { store: &server.mail, db: &server.chs, here: &here, network: None }.give_up(&l.message, &bad, reason)?;
    server.mail.left(l, to)
}

/// Try these again later, unless their time is out.
fn later(server: &Server, l: &Leaving, to: &[&str], now: i64) -> crate::mail::Result<()> {
    if server.mail.timed_out(&l.message, l.since, now) { refuse(server, l, to, Reason::Timeout) } else { server.mail.send_later(l, to, now + LATER) }
}

/// Send one message to its recipients.
fn send(server: &Server, l: &Leaving, now: i64) -> crate::mail::Result<()> {
    let m = &server.mail;
    let all = addresses(l);
    let account = m.sent_by(l.message.id).and_then(|u| m.account(&u).ok().flatten());
    let Some(a) = account else { return refuse(server, l, &all, Reason::NoMailbox) };
    if m.sent_enough(&a.mailbox, now)? {
        return m.send_later(l, &all, now + LATER);
    }
    let logged_on = tls::to_send(&a.at.send).and_then(|mut c| {
        let password = m.password(&server.prefix.sealer, &a).ok_or_else(no_password)?;
        c.log_on(&a.login, &password)?;
        tls::be_patient(&c).map(|()| c)
    });
    match logged_on {
        Ok(mut c) => {
            let done = hand_over(server, &a, l, &mut c, now);
            c.leave();
            done
        }
        Err(e) => {
            server.log_failure(SOURCE, &format!("Internet mail of {}: {e}", a.mailbox));
            later(server, l, &all, now)
        }
    }
}

/// Hand a message to the server that sends it, and see what becomes of each
/// recipient.
fn hand_over<S: Read + Write>(server: &Server, a: &Account, l: &Leaving, c: &mut smtp::Client<S>, now: i64) -> crate::mail::Result<()> {
    let m = &server.mail;
    let failed = |why: &str| server.log_failure(SOURCE, &format!("Internet mail of {}: {why}", a.mailbox));
    let all = addresses(l);
    let answers = m.answers(a, &all, &heading_of(m, l).subject)?;
    let raw = compose(server, a, l, answers.as_ref())?;
    if raw.len() as u64 > super::MAX_SEND {
        return refuse(server, l, &all, Reason::TooComplex);
    }
    let to: Vec<String> = all.iter().map(|a| (*a).to_string()).collect();
    let said = match c.offer(&a.address, &to) {
        Ok(said) => said,
        Err(smtp::Failure::Refused(why)) if !why.for_now() => {
            failed(&format!("{} {}", why.code, why.text));
            return refuse(server, l, &all, Reason::NoMailbox);
        }
        Err(e) => {
            failed(&told(&e));
            return later(server, l, &all, now);
        }
    };
    let which = |f: &dyn Fn(&smtp::Answer) -> bool| all.iter().zip(&said).filter(|(_, s)| f(s)).map(|(a, _)| *a).collect::<Vec<&str>>();
    let good = which(&smtp::Answer::good);
    let (not_now, bad) = (which(&smtp::Answer::for_now), which(&|s| !s.good() && !s.for_now()));
    if !bad.is_empty() {
        refuse(server, l, &bad, Reason::NoSuchRecipient)?;
    }
    if !not_now.is_empty() {
        later(server, l, &not_now, now)?;
    }
    if good.is_empty() {
        return Ok(());
    }
    match c.send(&raw, || m.sending(l, &good, true).map_err(|e| std::io::Error::other(e.to_string()))) {
        Ok(()) => {
            m.left(l, &good)?;
            server.log(SOURCE, &format!("Internet message sent for {}", a.mailbox));
            answers.map_or(Ok(()), |answered| m.note_answered(a, &answered))
        }
        // It stays marked: `unsure` tells the sender.
        Err(smtp::Failure::Unsure(e)) => {
            failed(&format!("the connection ended as a message was sent: {e}"));
            Ok(())
        }
        Err(smtp::Failure::Refused(why)) if !why.for_now() => {
            m.sending(l, &good, false)?;
            failed(&format!("{} {}", why.code, why.text));
            refuse(server, l, &good, Reason::NoMailbox)
        }
        Err(e) => {
            m.sending(l, &good, false)?;
            failed(&told(&e));
            later(server, l, &good, now)
        }
    }
}

fn told(e: &smtp::Failure) -> String {
    match e {
        smtp::Failure::NotSent(e) => e.to_string(),
        smtp::Failure::Refused(a) => format!("{} {}", a.code, a.text),
        smtp::Failure::Unsure(e) => e.to_string(),
    }
}

/// A message as it goes out for `a`.
fn compose(server: &Server, a: &Account, l: &Leaving, answers: Option<&Answers>) -> crate::mail::Result<Vec<u8>> {
    let m = &server.mail;
    let user = Name::parse(&a.mailbox, &Name::default());
    // Another user here goes by their own address, if they linked one.
    let address = |n: &str| {
        let name = Name::parse(n, &user);
        m.internet_address(&name).or_else(|| m.account(&name.to_string()).ok().flatten().map(|a| a.address))
    };
    outgoing::write(&l.message, &Sender { account: a, name: &user.object }, answers, &address, &|n| m.part(&l.message, n))
}

#[cfg(test)]
pub mod tests;
