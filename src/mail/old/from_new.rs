//! A MailFormat 3 message as an old client reads it (SDS 14
//! `MSFormatConversionImplB`, `C` and `D`): one serialized file, with
//! everything the old attributes have no place for written into the Note.

use super::*;
use crate::chs::Name;
use crate::mail::heading::IA5_NOTE;
use crate::mail::rname::RName;
use crate::xns::filing::serial::for_filing_4;
use crate::xns::mail::report::{self, About, Failed};

/// Note body parts an old client can show (`IsCompatibleWithOldNote`).
fn is_old_note(t: u32) -> bool {
    t == MULTINATIONAL_NOTE || t == IA5_NOTE
}

/// Body parts an old client can hold as its body (`IsCompatibleWithOldBody`).
fn is_old_body(t: u32) -> bool {
    (VP_FOLDER..=OTHER_NS_FILE).contains(&t) || t == PART_860
}

/// The old body type of a file body part whose own attributes don't say
/// (`MaybeGetOldBodyInfo`: SDS calls another NS file a document).
fn old_body_type(part: u32) -> u32 {
    match part {
        OTHER_NS_FILE => VP_DOCUMENT,
        PART_860 => FILE_860,
        _ => part,
    }
}

/// Notes SDS can't put in an old note: ISO 6937 and JP1 text
/// (`IsISO6937Note`, `IsJP1TextNote`).
pub(super) const ISO6937_NOTE: u32 = 11;
pub(super) const JP1_NOTE: u32 = 0x1b8_0001;
/// The longest note `ConvertBodyParts` builds; a note that would make it
/// longer is left out.
const NOTE_LIMIT: usize = 8000;
/// The heading attribute holding forwarded messages' headings (MailFormat 3
/// forwardedHeadings).
pub(super) const FORWARDED_HEADINGS: u32 = 20;
/// The most message IDs one attribute lists (`DescribeUniqueMessageIDList`).
const MAX_MESSAGE_IDS: u16 = 100;
/// The dashes before the first level of forwarded messages; each level in
/// is five fewer (`AppendForwardedMessagesToNote` 60, `IndentDashes`).
const FORWARD_DASHES: usize = 60;
/// The dashes after the reasons a forwarded report gives.
const PROBLEM_DASHES: usize = 20;

/// Heading attributes that become lines of the Note.
mod line {
    pub const OBSOLETES: u32 = 8;
    pub const CROSS_REFERENCES: u32 = 9;
    pub const EXPIRY_DATE: u32 = 11;
    pub const REPLY_BY: u32 = 12;
    pub const IMPORTANCE: u32 = 14;
    pub const SENSITIVITY: u32 = 15;
    pub const REPLY_REQUEST: u32 = 18;
}

/// The Mail Service's own words (`MSMessageKeys`), from the message file of
/// Services 11.2, whose keys the SDS code uses.
pub(super) mod words {
    pub const OUT_OF_DATE: &str = "This group is out of date";
    pub const INVALID_RECIPIENTS: &str = "Invalid Recipients";
    pub const DELIVERY_REPORT: &str = "Delivery Report";
    pub const BAD_MEMBERS: &str = "Bad Member Notification to Group Owners";
    pub const TOO_COMPLEX: &str = "NOTE: Additional parts of this message are available only via the new Mailing Protocols";
    pub const SENDER: &str = "Sender: ";
    pub const DATE: &str = "Date: ";
    pub const SUBJECT: &str = "Subject: ";
    pub const FROM: &str = "From: ";
    pub const TO: &str = "To: ";
    pub const CC: &str = "cc: ";
    pub const IN_REPLY_TO: &str = "In-Reply-to: ";
    pub const REPLY_TO: &str = "Reply-to: ";
    pub const NAME_SEPARATOR: &str = ", ";
    pub const RETURNED_MAIL: &str = "Returned Mail";
    pub const A_MAIL_SERVICE: &str = " (an XNS Mail Service)";
    pub const NOT_DELIVERED: &str = "Could not deliver to the following recipients because ";
    pub const EXPIRES: &str = "Expires: ";
    pub const REPLY_BY: &str = "Reply-by: ";
    pub const PLEASE_REPLY: &str = "Please-reply: ";
    pub const IMPORTANCE: &str = "Importance: ";
    pub const SENSITIVITY: &str = "Sensitivity: ";
    pub const OBSOLETES: &str = "Obsoletes: ";
    pub const CROSS_REFERENCES: &str = "Cross-References: ";
    /// What stands for a name that is not there.
    pub const NO_NAME: &str = "...:...:...";

