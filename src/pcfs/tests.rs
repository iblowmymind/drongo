use super::wire::{self, Connection};
use super::*;
use crate::prefix::Prefix;
use crate::xns::idp::Addr;
use crate::xns::spp::Client;

const VOLUME: &str = "Drongo:Drongo:Xerox";
const SHARE: &str = "TOM";

/// A server with the drawer "Tom" offered to PCs as `TOM`.
pub(crate) fn server(tag: &str, rights: Rights) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-pcfs-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    let srv = Server::start(p).unwrap();
    let volume = srv.fs.online().into_iter().next().unwrap_or_else(|| VOLUME.into());
    srv.fs.add_drawer(&volume, "Tom", "", 0).unwrap();
    srv.pcfs.set_name("PCS").unwrap();
    srv.pcfs.set_most_sessions(3).unwrap();
    srv.pcfs.shares.add(&NetShare { name: SHARE.into(), volume, pathname: "Tom".into(), password: "secret".into(), rights }).unwrap();
    srv.pcfs.start(&srv).unwrap();
    srv
}

/// A PC on the network.
struct Pc {
    connection: Connection,
    tree: u16,
    process: u16,
}

struct Reply {
    class: u8,
    code: u16,
    words: Vec<u16>,
    bytes: Vec<u8>,
}

fn path(p: &str) -> Vec<u8> {
    [&[4], p.as_bytes(), &[0]].concat()
}

fn message(command: u8, tree: u16, process: u16, words: &[u16], bytes: &[u8]) -> Vec<u8> {
    let mut m = vec![0; 32];
    m[..5].copy_from_slice(&[0xFF, b'S', b'M', b'B', command]);
    m[24..26].copy_from_slice(&tree.to_le_bytes());
    m[26..28].copy_from_slice(&process.to_le_bytes());
    m.push(words.len() as u8);
    m.extend(words.iter().flat_map(|w| w.to_le_bytes()));
    m.extend((bytes.len() as u16).to_le_bytes());
    m.extend(bytes);
    m
}

fn call(service: &Service, host: u8, name: &str) {
    let mut body = vec![0, 0, 0, 7, 0, 4, 0x12, 0x34];
    body.extend(format!("{:15}\u{20}{name:15}\0", service.name).bytes());
    let here = crate::xns::idp::Here { net: [0, 0, 0, 1], host: [2, 0x60, 0x8C, 1, 1, 1] };
    let answer = wire::called(service, here, [host; 6], &body).unwrap();
    assert_eq!(answer[..10], [0, 0, 0, 7, 0, 4, 0x12, 0x34, 0, 0], "the ID, and that the call is taken");
}

impl Pc {
    fn connected(srv: &Server, host: u8) -> Pc {
        let service = srv.pcfs.running().unwrap();
        call(&service, host, &format!("PC{host}"));
        let mut pc = Pc { connection: Connection::new(service, Addr { net: [0; 4], host: [host; 6], socket: 9 }), tree: 0, process: 1 };
        let r = pc.ask(0x70, &[], &[path("\\\\PCS\\TOM"), path("SECRET"), path("A:")].concat());
        assert_eq!((r.class, r.code), (0, 0));
        pc.tree = r.words[1];
        pc
    }

    fn ask(&mut self, command: u8, words: &[u16], bytes: &[u8]) -> Reply {
        let out = self.connection.data(0, &message(command, self.tree, self.process, words, bytes), true);
        let [answer] = &out[..] else { panic!("one answer") };
        assert!(answer.data.len() > 34, "the connection stays");
        let d = &answer.data;
        let count = usize::from(d[32]);
        let words = d[33..33 + 2 * count].chunks(2).map(|w| u16::from_le_bytes([w[0], w[1]])).collect();
        Reply { class: d[5], code: u16::from_le_bytes([d[7], d[8]]), words, bytes: d[35 + 2 * count..].to_vec() }
    }

    fn ok(&mut self, command: u8, words: &[u16], bytes: &[u8]) -> Reply {
        let r = self.ask(command, words, bytes);
        assert_eq!((r.class, r.code), (0, 0), "command {command:#x}");
        r
    }

    fn fails(&mut self, command: u8, words: &[u16], bytes: &[u8]) -> (u8, u16) {
        let r = self.ask(command, words, bytes);
        (r.class, r.code)
    }

