//! Methods the management GUI asked for: a live log tail, a metrics
//! snapshot, open sessions, Clearinghouse domains and typed object lists,
//! file drawer and volume changes, printers and fonts, mail headers and
//! boot files.

use super::{bad, ch, refused, Call, Fault};
use crate::chs::{property, Name};
use crate::volumes::rights;
use serde_json::{json, Value};
use std::sync::atomic::Ordering::Relaxed;

/// The API's version: it goes up when a method changes shape.
pub const API_VERSION: u32 = 2;

/// The largest binary payload a call carries or returns (before base64).
pub const MAX_PAYLOAD: usize = 16 << 20;

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64(data: &[u8]) -> String {
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (u32::from(c[0]) << 16) | (u32::from(*c.get(1).unwrap_or(&0)) << 8) | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= c.len() {
                s.push(B64[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

const B64_DEC: [u8; 256] = {
    let mut t = [0xFF; 256];
    let mut i = 0;
    while i < 64 {
        t[B64[i] as usize] = i as u8;
        i += 1;
    }
    t
};

/// Standard base64, padding optional, whitespace ignored; None if malformed.
pub fn unbase64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let (mut acc, mut bits) = (0u32, 0);
    for b in s.bytes() {
        if b.is_ascii_whitespace() {
            continue;
        }
        if b == b'=' {
            break;
        }
        let v = B64_DEC[usize::from(b)];
        if v == 0xFF {
            return None;
        }
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

pub(super) fn payload(c: &Call, key: &str) -> Result<Vec<u8>, Fault> {
    let text = c.text(key)?;
    if text.len() > MAX_PAYLOAD.div_ceil(3) * 4 + 4 {
        return Err(bad(format!("\"{key}\" is at most {MAX_PAYLOAD} bytes")));
    }
    unbase64(text).ok_or_else(|| bad(format!("\"{key}\" is not base64")))
}

// --- Genesis, on a server that is set up ---

pub fn genesis_status(c: &Call) -> Result<Value, Fault> {
    Ok(json!({"done": true, "server": c.server.name()}))
}

pub fn genesis_parse_network(c: &Call) -> Result<Value, Fault> {
    crate::api::setup::parse_network(c.params).map_err(|(code, message, _)| Fault::new(code, message))
}

pub fn genesis_run(_: &Call) -> Result<Value, Fault> {
    Err(Fault::new(super::FORBIDDEN, "Genesis has already been done on this prefix."))
}

// --- System and server ---

pub fn system_version(_: &Call) -> Result<Value, Fault> {
    Ok(json!({"drongo": env!("CARGO_PKG_VERSION"), "api": API_VERSION}))
}

/// server.log {after}: lines after a log id, oldest first, for a live tail.
pub fn server_log_after(c: &Call, after: i64, limit: usize) -> Result<Value, Fault> {
    let conn = c.server.prefix.config.lock();
    let mut q = conn.prepare("SELECT id, time, source, message, id IN (SELECT line FROM log_failures) FROM log WHERE id > ?1 ORDER BY id LIMIT ?2").map_err(|e| refused(e.to_string()))?;
    let rows = q
        .query_map(rusqlite::params![after, limit as i64], |r| Ok(json!({"id": r.get::<_, i64>(0)?, "time": r.get::<_, i64>(1)?, "source": r.get::<_, String>(2)?, "message": r.get::<_, String>(3)?, "failed": r.get::<_, bool>(4)?})))
        .map_err(|e| refused(e.to_string()))?;
    Ok(Value::Array(rows.flatten().collect()))
}

pub fn server_metrics(c: &Call) -> Result<Value, Fault> {
    let s = c.server;
    let fs = s.filing_activity.statistics();
    let d = &s.directory_counters;
    let mail = s.mail.stats.snapshot();
    let mut print = serde_json::Map::new();
    for p in s.spool.printers().unwrap_or_default() {
        let mut m = serde_json::Map::new();
        for st in crate::print::spooler::Stat::ALL {
            let (since_boot, total) = s.spool.stat(&p.name, st);
            m.insert(st.text().to_string(), json!({"sinceStart": since_boot, "total": total}));
        }
        m.insert("pending".into(), json!(s.spool.documents(&p.name, false).map(|d| d.len()).unwrap_or(0)));
        print.insert(p.name.clone(), Value::Object(m));
    }
    let b = &s.boot.stats;
    let ethernet = s.ethernet.read();
    let ecs: u64 = s.ecs.ports().unwrap_or_default().iter().map(|p| s.ecs.statistics(p.line).connections.load(Relaxed)).sum();
    Ok(json!({
        "time": crate::store::now_unix(),
        "clearinghouse": {"calls": d.clearinghouse_calls.load(Relaxed), "domains": s.chs.all_domains().map(|v| v.len()).unwrap_or(0)},
        "authentication": {"accepted": d.credentials_accepted.load(Relaxed), "refused": d.credentials_refused.load(Relaxed)},
        "file": {
            "sessionsOpen": s.filing_activity.connections().len(), "connections": fs.connections, "opens": fs.opens, "deletes": fs.deletes,
            "stores": fs.stores, "retrieves": fs.retrieves, "lists": fs.lists, "since": fs.since,
        },
        "mail": {"received": mail.received, "localDeliveries": mail.local_deliveries, "messages": s.mail.messages(), "pages": s.mail.pages(), "sessionsOpen": s.mail.sessions.active().len()},
        "print": Value::Object(print),
        "boot": {"bootRequested": b.boot_requested.load(Relaxed), "bootSent": b.boot_sent.load(Relaxed), "microcodeRequested": b.microcode_requested.load(Relaxed), "microcodeSent": b.microcode_sent.load(Relaxed)},
        "ethernet": {"bytesReceived": ethernet.words_received * 2, "bytesSent": ethernet.words_sent * 2},
        "ecs": {"sessions": ecs},
        "irs": {"routes": s.irs.routes().len(), "circuits": s.irs.circuits().map(|v| v.len()).unwrap_or(0)},
        "executives": s.executives().len(),
    }))
}

pub fn server_sessions(c: &Call) -> Result<Value, Fault> {
    let s = c.server;
    let mut v: Vec<Value> = s
        .filing_activity
        .connections()
        .into_iter()
        .map(|x| json!({"service": "File Service", "protocol": "Filing", "user": x.user, "peer": x.volume, "since": x.start, "lastActivity": x.last}))
        .collect();
    for a in s.mail.sessions.active() {
        v.push(json!({"service": "Mail Service", "protocol": a.kind, "user": a.user.to_string(), "peer": Value::Null, "since": a.since, "lastActivity": a.last_action}));
    }
    for e in s.executives() {
        let user = e.user().map(|(u, _)| u.name);
        v.push(json!({"service": "Executive", "protocol": "Executive", "user": user, "peer": e.host, "since": e.created, "lastActivity": e.last_activity()}));
    }
    Ok(Value::Array(v))
}

// --- Clearinghouse ---

/// chs.objects {detail: true}: each name with its property numbers.
pub fn chs_objects_detail(c: &Call, names: Vec<Name>) -> Result<Value, Fault> {
    Ok(Value::Array(
        names
            .into_iter()
            .map(|n| {
                let props = c.server.chs.properties(&n).map(|(_, p)| p).unwrap_or_default();
                json!({"name": n.to_string(), "properties": props, "user": props.contains(&property::USER)})
            })
            .collect(),
    ))
}

fn domain_param(c: &Call) -> Result<(String, String), Fault> {
    let d = c.text("domain")?;
    let (dom, org) = d.split_once(':').ok_or_else(|| bad("\"domain\" is domain:organization"))?;
    if dom.trim().is_empty() || org.trim().is_empty() || dom.len() > 20 || org.len() > 20 {
        return Err(bad("a domain and an organization are 1 to 20 characters each"));
    }
    Ok((org.trim().to_string(), dom.trim().to_string()))
}

pub fn chs_domain_add(c: &Call) -> Result<Value, Fault> {
    let (org, dom) = domain_param(c)?;
    if !c.server.chs.create_domain(&org, &dom).map_err(|e| ch(&e))? {
        return Err(refused(format!("Domain {dom}:{org} already exists.")));
    }
    Ok(Value::Null)
}

pub fn chs_domain_delete(c: &Call) -> Result<Value, Fault> {
    let (org, dom) = domain_param(c)?;
    if !c.server.chs.domain_exists(&org, &dom) {
        return Err(refused(format!("No domain {dom}:{org}.")));
    }
    c.server.chs.delete_domain(&org, &dom).map_err(|e| ch(&e))?;
    Ok(Value::Null)
}

// --- File Service ---

fn drawer_param(c: &Call) -> Result<(String, crate::volumes::Drawer), Fault> {
    let volume = c.name("volume")?.to_string();
    let name = c.text("drawer")?;
    let d = c.server.fs.drawer(&volume, name).map_err(|e| refused(e.to_string()))?.ok_or_else(|| refused(format!("No file drawer {name} on {volume}.")))?;
    Ok((volume, d))
}

/// fs.drawer.access.set {volume, drawer, member, rights}: rights a list
/// of read, write, add, remove, owner (empty: off the list).
pub fn fs_drawer_access_set(c: &Call) -> Result<Value, Fault> {
    let (volume, d) = drawer_param(c)?;
    let member = c.server.qualify(c.text("member")?);
    let list = c.params.get("rights").and_then(Value::as_array).ok_or_else(|| bad("\"rights\" (a list) is required"))?;
    let mut r = 0;
    for x in list {
        r |= match x.as_str().map(str::to_ascii_lowercase).as_deref() {
            Some("read") => rights::READ,
            Some("write") => rights::WRITE,
            Some("add") => rights::ADD,
            Some("remove") => rights::REMOVE,
            Some("owner") => rights::OWNER,
            _ => return Err(bad("each right is read, write, add, remove or owner")),
        };
    }
    c.server.fs.set_access(&volume, &d.name, &member, r).map_err(|e| refused(e.to_string()))?;
    c.server.volumes_changed();
    Ok(Value::Null)
}

/// fs.drawer.set {volume, drawer, name?, owner?, pageLimit?}.
pub fn fs_drawer_set(c: &Call) -> Result<Value, Fault> {
    let (volume, d) = drawer_param(c)?;
    let name = c.text_or("name", &d.name)?.trim().to_string();
    if name.is_empty() {
        return Err(bad("a drawer name is 1 to 100 characters"));
    }
    if let Some(why) = crate::volumes::drawer_name_problem(&name).filter(|_| name != d.name) {
        return Err(bad(why));
    }
    let owner = match c.params.get("owner") {
        None | Some(Value::Null) => d.owner.clone(),
        Some(_) => c.name("owner")?.to_string(),
    };
    let limit = match c.number("pageLimit")? {
        None => d.page_limit,
        Some(n) => u32::try_from(n).ok().filter(|&n| n <= 2_147_483_647).ok_or_else(|| bad("\"pageLimit\" is 0 to 2147483647"))?,
    };
    if name != d.name && c.server.filing_activity.in_use(&volume, &d.name, std::path::Path::new("")) {
        return Err(refused("That file drawer is in use.  Please try again later."));
    }
    let new = crate::volumes::Drawer { name, owner, page_limit: limit, ..d.clone() };
    if !c.server.fs.change_drawer(&volume, &d.name, &new).map_err(|e| refused(e.to_string()))? {
        return Err(refused(format!("Drawer {} already exists.", new.name)));
    }
    c.server.volumes_changed();
    Ok(Value::Null)
}

pub fn fs_volume_delete(c: &Call) -> Result<Value, Fault> {
    let name = c.name("name")?.to_string();
    let v = c.server.fs.volume(&name).map_err(|e| refused(e.to_string()))?.ok_or_else(|| refused(format!("No volume {name}.")))?;
    if v.state == crate::volumes::State::Online {
        return Err(refused("Take the volume offline first."));
    }
    if !c.server.fs.is_empty(&name) && !c.flag("force")?.unwrap_or(false) {
        return Err(refused("Volume is not empty; give force: true to delete it anyway."));
    }
    c.server.delete_volume(&name).map_err(|e| refused(e.to_string()))?;
    Ok(Value::Null)
}

/// fs.browse {volume, path?}: the files of a drawer's directory, with
/// their attributes; no path lists the drawers.
pub fn fs_browse(c: &Call) -> Result<Value, Fault> {
    use crate::xns::filing::tree::{Node, Tree, XEROX_EPOCH};
    let volume = c.name("volume")?.to_string();
    let path = c.text_or("path", "")?;
    let mut parts = path.split('/').filter(|p| !p.is_empty());
    let Some(drawer) = parts.next() else {
        let drawers = c.server.fs.drawers(&volume).map_err(|e| refused(e.to_string()))?;
        return Ok(Value::Array(drawers.iter().map(|d| json!({"name": d.name, "isDirectory": true, "pages": c.server.fs.pages(&volume, &d.name)})).collect()));
    };
    let d = c.server.fs.drawer(&volume, drawer).map_err(|e| refused(e.to_string()))?.ok_or_else(|| refused(format!("No file drawer {drawer}.")))?;
    let t = Tree::new(vec![crate::store::Share { server: String::new(), volume: String::new(), dir: c.server.fs.drawer_dir(&volume, &d.name) }]);
    let mut node = Node::In { share: 0, rel: std::path::PathBuf::new() };
    for p in parts {
        let child = t.children(&node).into_iter().filter(|x| x.is_dir && x.name().eq_ignore_ascii_case(p.as_bytes())).max_by_key(|x| x.version()).ok_or_else(|| refused(format!("No folder {p}.")))?;
        node = t.child_node(&node, &child.host).ok_or_else(|| refused(format!("No folder {p}.")))?;
    }
    let unix = |x: u32| i64::from(x) - XEROX_EPOCH;
    let user = |u: &Option<crate::xns::filing::tree::User>| u.as_ref().map(|[o, d, n]| format!("{n}:{d}:{o}"));
    Ok(Value::Array(
        t.children(&node)
            .iter()
            .map(|x| {
                json!({
                    "name": String::from_utf8_lossy(&x.name()), "version": x.version(), "isDirectory": x.is_dir, "size": x.size,
                    "type": x.meta.file_type.unwrap_or(if x.is_dir { 1 } else { 0 }),
                    "createdOn": x.meta.created_on.map_or_else(|| unix(x.mtime), unix), "modifiedOn": x.meta.modified_on.map_or_else(|| unix(x.mtime), unix),
                    "createdBy": user(&x.meta.created_by), "modifiedBy": user(&x.meta.modified_by), "temporary": x.meta.temporary,
                })
            })
            .collect(),
    ))
}

// --- Print Service ---

pub fn print_printer_add(c: &Call) -> Result<Value, Fault> {
    let name = c.name("name")?.to_string();
    if !c.server.spool.add_printer(&name).map_err(|e| refused(e.to_string()))? {
        return Err(refused(format!("Printer {name} already exists.")));
    }
    c.server.refresh_services();
    Ok(Value::Null)
}

pub fn print_printer_delete(c: &Call) -> Result<Value, Fault> {
    let name = c.name("name")?.to_string();
    if !c.server.spool.delete_printer(&name).map_err(|e| refused(e.to_string()))? {
        return Err(refused(format!("No printer {name}.")));
    }
    c.server.refresh_services();
    Ok(Value::Null)
}

pub fn print_fonts(c: &Call) -> Result<Value, Fault> {
    let printer = c.name("printer")?.to_string();
    Ok(Value::Array(
        c.server.spool.fonts(&printer).into_iter().map(|(n, f)| json!({"name": n, "bytes": std::fs::metadata(f).map_or(0, |m| m.len())})).collect(),
    ))
}

/// print.font.install {printer, name, data}: data is the font master, base64.
pub fn print_font_install(c: &Call) -> Result<Value, Fault> {
    let printer = c.name("printer")?.to_string();
    if c.server.spool.printer(&printer).map_err(|e| refused(e.to_string()))?.is_none() {
        return Err(refused(format!("No printer {printer}.")));
    }
    let data = payload(c, "data")?;
    let name = c.server.spool.install_font(&printer, c.text("name")?, &data).map_err(refused)?;
    Ok(json!({"name": name}))
}

/// print.document.pdf {id}: a printed document's PDF, base64.
pub fn print_document_pdf(c: &Call) -> Result<Value, Fault> {
    let id = c.number("id")?.and_then(|i| i64::try_from(i).ok()).ok_or_else(|| bad("\"id\" (a document number) is required"))?;
    let d = c.server.spool.document(id).map_err(|e| refused(e.to_string()))?.ok_or_else(|| refused(format!("No document {id}.")))?;
    let f = c.server.spool.history_file(&d);
    let data = std::fs::read(&f).map_err(|_| refused(format!("Document {id} has no printed copy.")))?;
    if data.len() > MAX_PAYLOAD {
        return Err(refused(format!("The PDF is over {MAX_PAYLOAD} bytes.")));
    }
    Ok(json!({"id": id, "name": d.name, "pdf": base64(&data)}))
}

// --- Mail Service ---

/// mail.messages {mailbox}: each message's envelope, no contents.
pub fn mail_messages(c: &Call) -> Result<Value, Fault> {
    let mailbox = c.name("mailbox")?.to_string();
    if !c.server.mail.has_mailbox(&mailbox) {
        return Err(refused(format!("No mailbox {mailbox}.")));
    }
    let v = c.server.mail.deliveries(&mailbox).map_err(|e| refused(e.to_string()))?;
    Ok(Value::Array(
        v.iter()
            .map(|d| {
                let size: u64 = d.message.parts.iter().map(|p| u64::from(p.1)).sum();
                json!({"index": d.index, "id": d.message.id, "posted": d.message.posted, "originator": d.message.originator, "contentsType": d.message.contents_type, "bytes": size, "known": d.known, "userStatus": d.user_status})
            })
            .collect(),
    ))
}

// --- Boot Service ---

/// The mapping `v` describes ({hardware, type, number, file}): a File
/// Service path such as `[Volume]<Drawer>File` and its boot file number.
fn boot_mapping(v: &Value) -> Result<crate::boot_service::Entry, Fault> {
    let text = |k: &str| v[k].as_str().map(str::trim).ok_or_else(|| bad(format!("\"{k}\" (a string) is required")));
    let file = text("file")?;
    if !file.starts_with('[') {
        return Err(bad("The boot file must be a file of the File Service, such as [Volume]<Drawer>File."));
    }
    let number = v["number"].as_u64().ok_or_else(|| bad("\"number\" (a number) is required"))?;
    let (entries, problems) = crate::boot_service::parse_profile(&format!("Key: {} {} {number:o} {file}", text("hardware")?, text("type")?));
    if let Some(p) = problems.into_iter().next() {
        return Err(refused(p));
    }
    // "--" starts a comment in a profile, so no file name can have it.
    entries.into_iter().next().filter(|e| e.name == file).ok_or_else(|| refused("A boot file's name cannot have -- or a line break in it."))
}

/// Map several files at once: all of them, or none if one is wrong.
pub fn boot_numbers_add(c: &Call) -> Result<Value, Fault> {
    let list = c.params["mappings"].as_array().filter(|l| !l.is_empty()).ok_or_else(|| bad("\"mappings\" (a list) is required"))?;
    let entries = list.iter().map(boot_mapping).collect::<Result<Vec<_>, _>>()?;
    for (n, e) in entries.iter().enumerate() {
        if entries.iter().skip(n + 1).any(|x| (x.xns, x.number) == (e.xns, e.number)) {
            return Err(refused(format!("Boot file number {:o}B is given to two files.", e.number)));
        }
    }
    let lines: Vec<String> = entries.iter().map(crate::boot_service::Entry::line).collect();
    c.server.boot.merge_entries(crate::boot_service::PROFILE_FILE, &lines, None).map_err(refused)?;
    c.server.reload_boot_profile();
    Ok(Value::Null)
}

/// Give one boot file a number: a profile entry, replacing any with that
/// number.
/// `replaces` {number, xns} names the entry it takes the place of when its
/// number changes, taken out only once the new one is in.
pub fn boot_number_set(c: &Call) -> Result<Value, Fault> {
    let e = boot_mapping(c.params)?;
    let profile = crate::boot_service::PROFILE_FILE;
    c.server.boot.merge_entries(profile, &[e.line()], None).map_err(refused)?;
    if let Some(old) = c.params.get("replaces").filter(|r| !r.is_null()) {
        let (Some(n), Some(xns)) = (old["number"].as_u64(), old["xns"].as_bool()) else { return Err(bad("\"replaces\" is {number, xns}")) };
        if (n, xns) != (e.number, e.xns) {
            c.server.boot.remove_entries(profile, xns, n).map_err(refused)?;
        }
    }
    c.server.reload_boot_profile();
    Ok(Value::Null)
}

pub fn boot_number_delete(c: &Call) -> Result<Value, Fault> {
    let number = c.number("number")?.ok_or_else(|| bad("\"number\" (a number) is required"))?;
    let xns = c.params.get("xns").and_then(Value::as_bool).unwrap_or(true);
    if !c.server.boot.remove_entries(crate::boot_service::PROFILE_FILE, xns, number).map_err(refused)? {
        return Err(refused(format!("No boot file number {number:o}B in the profile.")));
    }
    c.server.reload_boot_profile();
    Ok(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_round_trips_every_length_and_refuses_what_is_not_base64() {
        for n in 0..10u8 {
            let data: Vec<u8> = (0..n).map(|i| i.wrapping_mul(97)).collect();
            assert_eq!(unbase64(&base64(&data)), Some(data));
        }
        assert_eq!(base64(b"Drongo"), "RHJvbmdv");
        assert_eq!(unbase64("RHJv\nbmc="), Some(b"Drong".to_vec()));
        assert_eq!(unbase64("R*"), None);
    }
}