    /// Why a recipient has no message, for an old reason
    /// (`AppendProblemDescription`).
    pub fn problem(old_reason: u16) -> &'static str {
        match old_reason {
            0 => "no such recipient name is registered in the Clearinghouse (code = noSuchRecipient)",
            2 => "the recipient name has an invalid format (code = illegalName)",
            3 => "a necessary Mail Service is not accepting mail (code = refused)",
            4 => "could not contact the necessary Clearinghouse to expand a distribution list (code = noAccessToDL)",
            5 => "message could not be delivered within a reasonable amount of time (code = timeout)",
            _ => "of some unknown problem (unexpected error code)",
        }
    }

    /// Why a group's member gets no mail (`GetBadGroupText`).
    pub fn bad_member(reason: u16) -> &'static str {
        match reason {
            0 => "Name unknown",
            1 => "No Mailbox",
            2 => "Illegal Name",
            _ => "Unexpected problem",
        }
    }
}

/// A message to be converted.
pub struct NewMessage<'a> {
    pub parts: &'a [(u32, Vec<u8>)],
    /// Who posted it.
    pub originator: &'a str,
    /// A report's envelope item.
    pub report: Option<&'a [u8]>,
    /// The owners of a distribution list, whom a report on it is for.
    pub owners: &'a dyn Fn(&Name) -> Vec<Name>,
}

/// A heading body part's attributes.
fn heading_attributes_of(b: &[u8]) -> Vec<Attribute> {
    let mut r = Reader::new(b);
    let n = r.word().map_or(0, usize::from).min(MAX_ATTRIBUTES);
    let mut a = Vec::new();
    for _ in 0..n {
        let (Ok(kind), Ok(v)) = (r.long(), r.words()) else { break };
        a.push((kind, v.iter().flat_map(|w| w.to_be_bytes()).collect()));
    }
    a
}

/// Names as an old client is given them, a missing domain or organization
/// taken from the sender's (`ConvertRNameToXNameList`), as many as an old
/// list holds.
fn old_names(names: &[RName], sender: Option<&str>) -> Vec<String> {
    let sender = sender.map(|s| Name::parse(s, &Name::default())).unwrap_or_default();
    names.iter().take(MAX_NAMES).map(|n| Name::parse(&n.to_name().to_string(), &sender).to_string()).collect()
}

/// An IPMessageID.
struct MessageId {
    /// None when it gives no originator, which it needn't.
    originator: Option<RName>,
    unique: String,
}

impl MessageId {
    fn read(r: &mut Reader) -> Result<MessageId, Malformed> {
        let who = RName::read(r)?;
        Ok(MessageId { originator: (who != RName::Xns(Name::default())).then_some(who), unique: r.string()? })
    }

    /// `AppendMessageID`.
    fn text(&self, show: impl Fn(&RName) -> String) -> String {
        match &self.originator {
            Some(who) => format!("{}'s message <{}>", show(who), self.unique),
            None => self.unique.clone(),
        }
    }
}