    fn write(&mut self, file: u16, at: u16, data: &[u8]) -> (u8, u16) {
        let block = [&[1], &(data.len() as u16).to_le_bytes()[..], data].concat();
        self.fails(0x0B, &[file, data.len() as u16, at, 0, 0], &block)
    }

    /// A file's DOS attributes and its date.
    fn dated(&mut self, name: &str) -> (u16, u32) {
        let w = self.ok(0x08, &[], &path(name)).words;
        (w[0], u32::from(w[1]) | u32::from(w[2]) << 16)
    }

    /// Set Attributes: how it is answered.
    fn set(&mut self, name: &str, attributes: u16, time: u32) -> (u8, u16) {
        self.fails(0x09, &[attributes, time as u16, (time >> 16) as u16, 0, 0, 0, 0, 0], &path(name))
    }

    fn put(&mut self, name: &str, data: &[u8]) {
        let file = self.ok(0x03, &[0, 0, 0], &path(name)).words[0];
        assert_eq!(self.write(file, 0, data), (0, 0));
        self.ok(0x04, &[file, 0, 0], &[]);
    }

    fn read(&mut self, file: u16, at: u16, count: u16) -> Vec<u8> {
        self.ok(0x0A, &[file, count, at, 0, 0], &[]).bytes[3..].to_vec()
    }

    fn get(&mut self, name: &str) -> Vec<u8> {
        let file = self.ok(0x02, &[0, 0], &path(name)).words[0];
        let data = self.read(file, 0, 4096);
        self.ok(0x04, &[file, 0, 0], &[]);
        data
    }

    /// The names a search finds, asked `count` at a time.
    fn list(&mut self, pattern: &str, count: u16) -> Vec<String> {
        let mut names = Vec::new();
        let mut key = Vec::new();
        loop {
            let resume = [&[5], &(key.len() as u16).to_le_bytes()[..], &key].concat();
            let r = self.ask(0x81, &[count, 0x16], &[path(if key.is_empty() { pattern } else { "" }), resume].concat());
            if (r.class, r.code) == (1, 18) {
                return names;
            }
            assert_eq!((r.class, r.code), (0, 0));
            for e in r.bytes[3..].chunks(smb::ENTRY) {
                names.push(e[30..].iter().take_while(|&&b| b != 0).map(|&b| char::from(b)).collect::<String>().trim_end().to_string());
                key = e[..smb::Resume::LENGTH].to_vec();
            }
        }
    }
}

#[test]
fn a_pc_lists_writes_and_reads_files() {
    let srv = server("files", Rights::ReadWriteCreate);
    let mut pc = Pc::connected(&srv, 1);
    pc.put("\\HELLO.TXT", b"hello, world");
    assert_eq!(pc.get("\\hello.txt"), b"hello, world");
    pc.ok(0x00, &[], &path("\\SUB"));
    pc.put("\\SUB\\A.TXT", b"a");
    pc.put("\\SUB\\B.TXT", b"b");
    assert_eq!(pc.list("\\*.*", 10), ["HELLO.TXT", "SUB"]);
    assert_eq!(pc.list("\\SUB\\????????.???", 1), [".", "..", "A.TXT", "B.TXT"], "one at a time as many at once");
    assert_eq!(pc.fails(0x01, &[], &path("\\SUB")), (1, 5), "a directory with files in it stays");
    pc.ok(0x07, &[0], &[path("\\SUB\\A.TXT"), path("\\SUB\\C.TXT")].concat());
    pc.ok(0x06, &[0], &path("\\SUB\\?.TXT"));
    pc.ok(0x01, &[], &path("\\SUB"));
    assert_eq!(pc.list("\\*.*", 10), ["HELLO.TXT"]);
    assert_eq!(pc.fails(0x02, &[0, 0], &path("\\NONE.TXT")), (1, 2));
}

#[test]
fn a_file_with_a_xerox_name_is_opened_by_its_translated_name() {
    let srv = server("translated", Rights::Read);
    let running = srv.pcfs.running().unwrap();
    let dir = srv.fs.drawer_dir(&srv.fs.online()[0], "Tom");
    std::fs::write(dir.join("Quarterly Report 1988"), b"figures").unwrap();
    let mut pc = Pc::connected(&srv, 1);
    let shown = names::translated(b"Quarterly Report 1988", 1).unwrap();
    assert_eq!(pc.list("\\*.*", 10), std::slice::from_ref(&shown));
    assert_eq!(pc.get(&format!("\\{shown}")), b"figures");
    drop(pc);
    assert!(running.sessions().is_empty(), "a session ends with its connection");
}

