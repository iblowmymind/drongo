//! The Remote Batch Service at work with one partner: the line made and
//! kept (as the partner's line usage and hours say), the job submission
//! drawer checked for tasks and each task sent, and what the partner
//! sends filed in the output drawer.

use super::bsc::{self, Block, Frame, Station};
use super::{ebcdic, Device, Interp, LineUsage, Partner, Peer, StationType};
use crate::exec::remote::{resolve_for, Entry, Place};
use crate::server::Server;
use crate::store::now_unix;
use std::net::{TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

const SOURCE: &str = "Remote Batch Service";
/// The folder failed tasks go to, in the job submission drawer.
pub const ERROR_FOLDER: &str = "Error Folder";
/// The longest file sent or received (scratch space), in bytes.
pub const MAX_FILE: usize = 16 << 20;
/// The scratch space a received file may take, in 512-byte pages.
pub const SCRATCH_PAGES: u64 = 4000;
/// Lines of an instructions document read.
const MAX_INSTRUCTIONS: usize = 1000;

fn log(server: &Server, m: &str) {
    server.log(SOURCE, &format!("RBS: {m}"));
}

/// Sleep up to `d`, waking early when told to stop; true if told.
fn nap(stop: &AtomicBool, d: Duration) -> bool {
    let end = std::time::Instant::now() + d;
    while std::time::Instant::now() < end {
        if stop.load(Ordering::SeqCst) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100).min(end.saturating_duration_since(std::time::Instant::now())));
    }
    stop.load(Ordering::SeqCst)
}

/// Minutes since local midnight.
fn minute_of_day() -> u16 {
    let t = now_unix() + crate::time::host_utc_offset();
    (t.rem_euclid(86_400) / 60) as u16
}

/// A telephone number as an address: `host:port`, or Hercules' dial
/// digits `ip*ip*ip*ip*port`.
pub fn dial_address(phone: &str) -> Option<String> {
    let p = phone.trim();
    let parts: Vec<&str> = p.split('*').collect();
    if parts.len() == 5 && parts.iter().all(|x| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit())) {
        let ip: Vec<u8> = parts[..4].iter().filter_map(|x| x.parse().ok()).collect();
        let port: u16 = parts[4].parse().ok()?;
        return (ip.len() == 4).then(|| format!("{}.{}.{}.{}:{port}", ip[0], ip[1], ip[2], ip[3]));
    }
    p.rsplit_once(':').filter(|(h, port)| !h.is_empty() && port.parse::<u16>().is_ok()).map(|_| p.to_string())
}

fn call(addr: &str) -> Option<TcpStream> {
    let a = addr.to_socket_addrs().ok()?.next()?;
    TcpStream::connect_timeout(&a, Duration::from_secs(10)).ok()
}

/// Wait for the partner to call; None if told to stop first.
fn answer(l: &TcpListener, stop: &AtomicBool) -> Option<TcpStream> {
    loop {
        match l.accept() {
            Ok((s, _)) => {
                let _ = s.set_nonblocking(false);
                return Some(s);
            }
            Err(_) => {
                if nap(stop, Duration::from_millis(250)) {
                    return None;
                }
            }
        }
    }
}

/// The partner's work until the service stops or another partner is
/// chosen.
pub fn worker(server: &Arc<Server>, p: &Partner, stop: &AtomicBool) {
    let port = server.rbs.port().unwrap_or_default();
    let listener = match p.usage {
        LineUsage::AnswerOnly | LineUsage::ManualDialing => match TcpListener::bind(port.address.as_str()) {
            Ok(l) => {
                let _ = l.set_nonblocking(true);
                Some(l)
            }
            Err(e) => {
                log(server, &format!("Failed: cannot answer calls at {}: {e}", port.address));
                return;
            }
        },
        LineUsage::Dedicated | LineUsage::AutomaticDialing => None,
    };
    let mut last_session = 0i64;
    while !stop.load(Ordering::SeqCst) {
        if !super::within(p.hours, minute_of_day()) {
            nap(stop, Duration::from_secs(20));
            continue;
        }
        if p.usage == LineUsage::AutomaticDialing && last_session != 0 {
            // A dialing line calls again when enough jobs wait, or the
            // minutes have passed.
            let waiting = tasks(server, p).map_or(0, |v| v.len());
            if waiting < usize::from(p.recreate.0) && now_unix() - last_session < i64::from(p.recreate.1) * 60 {
                nap(stop, Duration::from_secs(5));
                continue;
            }
        }
        let line = match (&listener, p.usage) {
            (Some(l), _) => answer(l, stop),
            (None, LineUsage::AutomaticDialing) => dial_address(&p.phone).and_then(|a| call(&a)),
            (None, _) => call(&port.address),
        };
        if stop.load(Ordering::SeqCst) {
            break;
        }
        server.rbs.stats().counts.attempts += 1;
        let Some(line) = line else {
            server.rbs.stats().counts.comm_errors += 1;
            last_session = now_unix();
            nap(stop, Duration::from_secs(10));
            continue;
        };
        let _ = line.set_nodelay(true);
        session(server, p, line, stop);
        last_session = now_unix();
    }
}