/// The lines for what a new heading says and an old one can't
/// (`ExpandNewHeaderParts`).
fn new_header_lines(heading: &[Attribute]) -> String {
    let mut lines = String::new();
    let mut line = |label: &str, text: &str| {
        lines.push_str(label);
        lines.push_str(text);
        lines.push('\r');
    };
    for (kind, v) in heading {
        let mut r = Reader::new(v);
        match *kind {
            new::IN_REPLY_TO => {
                if let Ok(id @ MessageId { originator: Some(RName::Gateway(_)), .. }) = MessageId::read(&mut r) {
                    line(words::IN_REPLY_TO, &id.text(RName::to_string));
                }
            }
            new::AUTHORIZING_USERS | new::PRIMARY_RECIPIENTS | new::COPY_RECIPIENTS | new::REPLY_TO_USERS => {
                let gateway: Vec<String> = RName::read_list(v).iter().filter(|n| matches!(n, RName::Gateway(_))).map(RName::to_string).collect();
                if !gateway.is_empty() {
                    let label = match *kind {
                        new::AUTHORIZING_USERS => words::FROM,
                        new::PRIMARY_RECIPIENTS => words::TO,
                        new::COPY_RECIPIENTS => words::CC,
                        _ => words::REPLY_TO,
                    };
                    line(label, &gateway.join(words::NAME_SEPARATOR));
                }
            }
            line::OBSOLETES | line::CROSS_REFERENCES => {
                let ids: Vec<String> = r.count(MAX_MESSAGE_IDS).and_then(|n| (0..n).map(|_| Ok(MessageId::read(&mut r)?.text(RName::to_string))).collect()).unwrap_or_default();
                if !ids.is_empty() {
                    line(if *kind == line::OBSOLETES { words::OBSOLETES } else { words::CROSS_REFERENCES }, &ids.join(words::NAME_SEPARATOR));
                }
            }
            line::EXPIRY_DATE | line::REPLY_BY => {
                if let Ok(t) = r.long() {
                    line(if *kind == line::EXPIRY_DATE { words::EXPIRES } else { words::REPLY_BY }, &date(t));
                }
            }
            line::IMPORTANCE => match r.word() {
                Ok(0) => line(words::IMPORTANCE, "low"),
                Ok(2) => line(words::IMPORTANCE, "high"),
                _ => {}
            },
            line::SENSITIVITY => match r.word() {
                Ok(0) => line(words::SENSITIVITY, "personal"),
                Ok(1) => line(words::SENSITIVITY, "private"),
                Ok(2) => line(words::SENSITIVITY, "company confidential"),
                _ => {}
            },
            line::REPLY_REQUEST => {
                let names: Vec<String> = RName::read_list(v).iter().map(RName::to_string).collect();
                if !names.is_empty() {
                    line(words::PLEASE_REPLY, &names.join(words::NAME_SEPARATOR));
                }
            }
            _ => {}
        }
    }
    lines
}

fn date(xerox: u32) -> String {
    crate::exec::format::local_date(i64::from(xerox) - crate::xns::filing::tree::XEROX_EPOCH)
}

/// What a heading says in an old client's terms (`NewToOldAttributes`):
/// without authorizing users a message is from its sender, and one without
/// a subject is "Undeliverable Mail", as a report's contents are.
fn old_heading(heading: &[Attribute], sender: Option<&str>) -> OldHeading {
    let mut h = OldHeading { body_type: EMPTY_BODY, ..OldHeading::default() };
    for (kind, v) in heading {
        let names = || old_names(&RName::read_list(v), sender);
        match *kind {
            new::AUTHORIZING_USERS => h.from = names(),
            new::PRIMARY_RECIPIENTS => h.to = names(),
            new::COPY_RECIPIENTS => h.cc = names(),
            new::REPLY_TO_USERS => h.reply_to = names(),
            new::SUBJECT => h.subject = Reader::new(v).string().unwrap_or_default(),
            new::IN_REPLY_TO => h.in_reply_to = MessageId::read(&mut Reader::new(v)).map(|id| id.text(|n| n.to_name().to_string())).unwrap_or_default(),
            _ => {}
        }
    }
    if h.from.is_empty() {
        h.from.extend(sender.map(str::to_string));
    }
    if h.subject.is_empty() {
        h.subject = UNDELIVERABLE.to_string();
    }
    h
}

/// One forwarded message (MailFormat 3 ForwardedMessageInfo): its
/// envelope's originator, posting time and report, its heading, the body
/// parts that are its own, and the forwarded message it was forwarded in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Forwarded {
    originator: Option<String>,
    posted: Option<u32>,
    report: Option<Vec<u8>>,
    heading: Vec<Attribute>,
    parts: Vec<usize>,
    parent: Option<usize>,
}

/// What an envelope says of a message forwarded, or of the one a report is
/// about.
fn envelope(r: &mut Reader) -> Result<Forwarded, Malformed> {
    let mut f = Forwarded::default();
    for _ in 0..r.word()?.min(100) {
        let (kind, v) = (r.long()?, r.words()?);
        let v: Vec<u8> = v.iter().flat_map(|w| w.to_be_bytes()).collect();
        let mut vr = Reader::new(&v);
        match kind {
            // postmark: [postedAt RName, time]
            0 => {
                if RName::read(&mut vr).is_ok() {
                    f.posted = vr.long().ok();
                }
            }
            // originator
            5 => f.originator = RName::read(&mut vr).ok().map(|n| n.to_name().to_string()),
            report::ITEM => f.report = Some(v),
            _ => {}
        }
    }
    Ok(f)
}