#[test]
fn a_net_share_allows_no_more_than_its_permissions() {
    let srv = server("rights", Rights::Read);
    let mut pc = Pc::connected(&srv, 1);
    assert_eq!(pc.fails(0x03, &[0, 0, 0], &path("\\A.TXT")), (2, 4));
    assert_eq!(pc.fails(0x00, &[], &path("\\SUB")), (2, 4));
    assert_eq!(pc.fails(0x06, &[0], &path("\\*.*")), (2, 4));
    assert!(pc.list("\\*.*", 10).is_empty());
}

#[test]
fn a_wrong_password_or_share_connects_nothing() {
    let srv = server("password", Rights::Read);
    let mut pc = Pc::connected(&srv, 1);
    let connect = |share: &str, password: &str| [path(share), path(password), path("A:")].concat();
    assert_eq!(pc.fails(0x70, &[], &connect("\\\\PCS\\TOM", "wrong")), (2, 2));
    assert_eq!(pc.fails(0x70, &[], &connect("\\\\PCS\\OTHER", "secret")), (2, 6));
    assert_eq!(pc.fails(0x70, &[], &connect("\\\\OTHER\\TOM", "secret")), (2, 4));
}

#[test]
fn two_pcs_share_a_file_and_lock_parts_of_it() {
    let srv = server("sharing", Rights::ReadWriteCreate);
    let (mut a, mut b) = (Pc::connected(&srv, 1), Pc::connected(&srv, 2));
    a.put("\\DATA.DBF", &[7; 100]);
    // Read and write, denying none.
    let fa = a.ok(0x02, &[0x42, 0], &path("\\DATA.DBF")).words[0];
    let fb = b.ok(0x02, &[0x42, 0], &path("\\DATA.DBF")).words[0];
    a.ok(0x0C, &[fa, 10, 0, 0, 0], &[]);
    assert_eq!(b.write(fb, 5, b"x"), (1, 33), "locked by the other");
    assert_eq!(b.write(fb, 20, b"x"), (0, 0), "past the lock");
    a.ok(0x0D, &[fa, 10, 0, 0, 0], &[]);
    assert_eq!(b.write(fb, 5, b"x"), (0, 0));
    assert_eq!(a.read(fa, 5, 1), b"x", "what one writes the other reads");
    let open = srv.pcfs.running().unwrap().open_files();
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].users, ["PC1", "PC2"]);
    assert_eq!(b.fails(0x02, &[0x12, 0], &path("\\DATA.DBF")), (1, 32), "one PC has it: another cannot have it alone");
    drop(a);
    b.ok(0x04, &[fb, 0, 0], &[]);
    b.ok(0x02, &[0x12, 0], &path("\\DATA.DBF"));
}

#[test]
fn a_pc_past_the_session_limit_gets_no_session() {
    let srv = server("limit", Rights::Read);
    let service = srv.pcfs.running().unwrap();
    let kept: Vec<Pc> = (1..=3).map(|n| Pc::connected(&srv, n)).collect();
    call(&service, 4, "PC4");
    let mut fourth = Connection::new(service.clone(), Addr { net: [0; 4], host: [4; 6], socket: 9 });
    let out = fourth.data(0, &message(0x72, 0, 0, &[], b"\x02PC NETWORK PROGRAM 1.0\0"), true);
    assert_eq!((out.len(), out[0].sst, out[0].data.len()), (1, crate::xns::spp::SST_END, 0));
    assert_eq!(service.sessions().len(), 3);
    drop(kept);
    assert!(service.sessions().is_empty());
}

#[test]
fn taking_a_net_share_away_closes_what_is_open_through_it() {
    let srv = server("away", Rights::ReadWriteCreate);
    let service = srv.pcfs.running().unwrap();
    let mut pc = Pc::connected(&srv, 1);
    let file = pc.ok(0x03, &[0, 0, 0], &path("\\A.TXT")).words[0];
    assert_eq!(service.users(SHARE), ["PC1"]);
    service.disconnect(SHARE);
    assert!(service.open_files().is_empty());
    assert_eq!(pc.fails(0x0A, &[file, 1, 0, 0, 0], &[]), (2, 5));
}

