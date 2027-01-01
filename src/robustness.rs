//! Nothing a client on the network or a file in the prefix can send makes
//! the server panic or run out of memory: parsers refuse what they cannot
//! read, and every Courier program answers or rejects whatever arguments
//! it is called with.
//!
//! The inputs are pseudo-random but fixed, so a failure repeats.

use crate::xns::authentication::hash;
use crate::xns::clearinghouse::tests::directory_with;
use crate::xns::courier::{Outcome, Reader, Writer};
use crate::xns::filing::{self, attributes, serial};
use crate::chs::Name;
use crate::xns::Offered;
use std::sync::Arc;

/// A fixed sequence of pseudo-random numbers (xorshift).
struct Random(u64);

impl Random {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 24) as u32
    }

    fn bytes(&mut self, len: usize) -> Vec<u8> {
        (0..len).map(|_| self.next() as u8).collect()
    }

    fn text(&mut self, alphabet: &[char], max: usize) -> String {
        let len = self.next() as usize % max;
        (0..len).map(|_| alphabet[self.next() as usize % alphabet.len()]).collect()
    }
}

fn temp(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("drongo-robust-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A message from another Mail Gateway with some of its bytes changed, in
/// packets of any size.
fn gateway_message(random: &mut Random, db: &crate::chs::Database) {
    use crate::mail::{gateway::call::{Form, Piece}, Message};
    let m = Message { clock_offset: 0, id: 1, posted: 0, originator: "Ann:Drongo:Xerox".into(), contents_type: 4, optional: vec![0, 0], parts: vec![(0, 3)] };
    let me = crate::chs::Name::new("Mail", "Drongo", "Xerox");
    let to = ["Jim:Far:Xerox".into()];
    let (form, mut bytes) = if random.next().is_multiple_of(2) {
        (Form::New, [&crate::xns::mail::foreign::head(&me, &m, &to)[..], b"abc"].concat())
    } else {
        (Form::Old, crate::xns::mail::foreign::old(db, &me, &m, &to, vec![b"abc".to_vec()]))
    };
    for _ in 0..random.next() % 4 {
        let at = random.next() as usize % bytes.len();
        bytes[at] = random.next() as u8;
    }
    let mut pieces = bytes.chunks(1 + random.next() as usize % 566);
    let mut next = || Ok(pieces.next().map(|b| Piece { bytes: b.to_vec(), last: false }));
    let _ = crate::xns::mail::foreign::read(form, &mut next, || crate::xns::spool::Spool::create(&std::env::temp_dir()));
}

/// A finished bulk transfer, for calls that receive one.
fn finish(o: Outcome, random: &mut Random) {
    if matches!(o, Outcome::ReceiveBulk(_) | Outcome::ReceiveSpool(_)) {
        let n = random.next() as usize % 400;
        let _ = crate::xns::courier::give_bulk(o, &random.bytes(n));
    }
}

#[test]
fn text_parsers_refuse_what_they_cannot_read() {
    let db = crate::chs::Database::memory(crate::chs::Name::default());
    let mut random = Random(0x243f_6a88_85a3_08d3);
    let alphabet: Vec<char> = "abzAZ09 =.,:;[]<>!*#-_+/\\'\"()\n\r\t\0@^|~éß€ 12345yYmMdDhHsS%".chars().collect();
    for _ in 0..8000 {
        let s = random.text(&alphabet, 40);
        let _ = crate::BootFile::parse(&s);
        let _ = crate::store::Share::parse(&s);
        let _ = crate::store::Request::parse(Some(&s), &s, Some(&s), Some(&s));
        let _ = crate::store::pattern(&s, "Cedar>Top>X.df");
        let _ = crate::store::parse_date(&s);
        let _ = crate::ftp::parse_plist(s.as_bytes());
        let _ = filing::tree::parse_sidecar(&s);
        let _ = filing::parse_pathname(s.as_bytes());
        let _ = filing::parse_pathname(&random.bytes(12).iter().map(|b| [b'!', b'/', b'\'', 0, 0xff, 0xff, b'a', b'1'][usize::from(b % 8)]).collect::<Vec<_>>());
        let _ = attributes::matches(s.as_bytes(), b"Recent Purchases");
        let _ = crate::chs::Name::parse(&s, &crate::chs::Name::default());
        let _ = crate::chs::matches(&s, "Debbie M. Jansen");
        let _ = crate::xns::xchar::compare(&s, "Debbie M. Jansen");
        let _ = crate::time::ClockOffset::parse(&s);
        let _ = crate::time::DateTime::parse(&s);
        let _ = crate::adobe::parse_description(&s);
        let _ = crate::adobe::parse_description(&format!("[SystemParams]\n{s}\n[F]\nType: Enumerated\nDependsOn: {s}\nEnumeratedItem: {s}\n"));
        let _ = crate::adobe::parse_ar(s.as_bytes());
        let _ = crate::adobe::parse_datetime(&s);
        let _ = crate::xtime::parse(&s, 0);
        let _ = crate::xtime::parse_clock(&s);
        let _ = crate::time::Zone::parse(&s);
        let _ = crate::prefix::profile::parse_processor(&s);
        let _ = crate::maintenance::sets::parse(String::new(), s.as_bytes());
        let _ = crate::maintenance::parse_request(s.as_bytes());
        let _ = crate::boot_service::parse_profile(&s);
        for kind in [crate::prefix::profile::Kind::Text, crate::prefix::profile::Kind::Name, crate::prefix::profile::Kind::Network, crate::prefix::profile::Kind::Address, crate::prefix::profile::Kind::Addresses, crate::prefix::profile::Kind::Processor, crate::prefix::profile::Kind::Offset] {
            let _ = crate::prefix::profile::check(kind, &s);
        }
        let _ = crate::exec::parse_choices(&s, 9);
        let _ = crate::exec::format::parse_number(&s);
        let msgs = [crate::its::mail::msg(Some("a"), false, false), crate::its::mail::msg(None, true, true)];
        for item in crate::its::mail::parse_set(&s).unwrap_or_default() {
            let _ = crate::its::mail::named(item, &msgs, false);
        }
        let _ = crate::its::parse::find(&s, &["List Mailbox", "Set Height", "Quit"]);
        let _ = crate::its::files::path(&s, Some("(Lark:PARC:Xerox)Mine"), &crate::chs::Name::new("a", "b", "c"));
        let _ = crate::its::print::lay_out(&s, &crate::its::Profile::default());
        let _ = crate::its::Profile::parse(&s);
        let _ = crate::rbs::Partner::parse(&s);
        let _ = crate::rbs::run::instructions(&s);
        let _ = crate::rbs::run::dial_address(&s);
        let _ = crate::rbs::parse_time(&s);
        let _ = crate::gws::Config::parse(&s);
        let _ = crate::gws::parse_poll(&s);
        let _ = crate::gws::identifies(s.as_bytes());
        let _ = crate::cms::Profile::parse(&s);
        let _ = crate::xns::mail::gateway::read_head(s.as_bytes());
        let _ = crate::xns::mail::gateway::read_head(&random.bytes(300));
        gateway_message(&mut random, &db);
        let _ = crate::cms::shown(s.as_bytes(), crate::cms::Format::Ascii);
        let _ = crate::exec::ps::parse_address(&s);
        let _ = crate::greeter::choice(&s);
        let _ = crate::exec::format::parse_address(&s);
        let _ = crate::exec::format::place(&s);
        let _ = crate::ecs::telnet_data(s.as_bytes());
        let _ = crate::ecs::hosts::controllers_from(&s);
        let _ = crate::ecs::tn3270::Reader::default().feed(s.as_bytes());
        let _ = crate::ecs::tn3270::Reader::default().feed(&random.bytes(300));
        let _ = crate::xns::client::printing::parse_properties(s.as_bytes());
        let _ = crate::xns::client::printing::parse_status(s.as_bytes());
        let _ = crate::pcfa::parse(&random.bytes(1100));
        let mut sealed = random.bytes(1600);
        sealed[..4].copy_from_slice(&[0x17, 0xee, 0, 1]);
        sealed[0x88] = (random.next() % 2) as u8;
        let _ = crate::pcfa::parse(&sealed);
    }
}

/// PCs' messages, names and calls, whole or cut short, asked of a PC File
/// Service with a net share and an open file.
#[test]
fn pcs_messages_of_any_content_are_answered_or_end_the_connection() {
    use crate::xns::spp::Client;
    let mut random = Random(0x1f83_d9ab_fb41_bd6b);
    let srv = crate::pcfs::tests::server("robust", crate::pcfs::Rights::ReadWriteCreate);
    let service = srv.pcfs.running().unwrap();
    let here = crate::xns::idp::Here { net: [0, 0, 0, 1], host: [2; 6] };
    let from = crate::xns::idp::Addr { net: [0; 4], host: [7; 6], socket: 9 };
    let mut called = vec![0; 8];
    called.extend(b"PCS             PC1            \0");
    assert!(crate::pcfs::wire::called(&service, here, from.host, &called).is_some());
    // What has the server write files of any size is left to the tests of the service.
    const COMMANDS: [u8; 24] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 0x0A, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x70, 0x71, 0x72, 0x80, 0x81, 0xD0];
    let paths: [&[u8]; 8] = [b"\\\\PCS\\TOM", b"\\A.TXT", b"\\*.*", b"\\..\\..", b"", b"\\????????.???", b"secret", b"A:"];
    let mut answered = 0;
    for round in 0..4000 {
        let n = random.next() as usize % 60;
        let _ = crate::pcfs::wire::name_asked(&service, &random.bytes(n));
        let _ = crate::pcfs::wire::called(&service, here, [9; 6], &random.bytes(n));
        let mut pc = crate::pcfs::wire::Connection::new(service.clone(), from);
        for _ in 0..4 {
            let mut m = vec![0; 32];
            m[..4].copy_from_slice(b"\xFFSMB");
            m[4] = COMMANDS[random.next() as usize % COMMANDS.len()];
            m[24] = (random.next() % 4) as u8;
            let words = [0, 1, 2, 3, 4, 5, 8][random.next() as usize % 7];
            m.push(words);
            m.extend(random.bytes(2 * usize::from(words)).iter().map(|b| if round % 2 == 0 { b % 4 } else { *b }));
            let mut bytes = Vec::new();
            for _ in 0..random.next() % 4 {
                bytes.push(4);
                bytes.extend(paths[random.next() as usize % paths.len()]);
                bytes.push(0);
            }
            if random.next().is_multiple_of(2) {
                let length = [0, 21, 5][random.next() as usize % 3];
                let key = random.bytes(length);
                bytes.extend([5, key.len() as u8, 0]);
                bytes.extend(key);
            }
            m.extend((bytes.len() as u16).to_le_bytes());
            m.extend(bytes);
            if round % 5 == 0 {
                m.truncate(random.next() as usize % (m.len() + 1));
            }
            answered += pc.data(0, &m, true).iter().filter(|o| !o.data.is_empty()).count();
        }
    }
    assert!(answered > 100, "some are understood");
    assert!(service.sessions().is_empty() && service.open_files().is_empty());
}

/// A bisync line's characters, whatever they are, read as frames or
/// refused (Hercules passes the guest's bytes through untouched).
#[test]
fn trace_control_files_of_any_content_or_name_are_listed_or_skipped() {
    let mut random = Random(0x1319_8a2e_0370_7344);
    let dir = temp("trace");
    let traces = crate::trace::Traces::open(&dir).unwrap();
    for i in 0..40 {
        let name = if i % 3 == 0 { format!("_T{i}") } else if i % 3 == 1 { format!("T{i}") } else { format!("T_{i}") };
        std::fs::write(dir.join(name), random.bytes(if i == 7 { 9000 } else { 200 })).unwrap();
    }
    let v = traces.list();
    assert!(v.iter().all(|t| !t.name.contains('_') && t.comment.as_ref().is_none_or(|c| c.len() <= 4096)));
}

#[test]
fn bisync_characters_from_a_line_are_framed_or_refused_never_a_panic() {
    use crate::rbs::bsc;
    struct Bytes(std::collections::VecDeque<u8>);
    impl bsc::Line for Bytes {
        fn send(&mut self, _: &[u8]) -> std::io::Result<()> {
            Ok(())
        }
        fn next(&mut self, _: std::time::Duration) -> std::io::Result<Option<u8>> {
            Ok(self.0.pop_front())
        }
    }
    let mut random = Random(0x5bd1_e995_9e37_79b9);
    let specials = [bsc::DLE, bsc::STX, bsc::ETX, bsc::ETB, bsc::ENQ, bsc::EOT, bsc::NAK, bsc::IRS, bsc::IGS, bsc::SOH, bsc::ACK0, bsc::ACK1];
    for _ in 0..4000 {
        let len = random.next() as usize % 64;
        let b: Vec<u8> = random.bytes(len).into_iter().map(|x| if x % 3 == 0 { specials[x as usize % specials.len()] } else { x }).collect();
        let _ = bsc::records(std::slice::from_ref(&b));
        let mut line = Bytes(b.clone().into());
        while let Ok(Some(_)) = bsc::read_frame(&mut line, std::time::Duration::ZERO) {}
        let mut line = Bytes(b.into());
        let mut st = bsc::Station { line: &mut line, primary: false, counts: bsc::Counts::default() };
        let _ = st.receive();
    }
}

/// A document that takes in `file`, as a file and as a master.
fn inserted(file: &[u8]) {
    use crate::print::interpress::{font::FontLibrary, image, op::*, raster::Colors, seq, writer::Master, CanvasPixels, Environment, Medium};
    let head = Master::new().op(BEGIN).op(LBRACE).op(RBRACE);
    let env = Environment { fonts: &FontLibrary::default(), medium: Medium { width: 0.01, height: 0.01 }, colors: Colors::Black, canvas: CanvasPixels::AsSent, files: &|_| Some(file.to_vec()), values: &|_, _| None };
    for m in [head.op(LBRACE).seq(seq::INSERT_FILE, b"A").op(RBRACE), Master::new().op(BEGIN).op(LBRACE).op(RBRACE).seq(seq::INSERT_MASTER, b"A")] {
        let _ = image(&m.op(END).0, &env, &mut |_| {});
    }
    for m in [Master::new().op(LBRACE).seq(seq::INSERT_FILE, b"A").op(RBRACE), Master::new().op(LBRACE).seq(seq::CCITT4_PIXEL_VECTOR, &file[..file.len().min(200)]).op(RBRACE)] {
        let _ = image(&m.op(BEGIN).op(LBRACE).op(RBRACE).op(LBRACE).op(RBRACE).op(END).0, &env, &mut |_| {});
    }
}

/// A document whose instructions hold anything, for the whole of it and for
/// a page.
fn instructed(random: &mut Random) {
    use crate::print::interpress::{font::FontLibrary, op::*, print, raster::Colors, writer::Master, CanvasPixels, Environment, Medium, Request};
    use crate::print::Paper;
    const NAMES: [&str; 18] = [
        "copySelect", "pageSelect", "media", "mediaSelect", "plex", "onSimplex", "xImageShift", "yImageShift", "copyName", "insertFileMapping", "insertFileUses", "breakPageType", "docName",
        "contentPageSelect", "contentPlex", "pageMediaSelect", "pageOnSimplex", "contentInsertFileMapping",
    ];
    fn value(m: Master, random: &mut Random, depth: u32) -> Master {
        match random.next() % if depth < 3 { 8 } else { 5 } {
            0 => m.n(random.next() as i32 % 1_000_000),
            1 => m.id(["duplex", "simplex", "default", "a4"][random.next() as usize % 4]),
            2 | 3 => m.n((random.next() % 4) as i32),
            4 => m.r(i32::MAX, 1),
            _ => {
                let n = random.next() % 5;
                (0..n).fold(m, |m, _| value(m, random, depth + 1)).n(n as i32).op(MAKEVEC)
            }
        }
    }
    let mut body = |m: Master| {
        let m = (0..6).fold(m.op(LBRACE), |m, _| value(m.id(NAMES[random.next() as usize % NAMES.len()]), random, 0));
        m.n(12).op(MAKEVEC).op(RBRACE)
    };
    let m = body(Master::new()).op(BEGIN).op(LBRACE).op(RBRACE).op(CONTENTINSTRUCTIONS);
    let m = body(m).op(LBRACE).op(RBRACE).op(LBRACE).op(RBRACE).op(END);
    let env = Environment { fonts: &FontLibrary::default(), medium: Medium::LETTER, colors: Colors::Black, canvas: CanvasPixels::AsSent, files: &|_| None, values: &|_, _| None };
    let small = Paper::other(25.0, 25.0).expect("a size there is");
    let _ = print(&m.0, &env, &Request::plain(small), &mut |_| {});
}

#[test]
fn files_from_a_prefix_are_refused_or_read_never_a_panic() {
    let mut random = Random(0x1357_9bdf_2468_ace0);
    for round in 0..600 {
        let len = random.next() as usize % 4000;
        let mut b = random.bytes(len);
        // Some start as the formats do, to get past the first check.
        let head: &[u8] = match round % 3 {
            0 => b"Interpress/Xerox/3.0 ",
            1 => &[0; 4],
            _ => &[],
        };
        b.splice(0..0, head.iter().copied());
        let _ = crate::print::interpress::parse(&b);
        let _ = crate::print::interpress::decode_string(&b);
        inserted(&b);
        instructed(&mut random);
        let _ = crate::mail::format::Heading::decode(&b);
        let _ = crate::mail::format::note_text(&b);
        let _ = crate::mail::old::to_new(&b, "a:b:c", "1", "");
        let _ = crate::mail::rname::RName::read(&mut crate::xns::courier::Reader::new(&b));
        let parts = [(0, b.clone()), (5, b.clone()), (2, b.clone()), (4, b.clone())];
        for parts in [&parts[..], &[]] {
            let _ = crate::mail::old::to_old(&crate::mail::old::NewMessage { parts, originator: "a:b:c", report: Some(&b), owners: &|_| Vec::new() });
        }
    }
}

#[test]
fn courier_calls_from_a_client_are_refused_or_answered_never_a_panic() {
    let mut random = Random(0x0bad_cafe_f00d_d00d);
    let dir = temp("courier");
    std::fs::write(dir.join("file"), b"content").unwrap();
    let ch = directory_with(&[("U", "p")], Offered { filing: true, ..Offered::default() });
    let share = crate::store::Share { server: String::new(), volume: "V".into(), dir: dir.clone() };
    let fs = Arc::new(filing::Service::new(filing::tree::Tree::new(vec![share]), ch.clone()));
    let mut logon = Writer::default();
    Name::new("Dunnock", "Dunnock", "Xerox").write(&mut logon);
    let mut user = Writer::default();
    Name::new("U", "Dunnock", "Xerox").write(&mut user);
    let user: Vec<u16> = user.done().chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
    logon.word(0).words(&user).word(0).words(&[hash("p")]);
    let Outcome::Return(session) = fs.call(6, 0, &logon.done()) else { panic!("logon") };
    let mail_store = Arc::new(crate::mail::Store::open(&dir.join("mail")).unwrap());
    let _ = mail_store.add_mailbox("U:Dunnock:Xerox");
    let mail = Arc::new(crate::xns::mail::Service::new(mail_store, ch.clone()));
    let manager = crate::xns::authentication::own_credentials(&ch.db, &Name::new("U", "Dunnock", "Xerox"), &ch.server, ch.address.host, ch.clock_offset).unwrap();
    let lib_store = Arc::new(crate::librarian::Store::open(&dir.join("lib")).unwrap());
    lib_store.create("Tools").unwrap();
    let lib = crate::xns::librarian::Service::new(lib_store, ch.clone(), Arc::new(|_| {}));
    let mut lib_logon = Writer::default();
    lib_logon.string("Tools").word(0).words(&user).word(1).word(hash("p"));
    let Outcome::Return(lib_session) = lib.call(2, 8, &lib_logon.done()) else { panic!("librarian logon") };
    let adobe_store = Arc::new(crate::adobe::Store::open(&dir.join("adobe")).unwrap());
    adobe_store.put(&crate::adobe::parse_description(crate::adobe::tests::PERSONNEL).unwrap()).unwrap();
    let adobe = crate::xns::adobe::Service::new(adobe_store);
    let mut adobe_target = Writer::default();
    adobe_target.string("Personnel Records").long(1);
    let adobe_target = adobe_target.done();
    let forms = crate::xns::salient::tests::Scripted::default();
    let at = crate::xns::idp::Addr { net: [0, 0, 0, 1], host: [2, 0, 0xaa, 0, 0, 1], socket: 3000 };
    // Not on a network, so no echo test sends anything.
    let diagnostics = crate::xns::diagnostics::Served { tests: Arc::default(), client: crate::xns::client::Endpoint::new(), ethernet: Arc::default() };
    for round in 0..4000 {
        let len = random.next() as usize % 160;
        let mut args = random.bytes(len);
        // Half the Filing calls get a valid session after their
        // arguments, so they reach the procedures.
        if round % 2 == 0 {
            args.extend(&session);
        }
        let procedure = (random.next() % 26) as u16;
        let version = (random.next() % 8) as u16;
        // Behind the head of a request, so the rest of it is read.
        let mut binding = Writer::default();
        binding.long(1).word(3).words(&[3, 3, 0, 0, 0, 1503, 1, 1]).word(procedure).bytes(&args);
        let _ = crate::xns::binding::answer(&binding.done(), at.host, round % 3 == 0, &[]);
        finish(fs.call(2 + version % 5, procedure, &args), &mut random);
        let _ = crate::xns::clearinghouse::call(&ch, crate::xns::clearinghouse::AsServer::Salient, 2 + version % 2, procedure, &args);
        let _ = crate::xns::clearinghouse::call_acl(&ch, 1, 30 + procedure % 13, &args);
        let _ = crate::xns::authentication::call(&ch, 1 + version % 2, procedure, &args);
        let _ = crate::xns::gap::call(&ch, None, 2 + version % 2, procedure, &args);
        // Half the form Executives' calls name the one that is open.
        let form_args = if round % 2 == 0 { [&[0, 0, 0, 1], args.as_slice()].concat() } else { args.clone() };
        let _ = crate::xns::salient::call(&forms, at, 2, procedure % 14, &form_args);
        finish(mail.call_transport(4 + version % 2, procedure, &args), &mut random);
        finish(mail.call_inbasket(1 + version % 2, procedure, &args), &mut random);
        // Half the network management calls come from the administrator.
        let managed = if round % 2 == 0 { [manager.as_slice(), &args].concat() } else { args.clone() };
        let _ = mail.call_netmgt(1 + version % 2, procedure % 14, &managed);
        // Half the Librarian calls start with a valid session.
        let lib_args = if round % 2 == 0 { [lib_session.as_slice(), &args].concat() } else { args.clone() };
        let _ = lib.call(1 + version % 2, procedure % 14, &lib_args);
        // Half the Adobe calls name a system at its version.
        let adobe_args = if round % 2 == 0 { [adobe_target.as_slice(), &args].concat() } else { args.clone() };
        finish(adobe.call(crate::time::Shift::NONE, 1 + version % 2, procedure, &adobe_args), &mut random);
        let _ = crate::xns::diagnostics::call(&diagnostics, Some(at), 0, procedure / 9 % 2, procedure % 9, &args);
        let _ = attributes::read_scope(&mut Reader::new(&args));
        let _ = attributes::Filter::read(&mut Reader::new(&args));
        let _ = serial::read_stream(&mut Reader::new(&args), 1000);
        let _ = serial::for_filing_4(&[&[0, 0, 0, 3], &args[..]].concat());
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// Floppy images and the parts of files from them, with bytes changed, cut
/// short, or of nothing known.
#[test]
fn floppy_images_and_parts_of_files_are_refused_or_read_never_a_panic() {
    use crate::floppy::{open, parts::Parts, tests as made};
    let mut random = Random(0x6a09_e667_f3bc_c908);
    let contents = made::cut(&made::serialized());
    let file = made::part("Memo", &made::SERIALIZED, 0, &contents, contents.len() as u32, 1900);
    let whole = made::serialized();
    let hurt = |good: &[u8], most: usize, random: &mut Random| {
        let mut b = good.to_vec();
        for _ in 0..=random.next() % 8 {
            // Near the start, where the lengths and counts are, or anywhere.
            let within = if random.next().is_multiple_of(2) { most.min(b.len()) } else { b.len() };
            let at = random.next() as usize % within;
            b[at] = random.next() as u8;
        }
        if random.next().is_multiple_of(4) {
            b.truncate(random.next() as usize % b.len());
        }
        b
    };
    for image in made::images(std::slice::from_ref(&file)).into_iter().chain(made::star_images(&whole)) {
        for _ in 0..60 {
            // Sector nine, the file list and the leader page are in the
            // first 40 KB of any of them.
            let Ok(floppy) = open(&hurt(&image, 40_000, &mut random)) else { continue };
            for f in floppy.files {
                if let crate::floppy::File::Named(p) = f {
                    let _ = (p.item(), p.file.place(), p.children(), Parts::decode(&p.encode()));
                }
            }
        }
    }
    let kept = file.encode();
    for _ in 0..4000 {
        let _ = open(&random.bytes(600));
        let _ = Parts::decode(&hurt(&kept, 100, &mut random)).map(|p| (p.item(), p.encode()));
        let _ = serial::read(&hurt(&whole, 100, &mut random));
        let _ = serial::read(&[&[0, 0, 0, 2], random.bytes(200).as_slice()].concat());
    }
}

/// Answers of a mail server that is broken or means harm, and messages of
/// any content, with the words such answers are made of mixed in.
#[test]
fn internet_mail_of_any_content_is_refused_or_read_never_a_panic() {
    use crate::mail::internet::{imap, smtp};
    const WORDS: [&str; 28] = [
        "* ", "D1 OK x\r\n", "D1 NO x\r\n", "\r\n", "FETCH (", ")", "UID 5 ", "BODY[] {3}\r\nabc", "{99999999999}\r\n", "\"", "\\", "RFC822.SIZE 9 ", "INTERNALDATE \"17-Jul-1996 02:44:25 -0700\" ", "INTERNALDATE \"99-Jul-99999999 99:99:99 -99999999999\" ", "SEARCH 1 2 4294967296 ", "OK [UIDVALIDITY 7] ", "OK [UIDNEXT 9] ", "250 Ok\r\n",
        "250-", "354 Go\r\n", "From: a@example.org\r\n", "Subject: =?utf-8?b?w6k=?= =?x?q?=ZZ?=\r\n", "Content-Type: multipart/mixed; boundary=b\r\n", "--b\r\n", "--b--\r\n", "Content-Transfer-Encoding: base64\r\n", "Content-Type: message/rfc822\r\n", "Content-Type: text/html; charset=shift_jis\r\n",
    ];
    let mut random = Random(0x9216_d5d9_8979_fb1b);
    for _ in 0..4000 {
        let mut b = b"* OK Hi\r\n".to_vec();
        for _ in 0..random.next() % 20 {
            let n = random.next() as usize;
            match n % 4 {
                0 => b.extend(random.bytes(n % 9)),
                _ => b.extend(WORDS[n / 4 % WORDS.len()].bytes()),
            }
        }
        let line = || crate::mail::internet::Heard::saying(&b);
        let first = || imap::Client::greet(line()).ok();
        let _ = first().map(|mut c| c.open(imap::Open::ReadOnly).is_ok());
        let _ = first().map(|mut c| c.from(1).is_ok());
        let _ = first().map(|mut c| c.look(5).is_ok());
        let _ = first().map(|mut c| c.fetch(5).is_ok());
        let _ = first().map(|mut c| c.log_on("a", "b").is_ok());
        let mut s = smtp::Client::new(line());
        let _ = s.offer("a@example.org", &["b@example.org".to_string()]);
        let _ = s.send(&b, || Ok(()));
        crate::mail::internet::made_of(&b);
        let _ = crate::xns::unicode::to_unicode(&b.iter().map(|b| char::from(*b)).collect::<String>());
    }
}

/// X.400 messages, reports and session packets with some of their bytes
/// changed or cut off, as a partner that is broken or means harm sends them.
#[test]
fn x400_of_any_content_is_refused_or_read_never_a_panic() {
    use crate::mail::gateway::x400::{made_of, p1, p2, session};
    use crate::mail::rname::{Gateway, Person};
    use crate::mail::routing::{Priority, Report};
    let ann = Gateway { country: "US".into(), administration: " ".into(), private: "ACME".into(), organization: "Sales".into(), units: vec!["West".into()], person: Person::Free("Ann Lee".into()), specific: Vec::new() };
    let domain = p1::Domain { country: "US".into(), administration: " ".into(), private: "ACME".into() };
    let id = p1::MessageId { domain: domain.clone(), local: "1".into() };
    let to = p1::Recipient { name: ann.clone(), number: 1, responsible: true, report: Report::All };
    let trace = vec![p1::Passed { domain, at: 900_000_000 }];
    let who = p2::Descriptor { name: Some(ann.clone()), free: Some("Ann".into()) };
    let inner = p2::Message { subject: "Old".into(), body: vec![p2::Body::Ia5(b"Hello".to_vec())], ..p2::Message::default() };
    let message = p2::Message { originator: Some(who.clone()), to: vec![who], subject: "New".into(), expires: Some(900_000_000), body: vec![p2::Body::Teletex(b"Hi".to_vec()), p2::Body::Xerox { kind: 1, data: b"file".to_vec() }, p2::Body::Forwarded(Box::new(inner))], ..p2::Message::default() };
    let envelope = p1::Envelope { id: id.clone(), originator: ann.clone(), content_id: Some("1".into()), priority: Priority::Normal, disclose: true, recipients: vec![to.clone()], trace: trace.clone() };
    let failed = p1::Outcome::Failed(p1::Failure { reason: 1, diagnostic: Some(0) });
    let report = p1::DeliveryReport { id: id.clone(), to: ann, trace, about: id, content_id: None, recipients: vec![p1::Reported { recipient: to, arrived: 900_000_000, outcome: failed }] };
    let start = session::Unit::new(session::Kind::ActivityStart).with(0x29, b"1".to_vec()).encode();
    let whole = [p1::user(&envelope, 0, &p2::encode(&message)), p1::report(&report), p2::encode(&message), start];
    assert!(whole[..2].iter().all(|b| p1::decode(b).is_ok()) && p2::decode(&whole[2]).is_ok() && session::decode(&whole[3]).is_some());
    let mut random = Random(0xd131_0ba6_98df_b5ac);
    for _ in 0..20_000 {
        let mut b = whole[random.next() as usize % whole.len()].clone();
        for _ in 0..random.next() % 4 {
            let at = random.next() as usize % b.len();
            b[at] = random.next() as u8;
        }
        if random.next().is_multiple_of(4) {
            b.truncate(random.next() as usize % b.len());
        }
        made_of(&b);
        let _ = session::decode(&b);
        let _ = p1::Origin::read(&b);
    }
}