/// One connection.
fn session(server: &Arc<Server>, p: &Partner, mut line: TcpStream, stop: &AtomicBool) {
    let began = now_unix();
    {
        let mut s = server.rbs.stats();
        s.counts.connections += 1;
        s.connected_since = Some(began);
    }
    log(server, &format!("Communication session started with {}", p.name));
    let mut tapped = crate::cms::TappedLine { inner: &mut line, tap: crate::cms::Tap::new(server.cms.clone(), crate::cms::LOCAL_LINE) };
    let mut st = Station { line: &mut tapped, primary: p.station == StationType::Primary, counts: bsc::Counts::default() };
    let mut ok = true;
    if let (Peer::Mainframe, Some((on, _))) = (p.peer, &p.signon) {
        ok = send_files(server, p, &mut st, &[records_blocks(p, &[on.as_bytes().to_vec()], true)]).is_ok();
    }
    let mut next_check = began;
    let mut last_activity = began;
    while ok && !stop.load(Ordering::SeqCst) && super::within(p.hours, minute_of_day()) {
        let now = now_unix();
        if now >= next_check {
            next_check = now + i64::from(p.check) * 60;
            match run_tasks(server, p, &mut st) {
                Ok(0) => {}
                Ok(_) => last_activity = now_unix(),
                Err(()) => ok = false,
            }
        }
        match bsc::read_frame(st.line, Duration::from_secs(1)) {
            Ok(Some(Frame::Enq | Frame::Id(_))) => {
                st.counts.enqs_received += 1;
                let t0 = now_unix();
                match st.receive() {
                    Ok(files) => {
                        server.rbs.stats().counts.receive_seconds += (now_unix() - t0) as u64;
                        file_received(server, p, files);
                    }
                    Err(_) => {
                        let mut s = server.rbs.stats();
                        s.counts.aborted += 1;
                        s.counts.aborted_receiving += 1;
                        s.counts.comm_errors += 1;
                        ok = false;
                    }
                }
                last_activity = now_unix();
            }
            Ok(Some(Frame::DisconnectRequest)) => break,
            Ok(Some(_)) => st.counts.garbled += 1,
            Ok(None) => {}
            Err(_) => ok = false,
        }
        if let Some(n) = p.inactivity {
            if now_unix() - last_activity >= i64::from(n) {
                server.rbs.stats().counts.inactive_closes += 1;
                log(server, "Ending communication session (line inactive)");
                break;
            }
        }
        // A dialing line hangs up once nothing is left to do.
        if p.usage == LineUsage::AutomaticDialing && p.inactivity.is_none() && now_unix() - last_activity > 60 {
            break;
        }
    }
    if ok {
        if let (Peer::Mainframe, Some((_, off))) = (p.peer, &p.signon) {
            let _ = send_files(server, p, &mut st, &[records_blocks(p, &[off.as_bytes().to_vec()], true)]);
        }
    }
    if stop.load(Ordering::SeqCst) {
        log(server, "Ending communication session (service stop)");
    }
    let counts = st.counts;
    let _ = line.shutdown(std::net::Shutdown::Both);
    let mut s = server.rbs.stats();
    s.counts.add_line(&counts);
    s.counts.connect_seconds += (now_unix() - began).max(0) as u64;
    s.connected_since = None;
    drop(s);
    log(server, "Communication session ended");
}

/// One transmission: bid, the files' blocks, EOT.  Contention lost to a
/// primary partner is answered by taking its transmission first.
fn send_files(server: &Server, p: &Partner, st: &mut Station<'_>, files: &[Vec<Block>]) -> Result<(), bsc::Failed> {
    let mut tries = 0;
    loop {
        match st.bid() {
            Ok(()) => break,
            Err(bsc::Failed::Contention) if tries < 3 => {
                tries += 1;
                let got = st.receive()?;
                file_received(server, p, got);
            }
            Err(e) => return Err(e),
        }
    }
    let all: Vec<Block> = files.concat();
    let r = st.send_blocks(&all);
    let _ = st.end();
    r
}