#[test]
fn a_file_a_pc_wrote_is_an_ordinary_file_of_the_volume() {
    let srv = server("ordinary", Rights::ReadWriteCreate);
    let mut pc = Pc::connected(&srv, 1);
    pc.put("\\LETTER.TXT", b"Dear");
    drop(pc);
    let dir = srv.fs.drawer_dir(&srv.fs.online()[0], "Tom");
    let found = std::fs::read_dir(dir).unwrap().flatten().find(|e| e.file_name().to_string_lossy().starts_with("LETTER.TXT")).unwrap();
    assert_eq!(std::fs::read(found.path()).unwrap(), b"Dear");
}

#[test]
fn the_service_does_not_start_without_a_name_and_a_limit() {
    let srv = server("start", Rights::Read);
    srv.pcfs.stop();
    srv.pcfs.clear().unwrap();
    assert_eq!(srv.pcfs.start(&srv), Err(Trouble::NoName));
    srv.pcfs.set_name("PCS").unwrap();
    assert_eq!(srv.pcfs.start(&srv), Err(Trouble::NoLimit));
    assert!(srv.pcfs.shares.list().unwrap().is_empty());
}

#[test]
fn a_password_is_not_kept_in_the_clear() {
    let srv = server("sealed", Rights::Read);
    let sealed: Vec<u8> = srv.pcfs.db().lock().query_row("SELECT password FROM shares", [], |r| r.get(0)).unwrap();
    assert!(!sealed.windows(6).any(|w| w == b"secret"));
    assert_eq!(srv.pcfs.shares.named("tom").unwrap().password, "secret");
}

#[test]
fn a_pc_that_claims_a_name_without_repeating_it_is_heard() {
    let srv = server("claim", Rights::Read);
    let service = srv.pcfs.running().unwrap();
    let head = [1, 0, 0, 0, 0, 0x28];
    assert!(wire::name_asked(&service, &[&head[..], &[1], b"PC2            \0"].concat()).is_none());
    assert!(!service.is_claimed(), "a question is no claim");
    assert!(wire::name_asked(&service, &[&head[..], &[3]].concat()).is_none());
    assert!(service.is_claimed());
    service.forget_claims();
    assert!(!service.is_claimed());
}

/// The drawer's access list names Tom alone, neither the server nor anybody
/// else.
fn only_toms(srv: &Server) {
    let volume = srv.fs.online().remove(0);
    let drawer = srv.fs.drawers(&volume).unwrap().into_iter().find(|d| d.name == "Tom").unwrap();
    for (name, _) in drawer.access {
        srv.fs.set_access(&volume, "Tom", &name, 0).unwrap();
    }
    srv.fs.set_access(&volume, "Tom", "Tom:Drongo:Xerox", crate::volumes::rights::ALL).unwrap();
}

/// The service's session has its access checks off (`PCProtocolDataImpl`
/// entry 57), for a file's attributes as for its bytes.
#[test]
fn a_pc_dates_a_file_whatever_the_drawers_access_list_says() {
    let srv = server("dates", Rights::ReadWriteCreate);
    only_toms(&srv);
    let mut pc = Pc::connected(&srv, 1);
    let (first, second, third) = (866_246_400, 900_000_000, 930_000_000);
    // With the file made and closed with its date, as COPY does.
    let file = pc.ok(0x03, &[0, 0, 0], &path("\\MEMO.TXT")).words[0];
    assert_eq!(pc.write(file, 0, b"one"), (0, 0));
    assert_eq!(pc.fails(0x04, &[file, first as u16, (first >> 16) as u16], &[]), (0, 0));
    assert_eq!(pc.dated("\\MEMO.TXT"), (0x20, first));
    // By Set Attributes, hidden too.
    assert_eq!(pc.set("\\MEMO.TXT", 0x22, second), (0, 0));
    assert_eq!(pc.dated("\\MEMO.TXT"), (0x22, second));
    assert_eq!(pc.set("\\MEMO.TXT", 0x20, 0), (0, 0), "no time leaves the date");
    assert_eq!(pc.dated("\\MEMO.TXT"), (0x20, second));
    // In place of the file that is there.
    let file = pc.ok(0x03, &[0, third as u16, (third >> 16) as u16], &path("\\MEMO.TXT")).words[0];
    pc.ok(0x04, &[file, 0, 0], &[]);
    assert_eq!(pc.dated("\\MEMO.TXT"), (0x20, third));
    pc.put("\\MEMO.TXT", b"two");
    assert_eq!(pc.get("\\MEMO.TXT"), b"two");
    // The other changes to a file.
    assert_eq!(pc.fails(0x07, &[0], &[path("\\MEMO.TXT"), path("\\NOTE.TXT")].concat()), (0, 0));
    assert_eq!(pc.fails(0x06, &[0], &path("\\NOTE.TXT")), (0, 0));
}