fn read_envelope(v: &[u8]) -> Forwarded {
    envelope(&mut Reader::new(v)).unwrap_or_default()
}

/// The most messages one message forwards (`InputForwardedHeadings`).
const MAX_FORWARDED: usize = 500;

fn read_forwarded(v: &[u8]) -> Vec<Forwarded> {
    let mut r = Reader::new(v);
    let n = r.word().map_or(0, usize::from).min(MAX_FORWARDED);
    let mut out = Vec::new();
    for _ in 0..n {
        let Some(f) = (|| -> Result<Forwarded, Malformed> {
            let mut f = envelope(&mut r)?;
            for _ in 0..r.word()?.min(150) {
                let (kind, v) = (r.long()?, r.words()?);
                f.heading.push((kind, v.iter().flat_map(|w| w.to_be_bytes()).collect()));
            }
            for _ in 0..r.word()?.min(500) {
                f.parts.push(usize::from(r.word()?));
            }
            f.parent = match r.word()? {
                0 => None,
                1 => Some(usize::from(r.word()?)),
                _ => return Err(Malformed),
            };
            Ok(f)
        })()
        .ok() else {
            break;
        };
        out.push(f);
    }
    out
}

/// Whether body part `i` is a forwarded message's own (`IsForwardedBodyPart`,
/// nested headings included).
fn is_forwarded_part(i: usize, heading: &[Attribute], depth: usize) -> bool {
    depth < MAX_DEPTH
        && heading.iter().filter(|a| a.0 == FORWARDED_HEADINGS).any(|a| {
            read_forwarded(&a.1).iter().any(|f| f.parts.contains(&i) || is_forwarded_part(i, &f.heading, depth + 1))
        })
}

/// A name as `FormatForwardedHeader` shows it: object, then domain and
/// organization each after a colon, leaving out any that is empty or,
/// when the forwarded message's sender is known, the same as the
/// sender's (`UnqualifyNameList`: domain and organization are compared
/// on their own).
fn shown_name(n: &str, sender: Option<&str>) -> String {
    let mut p = n.splitn(3, ':');
    let (o, mut d, mut g) = (p.next().unwrap_or(""), p.next().unwrap_or(""), p.next().unwrap_or(""));
    if let Some(s) = sender {
        let mut q = s.splitn(3, ':');
        let (_, sd, sg) = (q.next(), q.next().unwrap_or(""), q.next().unwrap_or(""));
        if crate::xns::xchar::equivalent(d, sd) {
            d = "";
        }
        if crate::xns::xchar::equivalent(g, sg) {
            g = "";
        }
    }
    let mut s = o.to_string();
    for part in [d, g] {
        if !part.is_empty() {
            s.push(':');
            s.push_str(part);
        }
    }
    s
}

/// The recipients a report names, by reason (`GetProblemInfo`).
fn problem_text(failed: &[Failed]) -> String {
    let mut by_reason: std::collections::BTreeMap<u16, Vec<String>> = std::collections::BTreeMap::new();
    for f in failed {
        by_reason.entry(report::old_reason(f.reason)).or_default().push(f.who.to_name().to_string());
    }
    let text: String = by_reason.iter().map(|(why, who)| format!("{}{}: {}", words::NOT_DELIVERED, words::problem(*why), who.join(words::NAME_SEPARATOR))).collect();
    text + "."
}

/// Who sent a forwarded message, and when.
fn sent(note: &mut String, who: &str, at: Option<u32>) {
    note.push_str(&format!("{}{}\r{}{}", words::SENDER, shown_name(who, None), words::DATE, at.map(date).unwrap_or_default()));
}