/// Text records as blocks for the partner's device.
fn records_blocks(p: &Partner, lines: &[Vec<u8>], last: bool) -> Vec<Block> {
    let recs: Vec<Vec<u8>> = lines
        .iter()
        .map(|l| {
            let e: Vec<u8> = l.iter().map(|&b| ebcdic::to_ebcdic(b)).collect();
            if p.device == Device::D3780 { bsc::compress(&e) } else { e }
        })
        .collect();
    let mut v = bsc::blocks(&recs, usize::from(p.block));
    if let Some(b) = v.last_mut() {
        b.last = last;
    }
    v
}

/// A task: its folder, and what it says to send.
struct Task {
    entry: Entry,
    items: Vec<(Interp, String)>,
}

/// The instructions document's lines: `<type>: <document or folder>`.
pub fn instructions(text: &str) -> Result<Vec<(Interp, String)>, String> {
    let mut v = Vec::new();
    for l in text.split(['\r', '\n']).take(MAX_INSTRUCTIONS) {
        let l = l.trim();
        if l.is_empty() {
            continue;
        }
        let (kind, name) = l.split_once(':').ok_or_else(|| format!("Instructions line not understood: {l}"))?;
        let how = match kind.trim().to_ascii_uppercase().as_str() {
            "DP" => Interp::Dp,
            "WP" => Interp::Wp,
            "XNS" => Interp::Xns,
            "FOREIGN" => Interp::Uninterpreted,
            _ => return Err(format!("Unknown transmission type in instructions: {}", kind.trim())),
        };
        let name = name.trim();
        if name.is_empty() {
            return Err(format!("No document named in instructions line: {l}"));
        }
        v.push((how, name.to_string()));
    }
    if v.is_empty() {
        return Err("The instructions document names nothing to send.".into());
    }
    Ok(v)
}

fn place(server: &Server, p: &Partner, drawer: &str) -> Result<Place, String> {
    resolve_for(server, None, &format!("({}){drawer}", p.file_service)).map_err(str::to_string)
}

/// The tasks waiting: the folders of the job submission drawer (but its
/// error folder), oldest first.
fn tasks(server: &Server, p: &Partner) -> Result<Vec<Entry>, String> {
    let mut dir = place(server, p, &p.submission)?;
    let mut v: Vec<Entry> = dir.entries()?.into_iter().filter(|e| e.is_dir && !e.name.eq_ignore_ascii_case(ERROR_FOLDER)).collect();
    dir.finish();
    v.sort_by_key(|e| e.created);
    Ok(v)
}

/// Send every waiting task; the number sent, or Err when the line
/// failed.
fn run_tasks(server: &Arc<Server>, p: &Partner, st: &mut Station<'_>) -> Result<usize, ()> {
    let waiting = match tasks(server, p) {
        Ok(v) => v,
        Err(_) => {
            server.rbs.stats().counts.fs_unavailable += 1;
            return Ok(0);
        }
    };
    {
        let mut s = server.rbs.stats();
        let n = waiting.len() as u64;
        s.counts.bin_samples += 1;
        s.counts.bin_total += n;
        if n > s.counts.bin_max {
            s.counts.bin_max = n;
            s.bin_max_at = Some(now_unix());
        }
    }
    let mut sent = 0;
    for entry in waiting {
        let t0 = now_unix();
        let task = match read_task(server, p, &entry) {
            Ok(t) => t,
            Err(why) => {
                fail(server, p, &entry, &why, true);
                continue;
            }
        };
        let (files, sizes) = match fetch(server, p, &task) {
            Ok(x) => x,
            Err(why) => {
                fail(server, p, &entry, &why, true);
                continue;
            }
        };
        let t1 = now_unix();
        server.rbs.stats().counts.fetch_seconds += (t1 - t0).max(0) as u64;
        match send_files(server, p, st, &files) {
            Ok(()) => {
                let mut s = server.rbs.stats();
                s.counts.send_seconds += (now_unix() - t1).max(0) as u64;
                s.counts.send_waits += 1;
                s.counts.send_wait_seconds += u64::from(crate::xns::filing::tree::now().saturating_sub(entry.created));
                for ((how, _), size) in task.items.iter().zip(&sizes) {
                    s.counts.sent(*how, *size);
                }
                drop(s);
                if let Ok(mut dir) = place(server, p, &p.submission) {
                    let _ = dir.delete_dir(&entry);
                    dir.finish();
                }
                log(server, &format!("Task {} sent", entry.name));
                sent += 1;
            }
            Err(e) => {
                fail(server, p, &entry, &format!("Transmission failed: {e:?}"), false);
                return Err(());
            }
        }
    }
    Ok(sent)
}