/// What a PC may do is the net share's to say: one that may only read
/// changes nothing but what the original lets it, the date.
#[test]
fn a_net_share_that_may_not_write_refuses_changes_to_a_file() {
    let srv = server("dates-read", Rights::ReadWriteCreate);
    only_toms(&srv);
    Pc::connected(&srv, 1).put("\\MEMO.TXT", b"one");
    assert!(srv.pcfs.shares.change(SHARE, "secret", Rights::Read).unwrap());
    let mut pc = Pc::connected(&srv, 2);
    let was = pc.dated("\\MEMO.TXT");
    for attributes in [0x21, 0x22, 0x24] {
        assert_eq!(pc.set("\\MEMO.TXT", attributes, 866_246_400), (2, 4), "{attributes:#x}");
    }
    let time = [866_246_400u32 as u16, (866_246_400u32 >> 16) as u16];
    assert_eq!(pc.fails(0x03, &[0, time[0], time[1]], &path("\\MEMO.TXT")), (2, 4));
    assert_eq!(pc.fails(0x02, &[1, 0], &path("\\MEMO.TXT")), (2, 4), "opened to write");
    assert_eq!(pc.dated("\\MEMO.TXT"), was);
    // A date alone needs no right to create (`PCFileOpsAImpl` entry 15).
    assert_eq!(pc.set("\\MEMO.TXT", 0x20, 866_246_400), (0, 0));
}

/// A PC whose workstation entry has a Clock Offset dates files by its own
/// clock, and other machines by the server's.
#[test]
fn a_pc_with_a_clock_offset_gives_and_gets_a_files_date_by_it() {
    let srv = server("star-clock", Rights::ReadWriteCreate);
    let name = crate::chs::Name::parse("PC", &srv.chs.default);
    crate::xns::add_workstation(&srv.chs, &name, "").unwrap();
    let mut entry = crate::chs::workstation::Workstation { processor: Some([1; 6]), workarounds: vec![crate::chs::workstation::Workaround::ClockOffset], clock: None };
    assert!(entry.set_offset(crate::time::ClockOffset::Y2K, crate::store::now_unix()));
    srv.chs.set_workstation(&name, srv.here().net, &entry).unwrap();
    let (mut old, mut new) = (Pc::connected(&srv, 1), Pc::connected(&srv, 2));
    old.put("\\MEMO.TXT", b"x");
    // Set Attributes: the time is its second and third words.
    let in_1997 = 866_246_400u32;
    old.ok(0x09, &[0x20, in_1997 as u16, (in_1997 >> 16) as u16, 0, 0, 0, 0, 0], &path("\\MEMO.TXT"));
    let time = |pc: &mut Pc| {
        let w = pc.ok(0x08, &[], &path("\\MEMO.TXT")).words;
        u32::from(w[1]) | u32::from(w[2]) << 16
    };
    assert_eq!(time(&mut old), in_1997);
    assert!(time(&mut new).abs_diff(in_1997 + 10_227 * 86_400) <= 3600, "the hour's zone may be another");
    // A new file is of now, 28 years ago there.
    old.put("\\NEW.TXT", b"x");
    let now = |pc: &mut Pc| {
        let w = pc.ok(0x08, &[], &path("\\NEW.TXT")).words;
        u32::from(w[1]) | u32::from(w[2]) << 16
    };
    assert!((now(&mut new) - now(&mut old)).abs_diff(10_227 * 86_400) <= 3600);
}