/// A forwarded message's heading as text (`FormatForwardedHeader`): its
/// sender and posting time; for a report, whom the message it is about did
/// not reach, and that message's sender and time, and so on when it was a
/// report itself (`GetProblemInfoList`); a blank line; then
/// subject, from, to, cc, in-reply-to and reply-to, each on its line when
/// present, and a blank line.
fn forwarded_header(f: &Forwarded, note: &mut String) {
    let mut sender = f.originator.clone();
    if let Some(o) = &sender {
        sent(note, o, f.posted);
    }
    let mut about = f.report.clone();
    while let Some(report) = about.take() {
        let Some(r) = report::Report::read(&report) else { break };
        let failed = r.failed();
        if failed.is_empty() {
            break;
        }
        let original = read_envelope(r.original);
        let service = sender.as_deref().and_then(|s| s.split(':').next()).unwrap_or_default();
        let author = original.originator.unwrap_or_default();
        note.push_str(&format!("\r{}{}\r{}{service}{}", words::SUBJECT, words::RETURNED_MAIL, words::FROM, words::A_MAIL_SERVICE));
        note.push_str(&format!("\r{}{}\r\r{}\r\r{}\r", words::TO, shown_name(&author, None), problem_text(&failed), "-".repeat(PROBLEM_DASHES)));
        sent(note, &author, original.posted);
        sender = Some(author);
        about = original.report;
    }
    note.push('\r');
    note.push_str(&new_header_lines(&f.heading));
    note.push('\r');
    let h = old_heading(&f.heading, f.originator.as_deref());
    let shown = |names: &[String]| names.iter().map(|n| shown_name(n, sender.as_deref())).collect::<Vec<_>>().join(words::NAME_SEPARATOR);
    let lines = [
        (words::SUBJECT, h.subject),
        (words::FROM, shown(&h.from)),
        (words::TO, shown(&h.to)),
        (words::CC, shown(&h.cc)),
        (words::IN_REPLY_TO, h.in_reply_to),
        (words::REPLY_TO, shown(&h.reply_to)),
    ];
    for (label, text) in lines.iter().filter(|(_, text)| !text.is_empty()) {
        note.push_str(label);
        note.push_str(text);
        note.push('\r');
    }
    note.push('\r');
}

/// A line of dashes on its own line (`AppendDashes`).
fn dashes(note: &mut String, n: usize) {
    note.push('\r');
    note.push_str(&"-".repeat(n));
    note.push('\r');
}

/// The forwarded messages a heading names, each with its heading and its
/// own notes, nested ones five dashes in (`AppendForwardedMessages`).
fn forwarded_messages(heading: &[Attribute], parts: &[(u32, Vec<u8>)], indent: usize, note: &mut String, depth: usize) {
    if depth >= MAX_DEPTH {
        return;
    }
    for (_, v) in heading.iter().filter(|a| a.0 == FORWARDED_HEADINGS) {
        let list = read_forwarded(v);
        let mut i = 0;
        while i < list.len() {
            i = forwarded_group(&list, i, &[None], indent, parts, note, depth);
        }
    }
}

/// `ProcessForwardedHeadings`: the messages from `i` on that were
/// forwarded in the last of `within`, each followed by those forwarded in
/// it; it stops at the first that was forwarded in another of `within` and
/// answers where it stopped.  A message whose parent is none of these is
/// shown here, as is one too deep to indent; SDS loses both, and also one
/// that comes after another level's messages.
fn forwarded_group(list: &[Forwarded], mut i: usize, within: &[Option<usize>], indent: usize, parts: &[(u32, Vec<u8>)], note: &mut String, depth: usize) -> usize {
    while i < list.len() {
        let f = &list[i];
        if within.last() != Some(&f.parent) {
            if within.contains(&f.parent) {
                return i;
            }
            if f.parent.is_some_and(|p| p + 1 == i) && indent > 5 && depth < MAX_DEPTH {
                i = forwarded_group(list, i, &[within, &[f.parent]].concat(), indent - 5, parts, note, depth + 1);
                continue;
            }
        }
        note.push('\r');
        dashes(note, indent);
        forwarded_header(f, note);
        for &j in &f.parts {
            if let Some((t, b)) = parts.get(j) {
                if is_old_note(*t) {
                    note.push_str(&crate::mail::format::note_text(b));
                }
            }
        }
        if indent > 5 {
            forwarded_messages(&f.heading, parts, indent - 5, note, depth + 1);
        }
        i += 1;
    }
    i
}