fn read_task(server: &Server, p: &Partner, entry: &Entry) -> Result<Task, String> {
    let mut dir = place(server, p, &format!("{}/{}", p.submission, entry.name))?;
    let all = dir.entries()?;
    let ins = all.iter().filter(|e| !e.is_dir && e.name.to_ascii_lowercase().starts_with("instructions")).max_by_key(|e| e.version).ok_or("Instructions document not found in task folder.")?;
    let data = dir.read(ins)?;
    dir.finish();
    let text: String = data.iter().take(64 * 1024).map(|&b| char::from(b)).collect();
    Ok(Task { entry: entry.clone(), items: instructions(&text)? })
}

/// What a task sends: each document's blocks, and sizes.
fn fetch(server: &Server, p: &Partner, task: &Task) -> Result<(Vec<Vec<Block>>, Vec<u64>), String> {
    let mut dir = place(server, p, &format!("{}/{}", p.submission, task.entry.name))?;
    let all = dir.entries()?;
    let etx = server.rbs.interpretation().unwrap_or(p.interpretation).etx;
    let n = task.items.len();
    let mut files = Vec::new();
    let mut sizes = Vec::new();
    for (i, (how, name)) in task.items.iter().enumerate() {
        let e = all.iter().filter(|e| e.name.eq_ignore_ascii_case(name)).max_by_key(|e| e.version).ok_or_else(|| format!("Document not found in task folder: {name}"))?;
        let last = etx || i + 1 == n;
        let mut blocks = match how {
            Interp::Xns => {
                let data = dir.serialize(server, e)?;
                sizes.push(data.len() as u64);
                bsc::raw_blocks(&data, usize::from(p.block))
            }
            _ if e.is_dir => return Err(format!("A folder can only be sent as XNS: {name}")),
            Interp::Uninterpreted => {
                let data = dir.read(e)?;
                sizes.push(data.len() as u64);
                bsc::raw_blocks(&data, usize::from(p.block))
            }
            Interp::Dp | Interp::Wp => {
                if e.file_type != crate::xns::filing::attributes::T_TEXT && e.file_type != crate::xns::filing::attributes::T_UNSPECIFIED {
                    return Err(format!("Only text documents can be sent as {}: {name}", how.word()));
                }
                let data = dir.read(e)?;
                if data.len() > MAX_FILE {
                    return Err(format!("Document too large: {name}"));
                }
                sizes.push(data.len() as u64);
                let lines: Vec<Vec<u8>> = data.split(|&b| b == b'\r' || b == b'\n').map(<[u8]>::to_vec).collect();
                let lines = match lines.last() {
                    Some(l) if l.is_empty() => lines[..lines.len() - 1].to_vec(),
                    _ => lines,
                };
                for l in &lines {
                    if let Some(rest) = l.strip_prefix(b"//*RBSRECEIVEDFILENAME:") {
                        if let Some(n) = received_name(rest) {
                            server.rbs.push_name(n);
                        }
                    }
                }
                records_blocks(p, &lines, true)
            }
        };
        if let Some(b) = blocks.last_mut() {
            b.last = last;
        }
        files.push(blocks);
    }
    dir.finish();
    Ok((files, sizes))
}

/// The name after `RBSRECEIVEDFILENAME:`: `(n) name`, n the name's
/// length in characters.
fn received_name(rest: &[u8]) -> Option<String> {
    let t: String = rest.iter().take(200).map(|&b| char::from(b)).collect();
    let t = t.trim();
    let name = match t.strip_prefix('(').and_then(|r| r.split_once(')')) {
        Some((n, r)) => {
            let r = r.trim_start();
            match n.trim().parse::<usize>() {
                Ok(n) => r.chars().take(n).collect(),
                Err(_) => r.to_string(),
            }
        }
        None => t.to_string(),
    };
    let name: String = name.chars().filter(|c| !c.is_control() && *c != '/').collect();
    (!name.trim().is_empty()).then(|| name.trim().to_string())
}