/// The subject an old client is shown for a message that has none
/// (SDS 14 `MSFormatConversionImplB`, a literal, not a message file text).
pub const UNDELIVERABLE: &str = "Undeliverable Mail";

/// What an old message can't hold: `ConvertBodyParts` says so once for each
/// of these.
#[derive(Clone, Copy, Debug, Default)]
struct LeftOut {
    /// A second body, a part or attribute of another kind, or a report's
    /// news an old envelope has no place for.
    part: bool,
    iso6937: bool,
    jp1: bool,
    long_note: bool,
}

impl LeftOut {
    fn causes(self) -> usize {
        [self.part, self.iso6937, self.jp1, self.long_note].into_iter().filter(|c| *c).count()
    }
}

/// `IsFullyCompatibleWithOldEnvelope`: an old report only says whom the
/// message did not reach.
fn fits_old_envelope(report: Option<&report::Report>) -> bool {
    report.is_none_or(|r| !r.undelivered() && !matches!(r.about(), Ok(About::Recipients { delivered: 1.., .. })))
}

/// Whether the only part is a heading for forwarded messages that are not
/// there, as the heading of a message returned without its contents is
/// (`AR11683`).
fn is_bare_forwarding(parts: &[(u32, Vec<u8>)]) -> bool {
    matches!(parts, [(HEADING_PART, b)] if heading_attributes_of(b).iter().filter(|a| a.0 == FORWARDED_HEADINGS).any(|a| read_forwarded(&a.1).iter().any(|f| !f.parts.is_empty())))
}

/// The heading and Note of a report that brings no contents
/// (`MakeOldReportAttributes`): one on a list goes from the Mail Service to
/// the list's owners and names the bad members (`GetBadGroupText`); one on
/// a message is from the message's sender, its TransportProblem telling the
/// rest.
fn report_heading(m: &NewMessage, r: &report::Report) -> OldHeading {
    let mut h = OldHeading { body_type: EMPTY_BODY, from: vec![m.originator.to_string()], ..OldHeading::default() };
    match r.about() {
        Ok(About::List { name, members }) => {
            h.subject = words::BAD_MEMBERS.to_string();
            h.to = (m.owners)(&name.to_name()).iter().map(Name::to_string).collect();
            if h.to.is_empty() {
                h.to.push(words::NO_NAME.to_string());
            }
            if !members.is_empty() {
                h.note = format!("{}: {name}        {}: ", words::OUT_OF_DATE, words::INVALID_RECIPIENTS);
            }
            for f in &members {
                let who = if f.who == RName::Xns(Name::default()) { words::NO_NAME.to_string() } else { f.who.to_string() };
                h.note.push_str(&format!("({who} - {}) ", words::bad_member(f.reason)));
            }
        }
        Ok(About::Recipients { .. }) | Err(Malformed) => {
            h.subject = words::DELIVERY_REPORT.to_string();
            if let Some(o) = read_envelope(r.original).originator {
                h.from = vec![o];
            }
        }
    }
    h
}