/// A failed task: copied to the error folder and taken from the drawer,
/// and its submitter told by mail.
fn fail(server: &Server, p: &Partner, entry: &Entry, why: &str, user_error: bool) {
    log(server, &format!("Task {} failed: {why}", entry.name));
    {
        let mut s = server.rbs.stats();
        s.counts.aborted += 1;
        if user_error {
            s.counts.aborted_user += 1;
        } else {
            s.counts.aborted_sending += 1;
        }
    }
    if let Ok(mut dir) = place(server, p, &p.submission) {
        let copied = dir.serialize(server, entry).and_then(|data| {
            if !dir.entries()?.iter().any(|e| e.is_dir && e.name.eq_ignore_ascii_case(ERROR_FOLDER)) {
                dir.make_dir(ERROR_FOLDER, None)?;
            }
            let mut errors = place(server, p, &format!("{}/{ERROR_FOLDER}", p.submission))?;
            let r = errors.deserialize(server, None, &data);
            errors.finish();
            r
        });
        if copied.is_ok() {
            let _ = dir.delete_dir(entry);
        }
        dir.finish();
    }
    if entry.created_by.is_empty() || server.state(crate::catalog::Service::Mail) != Some(crate::server::Run::Started) {
        return;
    }
    let from = server.rbs.name().map_or_else(|| server.name(), |(n, _)| n);
    let text = format!("Remote Batch Service task \"{}\" for communication partner {} was not sent.\r{why}\rThe task folder was copied to the folder \"{ERROR_FOLDER}\" in the file drawer {}.", entry.name, p.name, p.submission);
    let _ = server.mail.post_text(&from, "Remote Batch Service task failed", &text, std::slice::from_ref(&entry.created_by));
}

/// Store what the partner sent in the output drawer.
fn file_received(server: &Server, p: &Partner, files: Vec<bsc::Received>) {
    let it = server.rbs.interpretation().unwrap_or(p.interpretation);
    for f in files {
        let t0 = now_unix();
        let (component, recs) = if f.transparent { (None, Vec::new()) } else { bsc::records(&f.blocks) };
        let mut how = match (component, it.dcn) {
            (Some(bsc::DC1), Some((print, _))) => print,
            (Some(bsc::DC2), Some((_, punch))) => punch,
            _ => it.default,
        };
        if f.transparent && matches!(how, Interp::Dp | Interp::Wp) {
            how = Interp::Uninterpreted;
        }
        let (data, file_type) = match how {
            Interp::Dp | Interp::Wp => {
                let lines: Vec<Vec<u8>> = recs.iter().map(|r| r.iter().map(|&b| ebcdic::from_ebcdic(b)).collect()).collect();
                (lines.join(&b'\r'), crate::xns::filing::attributes::T_TEXT)
            }
            Interp::Xns | Interp::Uninterpreted => (f.blocks.concat(), it.file_type.code()),
        };
        let size = data.len() as u64;
        if data.len() as u64 > SCRATCH_PAGES * 512 {
            let mut s = server.rbs.stats();
            s.counts.scratch_short += 1;
            s.counts.aborted += 1;
            s.counts.aborted_receiving += 1;
            continue;
        }
        {
            let mut s = server.rbs.stats();
            s.counts.scratch_max = s.counts.scratch_max.max(size.div_ceil(512));
        }
        let named = if matches!(how, Interp::Dp | Interp::Wp) || it.file_type == super::FileType::Text {
            data.split(|&b| b == b'\r' || b == b'\n').take(100).find_map(|l| {
                let at = l.windows(20).position(|w| w == b"RBSRECEIVEDFILENAME:")?;
                received_name(&l[at + 20..])
            })
        } else {
            None
        };
        let name = named.or_else(|| server.rbs.pop_name()).unwrap_or_else(|| {
            let t = (now_unix() + crate::time::host_utc_offset()).rem_euclid(86_400);
            format!("{:02}:{:02}:{:02} ({}) {}", t / 3600, t / 60 % 60, t % 60, how.word(), p.name)
        });
        let stored = place(server, p, &p.output).and_then(|mut dir| {
            let r = if how == Interp::Xns {
                dir.deserialize(server, None, &data).or_else(|_| dir.store_typed(&name, &data, crate::xns::filing::tree::now(), None, Some(file_type)))
            } else {
                dir.store_typed(&name, &data, crate::xns::filing::tree::now(), None, Some(file_type))
            };
            dir.finish();
            r
        });
        let mut s = server.rbs.stats();
        match stored {
            Ok(()) => {
                s.counts.received(how, size);
                s.counts.converted += size;
                s.counts.receive_waits += 1;
                s.counts.store_seconds += (now_unix() - t0).max(0) as u64;
            }
            Err(_) => {
                s.counts.filing_errors += 1;
                s.counts.aborted += 1;
                s.counts.aborted_filing += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests;