/// What a new message says in old terms: its old heading and body file
/// (`ConvertMailFormat`, `ConvertBodyParts`).  The Note starts with what
/// the new heading says and an old one can't, then holds every note that is
/// not a forwarded message's own, a blank line between two, within 8000
/// characters; the first file an old client can hold is the body.  The
/// forwarded messages' headings and notes follow
/// (`AppendForwardedMessagesToNote`), and last a line for each cause of
/// something being left out (`PrependTooComplexMessage`, which in spite of
/// its name appends).
fn old_message(m: &NewMessage) -> (OldHeading, Option<Tree>, LeftOut) {
    let report = m.report.and_then(report::Report::read);
    let mut left_out = LeftOut { part: !fits_old_envelope(report.as_ref()), ..LeftOut::default() };
    let parts = if is_bare_forwarding(m.parts) { &[] } else { m.parts };
    let heading = match parts.first() {
        Some((HEADING_PART, b)) => heading_attributes_of(b),
        _ => Vec::new(),
    };
    let mut h = match &report {
        Some(r) if parts.is_empty() => report_heading(m, r),
        _ => old_heading(&heading, Some(m.originator)),
    };
    let mut body: Option<Tree> = None;
    let mut note = std::mem::take(&mut h.note);
    note.push_str(&new_header_lines(&heading));
    if !heading.is_empty() && !note.is_empty() {
        note.push('\r');
    }
    let mut have_note = false;
    for (i, (t, b)) in parts.iter().enumerate().skip(1) {
        match *t {
            t if is_old_note(t) => {
                if is_forwarded_part(i, &heading, 0) {
                    continue;
                }
                if have_note {
                    note.push_str("\r\r");
                }
                have_note = true;
                if note.len() + b.len() > NOTE_LIMIT {
                    left_out.long_note = true;
                } else {
                    note.push_str(&crate::mail::format::note_text(b));
                }
            }
            // A Filing 4 client reads a file only in its own form: Star
            // deletes any other as a "Bad Mail File".
            t if is_old_body(t) => match (&body, for_filing_4(b).as_deref().map(read_file)) {
                (None, Some(Ok(tree))) => {
                    h.body_type = old_body_type(t);
                    h.body_size = b.len() as u32;
                    body = Some(tree);
                }
                _ => left_out.part = true,
            },
            // After a body it is one more part that doesn't fit
            // (`MaybeGetOldBodyInfo`).
            ISO6937_NOTE => {
                left_out.iso6937 = true;
                left_out.part |= body.is_some();
            }
            JP1_NOTE => (left_out.jp1, left_out.part) = (true, true),
            _ => left_out.part = true,
        }
    }
    for (kind, v) in &heading {
        match *kind {
            new::OLD_BODY_TYPE => h.body_type = Reader::new(v).long().unwrap_or(0),
            // MailFormat's interpreted attributes and old ones riding as
            // type + 100 have a place.
            1..=FORWARDED_HEADINGS | 100..200 => {}
            _ => left_out.part = true,
        }
    }
    if heading.iter().any(|a| a.0 == FORWARDED_HEADINGS) {
        forwarded_messages(&heading, parts, FORWARD_DASHES, &mut note, 0);
        dashes(&mut note, FORWARD_DASHES);
    }
    for _ in 0..left_out.causes() {
        note.push_str(&format!("[{}].\r\r", words::TOO_COMPLEX));
    }
    h.note = note;
    (h, body, left_out)
}

/// A heading's old attributes, those it has, in the order SDS writes them
/// (`AttributesToAttributeList`).
fn attributes_of(h: &OldHeading) -> Vec<Attribute> {
    let mut a = Vec::new();
    for (kind, names) in [(attr::REPLY_TO, &h.reply_to), (attr::CC, &h.cc), (attr::FROM, &h.from), (attr::TO, &h.to)] {
        if !names.is_empty() {
            a.push((kind, name_list(names)));
        }
    }
    for (kind, text) in [(attr::IN_REPLY_TO, &h.in_reply_to), (attr::NOTE, &h.note), (attr::SUBJECT, &h.subject)] {
        if !text.is_empty() {
            a.push((kind, string(text)));
        }
    }
    a.push((attr::BODY_SIZE, long(h.body_size)));
    a.push((attr::BODY_TYPE, long(h.body_type)));
    a
}

/// A message in an old client's form.
pub struct OldForm {
    /// The serialized file.
    pub file: Vec<u8>,
    /// The mail attributes Inbasket 1's List may ask for.
    pub attributes: Vec<Attribute>,
    /// Whether the message is all there: false when a part, an attribute or
    /// a report's news is left out (`MSFormatConversion`'s signal, which
    /// notes in a character set or of a length that don't fit don't raise).
    pub whole: bool,
}

/// A MailFormat 3 message as an old client reads it.  The heading's
/// attributes take the place of the body file's of the same type, but the file's own
/// size and type stay (`MergeMailingAndFilingAttributes`).
pub fn to_old(m: &NewMessage) -> OldForm {
    let (h, body, left_out) = old_message(m);
    let mut body = body.unwrap_or_default();
    let own = attributes_of(&h);
    let mut attributes = own.clone();
    for (kind, value) in std::mem::take(&mut body.attributes) {
        match attributes.iter_mut().find(|a| a.0 == kind) {
            Some(a) if kind == attr::BODY_SIZE || kind == attr::BODY_TYPE => a.1 = value,
            Some(_) => {}
            None => attributes.push((kind, value)),
        }
    }
    body.attributes = attributes;
    OldForm { file: write_file(&body), attributes: own, whole: !left_out.part }
}
