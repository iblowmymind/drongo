//! The forms Xerox's servers have for their commands (read from an SDS 14
//! server; docs/COVERAGE.md), and which of the Executive's prompts each
//! item answers.

use super::super::term::{Answer, Question};
use super::super::{format, Command, Session};
use super::{about::about, needs};
use crate::catalog::Service;
use crate::chs::workstation::Workaround;
use crate::time::ClockOffset;
use crate::chs::{item_string, property, Name};
use crate::mail::backup::Automatic;
use crate::mail::registration::servers_of;
use crate::xns::salient::{Filled, Item, Kind, Value};

/// An item, and the prompts it answers.
struct Field {
    item: Item,
    /// The prompts, without their punctuation.  For an item with several
    /// choices, the question each choice answers.
    to: Vec<&'static str>,
    /// Only the first part of the name is answered: the command takes its
    /// domain as the default one.
    object: bool,
}

/// What is wrong with what was filled in, that the items can't tell.
type Check = fn(&Session, &[Filled]) -> Option<(u32, String)>;

/// Works out the items that follow those filled in so far.
type More = fn(&Session, &[Filled], Form) -> Form;

/// A command's form.
#[derive(Default)]
pub struct Form {
    fields: Vec<Field>,
    /// The items that don't depend on others.
    first: usize,
    more: Option<More>,
    /// Whether `more` has been worked out.
    opened: bool,
    /// The question `[Start]` asks first; empty for none.
    pub confirm: &'static str,
    /// Prompts the form doesn't ask, and their answers.
    fixed: Vec<(&'static str, &'static str)>,
    check: Option<Check>,
    /// The item that chooses the command among several.
    kind: Option<u32>,
    /// A command run after it, answered from the same form, and the item
    /// whose box asks for it.
    after: Option<(&'static str, u32)>,
}

impl Form {
    fn add(mut self, label: &str, kind: Kind, to: &[&'static str]) -> Form {
        let id = self.fields.len() as u32;
        self.fields.push(Field { item: Item { id, label: label.into(), special: false, kind }, to: to.to_vec(), object: false });
        self
    }

    fn confirm(self, confirm: &'static str) -> Form {
        Form { confirm, ..self }
    }

    /// The box in the last item has `command` run too.
    fn after(self, command: &'static str) -> Form {
        let item = self.fields.last().map_or(0, |f| f.item.id);
        Form { after: Some((command, item)), ..self }
    }

    fn check(self, check: Check) -> Form {
        Form { check: Some(check), ..self }
    }

    /// Which of its commands the form chooses.
    pub fn picked(&self, filled: &[Filled]) -> usize {
        filled.iter().find_map(|f| match f.value {
            Value::Choice(Some(n)) if Some(f.id) == self.kind => Some(n),
            _ => None,
        }).unwrap_or(0)
    }

    /// The command to run after it.
    pub fn next(&self, filled: &[Filled]) -> Option<&'static str> {
        self.after.filter(|(_, id)| boxed(filled, *id)).map(|(c, _)| c)
    }

    fn fixed(mut self, prompt: &'static str, answer: &'static str) -> Form {
        self.fixed.push((prompt, answer));
        self
    }

    /// The item before this decides what follows.
    fn then(mut self, more: More) -> Form {
        if let Some(f) = self.fields.last_mut() {
            f.item.special = true;
        }
        self.first = self.fields.len();
        self.more = Some(more);
        self
    }

    /// The first items: all of them when what the rest depend on has an
    /// answer already.
    pub fn open(&mut self, s: &Session) -> Vec<Item> {
        if self.more.is_none() {
            return self.items(0);
        }
        let answered: Vec<Filled> = self.fields.iter().filter(|f| f.item.special).filter_map(|f| Some(Filled { id: f.item.id, value: preset(&f.item.kind)? })).collect();
        if !answered.is_empty() {
            self.more(s, answered);
        }
        self.items(0)
    }

    /// The items that follow, given `filled`.
    pub fn more(&mut self, s: &Session, filled: Vec<Filled>) -> Vec<Item> {
        let Some(more) = self.more else { return Vec::new() };
        self.fields.truncate(self.first);
        let grown = more(s, &filled, std::mem::take(self));
        *self = Form { opened: true, ..grown };
        self.items(self.first)
    }

    fn items(&self, from: usize) -> Vec<Item> {
        self.fields[from..].iter().map(|f| f.item.clone()).collect()
    }

    /// Whether there are no more items to come.
    pub fn whole(&self) -> bool {
        self.more.is_none() || self.opened
    }

    /// The prompts its items answer.
    #[cfg(test)]
    pub fn prompts(&self) -> Vec<&'static str> {
        self.fields.iter().flat_map(|f| f.to.clone()).collect()
    }

    /// The domain the command is to take as the default one.
    pub fn within(&self, filled: &[Filled]) -> Option<Name> {
        let id = self.fields.iter().find(|f| f.object)?.item.id;
        filled.iter().find_map(|f| match &f.value {
            Value::Name(n) if f.id == id => Some(Name { object: String::new(), ..n.clone() }),
            _ => None,
        })
    }

    /// The first item filled in wrong, and why.
    pub fn wrong(&self, s: &Session, filled: &[Filled]) -> Option<(u32, String)> {
        let mut last_hidden: Option<&str> = None;
        let item = self.fields.iter().find_map(|f| {
            let value = &filled.iter().find(|v| v.id == f.item.id)?.value;
            let why = match (&f.item.kind, value) {
                (Kind::Text { min, max, hidden, .. }, Value::Text(t)) => {
                    let n = t.chars().count() as u32;
                    // A password typed again answers no prompt.
                    let differs = *hidden && f.to.is_empty() && last_hidden != Some(t);
                    if *hidden {
                        last_hidden = Some(t);
                    }
                    if n < *min || n > *max {
                        Some(format!("Please enter {min} to {max} characters."))
                    } else {
                        differs.then(|| "The passwords are not the same.  Please re-enter.".to_string())
                    }
                }
                (Kind::Integer { min, max, .. }, Value::Integer(n)) => (!(min..=max).contains(&n)).then(|| format!("Please enter a number from {min} to {max}.")),
                (Kind::Network { .. }, Value::Network(0)) if !no_host(filled) => Some("Please enter the network number.".to_string()),
                (Kind::Name { may_be_empty: false, .. }, Value::Name(n)) => n.object.trim().is_empty().then(|| "Please enter a name.".to_string()),
                (Kind::Choice { .. }, Value::Choice(None)) | (Kind::YesNo { .. }, Value::YesNo(None)) => Some("Please select a choice.".to_string()),
                _ => None,
            };
            why.map(|w| (f.item.id, w))
        });
        item.or_else(|| self.check.and_then(|c| c(s, filled)))
    }

    /// The answer the form has for a question.  A prompt asked again takes
    /// the next item that answers it.  When there is no other, the answer
    /// was refused, and what the command said of it is all there is to
    /// say, so there is none.  `given` are the prompts asked already.
    pub fn answer(&self, q: Question, filled: &[Filled], given: &mut Vec<String>) -> Option<Answer> {
        let (Question::Text { prompt, .. } | Question::YesNo { question: prompt, .. } | Question::One { title: prompt, .. } | Question::Many { title: prompt, .. }) = q;
        let prompt = plain(prompt);
        let nth = given.iter().filter(|g| *g == prompt).count();
        given.push(prompt.to_string());
        let text = || self.fixed.iter().find(|(p, _)| *p == prompt).map(|(_, a)| (*a).to_string()).or_else(|| self.text(prompt, nth, filled));
        if let Question::YesNo { default, .. } = q {
            let yes = text().map(|t| !t.is_empty() && t != NO);
            return Some(Answer::YesNo(yes.or(default).unwrap_or(!prompt.contains("nother"))));
        }
        if nth > 0 && self.fields.iter().flat_map(|f| &f.to).filter(|p| **p == prompt).count() <= nth {
            return None;
        }
        match q {
            Question::Text { default, .. } => Some(Answer::Text(text().unwrap_or_else(|| default.into()))),
            Question::One { items, default, .. } => Some(Answer::One(text().and_then(|t| items.iter().position(|i| *i == t)).or(default))),
            Question::Many { items, .. } => Some(Answer::Many(text().and_then(|t| items.iter().position(|i| *i == t)).into_iter().collect())),
            Question::YesNo { .. } => None,
        }
    }

    /// What was filled in for `prompt`, as it would be typed: in the item
    /// that answers it the `nth` time.
    fn text(&self, prompt: &str, nth: usize, filled: &[Filled]) -> Option<String> {
        let slots = self.fields.iter().flat_map(|f| f.to.iter().enumerate().map(move |(n, p)| (f, n, *p)));
        let (f, part, _) = slots.filter(|(_, _, p)| *p == prompt).nth(nth)?;
        let value = &filled.iter().find(|v| v.id == f.item.id)?.value;
        let yes = |b: bool| if b { YES } else { NO }.to_string();
        Some(match value {
            Value::Text(t) => t.clone(),
            Value::Integer(n) => n.to_string(),
            Value::Name(n) if f.object => n.object.clone(),
            Value::Name(n) if n.object.is_empty() => String::new(),
            Value::Name(n) => n.to_string(),
            Value::Network(0) if no_host(filled) => String::new(),
            Value::Network(n) => format::number(u64::from(*n)),
            Value::Host(h) if *h == [0; 6] => String::new(),
            Value::Host(h) => format::processor(*h),
            Value::YesNo(b) => yes((*b)?),
            Value::Choices(on) => yes(on.get(part).copied().unwrap_or(false)),
            Value::Choice(n) => match &f.item.kind {
                Kind::Choice { items, .. } => items.get((*n)?)?.clone(),
                _ => return None,
            },
        })
    }
}

const YES: &str = "Y";
const NO: &str = "N";

/// A prompt without the punctuation that ends it.
fn plain(prompt: &str) -> &str {
    prompt.trim().trim_end_matches(['?', ':', '.', ' '])
}

/// Whether the first box of item `id` is on.
fn boxed(filled: &[Filled], id: u32) -> bool {
    filled.iter().any(|f| f.id == id && matches!(&f.value, Value::Choices(on) if on.first() == Some(&true)))
}

/// Whether the form has a processor number item and it was left empty.
fn no_host(filled: &[Filled]) -> bool {
    filled.iter().any(|f| f.value == Value::Host([0; 6]))
}

/// The answer an item has before anyone fills it in.
fn preset(kind: &Kind) -> Option<Value> {
    match kind {
        Kind::Choice { default: Some(d), .. } => Some(Value::Choice(Some(*d))),
        Kind::YesNo { default: Some(d) } => Some(Value::YesNo(Some(*d))),
        _ => None,
    }
}

/// Xerox's name for a command, where Drongo's Executive has another.
pub fn name(c: &Command) -> Option<&'static str> {
    Some(match (c.service()?, c.words) {
        (Service::Clearinghouse, "Backup") => "Service Backup",
        (Service::Clearinghouse, "Restore") => "Service Restore",
        (Service::Clearinghouse, "Enable Manual Registration") => "Service Manual Registration",
        (Service::Clearinghouse, "Compare Databases") => "Service Compare",
        (Service::Clearinghouse, "Delete") => "Delete Object",
        (Service::Mail, "Force Backup") => "Service Backup",
        (Service::Mail, "Restore Mail Service") => "Service Restore",
        (Service::Mail, "Set Backup Parameters") => "Change Backup Parameters",
        (Service::Mail, "Shutdown Mail Service") => "Service Shutdown",
        (Service::Print, "Start") => "Service Start",
        (Service::Print, "Start Printing") => "Service Start Printing",
        (Service::Print, "Start Queuing") => "Service Start Spooling",
        (Service::Print, "Stop") => "Service Stop",
        (Service::Print, "Stop Printing") => "Service Stop Printing",
        (Service::Print, "Stop Queuing") => "Service Stop Spooling",
        (Service::Print, "Rename Print Service") => "Change Service Name",
        _ => return None,
    })
}

/// A short text on what a command does and takes, for the [?] button.
pub fn help(name: &str, c: &Command, form: Option<&Form>) -> String {
    let mut out = format!("{name}\n\n");
    let what = about(c.service(), c.words);
    if !what.is_empty() {
        out.push_str(&format!("{what}\n\n"));
    }
    let asked: Vec<&str> = form.map(|f| f.fields.iter().filter(|x| x.item.kind != Kind::Label && !x.item.label.is_empty()).map(|x| x.item.label.as_str()).collect()).unwrap_or_default();
    if !asked.is_empty() {
        out.push_str("Fill in:\n");
        for a in asked {
            out.push_str(&format!("    {a}\n"));
        }
        out.push_str("Then select [Start], or [Apply] to keep the form for another.\n");
    } else if form.is_none() {
        out.push_str("What it needs, if anything, is asked one item at a time.  Press <Next> after each, and select [Start] after the last.\n");
    }
    out.push_str(needs(c));
    out
}

/// One of the commands there is for each kind of service or host, where
/// SDS 14 has one command with the kind on its form.
pub struct Kinded {
    /// SDS 14's command ("List Services").
    pub together: String,
    /// The kind, as the form lists it ("Boot Service").
    kind: &'static str,
}

pub fn kind(c: &Command) -> Option<Kinded> {
    if c.service() != Some(Service::Clearinghouse) {
        return None;
    }
    let (verb, kinds) = c.words.split_once(' ')?;
    let many = match verb {
        "List" => "s",
        "Add" | "Change" | "Show" => "",
        _ => return None,
    };
    let kind = kinds.strip_suffix(many)?;
    let of = match kind {
        "Communication Interface Unit" => "Service",
        k if k.ends_with(" Service") => "Service",
        k if k.ends_with(" Host") => "Host",
        _ => return None,
    };
    Some(Kinded { together: format!("{verb} {of}{many}"), kind })
}

/// SDS 14's form for the commands of each kind.
pub fn of_kinds(s: &Session, commands: &[&'static Command]) -> Form {
    const KIND: &str = "Service Type";
    const HOST: &str = "Host Type";
    let words = commands.first().map_or("", |c| c.words);
    let label = if words.ends_with("Host") || words.ends_with("Hosts") { HOST } else { KIND };
    let kinds = Kind::Choice { items: commands.iter().filter_map(|c| kind(c)).map(|k| k.kind.into()).collect(), default: None };
    let f = Form::default();
    let pick = |f: Form| {
        let id = f.fields.len() as u32;
        Form { kind: Some(id), ..f.add(label, kinds, &[]) }
    };
    let warned = |f: Form| f.add("WARNING: This command should only be used to register services which do not register themselves.", Kind::Label, &[]);
    match words.split(' ').next() {
        Some("List") => pick(f.add("Pattern", pattern(s), &["Pattern"])),
        Some("Add") => pick(warned(f).add("Name", a_name(s), &["Name"]))
            .add("Network Number", Kind::Network { default: 0 }, &["Network Number"])
            .add("Processor Number", Kind::Host { default: None }, &["Processor Number"])
            .add("Description", text(0, 100, ""), &["Description"])
            .confirm("Confirm adding Service"),
        Some("Change") => pick(f).add("Name", a_name(s), &["Name"]).then(|s, filled, f| {
            let named = filled.iter().find_map(|x| match &x.value {
                Value::Name(n) => s.server.chs.lookup(n).ok(),
                _ => None,
            });
            let at = named.as_ref().and_then(|n| super::super::chs::address_of(s, n));
            let was = crate::xns::KINDS.iter().map(|(p, _)| description(s, named.as_ref(), *p)).find(|d| !d.is_empty()).unwrap_or_default();
            f.add("Network Number", Kind::Network { default: at.map_or(0, |a| a.0) }, &["Network Number"])
                .add("Processor Number", Kind::Host { default: at.map(|a| a.1) }, &["Processor Number"])
                .add("Description", text(0, 100, &was), &["Description"])
                .confirm("Confirm changing Service")
        }),
        _ => pick(f.add("Name", a_name(s), &["Name"])),
    }
}

const TWO_PARTS: &str = "Please enter Domain:Organization type name.";
const ONE_PART: &str = "Please enter Organization name.";

/// The form for a command, where Xerox's servers have one.
pub fn of(s: &Session, c: &Command) -> Option<Form> {
    match c.service()? {
        Service::Clearinghouse => clearinghouse(s, c.words),
        Service::Mail => mail(s, c.words),
        _ => None,
    }
}

/// The domain names on a form are completed with.
fn home(s: &Session) -> Name {
    let (d, o) = s.server.domain();
    s.chs_default.clone().unwrap_or_else(|| Name::new("", &d, &o))
}

fn text(min: u32, max: u32, default: &str) -> Kind {
    Kind::Text { min, max, hidden: false, default: default.into(), hint: String::new() }
}

fn hinted(max: u32, default: &str, hint: &str) -> Kind {
    Kind::Text { min: 1, max, hidden: false, default: default.into(), hint: hint.into() }
}

/// Boxes to select, any of which may be on.
fn ticks(items: &[&str], on: &[bool]) -> Kind {
    Kind::Choices { items: items.iter().map(|i| (*i).to_string()).collect(), on: on.to_vec() }
}

fn password() -> Kind {
    Kind::Text { min: 1, max: 40, hidden: true, default: String::new(), hint: String::new() }
}

/// An item for a name, with `default` in it.
fn named(s: &Session, default: Name, may_be_empty: bool) -> Kind {
    let home = home(s);
    Kind::Name { default, context: Name { object: s.server.name().split(':').next().unwrap_or("").into(), ..home }, may_be_empty }
}

fn a_name(s: &Session) -> Kind {
    named(s, Name::default(), false)
}

fn pattern(s: &Session) -> Kind {
    named(s, Name { object: "*".into(), ..home(s) }, false)
}

/// The name in item 0, as it is registered.
fn chosen(s: &Session, filled: &[Filled]) -> Option<Name> {
    filled.iter().find_map(|f| match &f.value {
        Value::Name(n) if f.id == 0 => s.server.chs.lookup(n).ok(),
        _ => None,
    })
}

fn description(s: &Session, n: Option<&Name>, prop: u32) -> String {
    n.and_then(|n| s.server.chs.retrieve_item(n, prop).ok()).and_then(|(_, w)| item_string(&w)).unwrap_or_default()
}

fn clearinghouse(s: &Session, words: &str) -> Option<Form> {
    let f = Form::default();
    let name = || a_name(s);
    let home = home(s);
    let two = |default: &str| hinted(90, default, TWO_PARTS);
    Some(match words {
        "Backup" => f.add("File Service", named(s, volume(s), false), &["File Service"]).confirm("Confirm backup of Clearinghouse database"),
        "Restore" => f
            .add("File Service", named(s, volume(s), false), &["File Service"])
            .add("Service Name", text(1, 40, s.server.name().split(':').next().unwrap_or("")), &["Service name"])
            .confirm("Confirm restoring database"),
        "Compare Databases" => f
            .add("Identify remote CHS by", Kind::Choice { items: vec!["Name".into(), "Address".into()], default: Some(0) }, &[])
            .then(|_, filled, f| match filled.iter().any(|x| x.id == 0 && x.value == Value::Choice(Some(1))) {
                true => f
                    .add("Network Number", Kind::Network { default: 0 }, &["Network Number"])
                    .add("Processor Number", Kind::Host { default: None }, &["Processor Number"])
                    .fixed("Remote CHS name", ""),
                false => f.add("Remote CHS Name", text(1, 90, ""), &["Remote CHS name"]),
            })
            .confirm("Confirm comparing database"),
        "Add Alias" => f.add("Add alias for name", name(), &["Add alias for name"]).add("New alias to be added", name(), &["New alias to be added"]).confirm("Confirm adding Alias"),
        "Add Domain" => f.add("Domain", two(""), &["Domain Name"]).confirm("Confirm adding Domain"),
        "Add Group" => f
            .add("Name", name(), &["Name", "Group"])
            .add("Description", text(0, 100, ""), &["Description"])
            .add("", ticks(&["Moderated"], &[false]), &["Moderated"])
            .after("Change Group Moderation"),
        "Add Moderator" => f.add("Group", name(), &["Group"]).add("Moderator", name(), &["Moderator"]),
        "Add Member" => f.add("Group", name(), &["Group"]).add("Member", name(), &["Member"]),
        "Add User" => {
            let mut f = f.add("Name", name(), &["First Name (and Middle Name, if desired)"]);
            f.fields[0].object = true;
            f.fixed("Last Name", "")
                .fixed("Alias", "")
                .add("Password", password(), &["Password"])
                .add("Retype Password", password(), &[])
                .add("Description", text(0, 100, ""), &["Description"])
                .add("Home File Service", named(s, Name::default(), true), &["\"Home\" File Service"])
                .add("Use Add Alias command to add aliases.", Kind::Label, &[])
        }
        "Add Workstation" => f
            .add("Name", name(), &["Name"])
            .add("Network Number", Kind::Network { default: 0 }, &["Network Number"])
            .add("Processor Number", Kind::Host { default: None }, &["Processor Number"])
            .add("Description", text(0, 100, ""), &["Description"])
            .confirm("Confirm adding Workstation"),
        "Change Default" => f.add("Default Domain", two(&format!("{}:{}", home.domain, home.organization)), &["Default Domain"]),
        "Change Domain Access" => f
            .add("Domain", two(""), &["Domain Name"])
            .add("Access by", name(), &["Name"])
            .add("Domain administrator", Kind::YesNo { default: None }, &["Admin Access"])
            .confirm("Confirm changing Domain Access"),
        "Change Organization Access" => f
            .add("Organization", hinted(20, "", ONE_PART), &["Organization Name"])
            .add("Access by", name(), &["Name"])
            .add("Organization administrator", Kind::YesNo { default: None }, &["Admin Access"])
            .confirm("Confirm changing Organization Access"),
        "Change Group Access" => f
            .add("Group", name(), &["Group"])
            .add("Access by", name(), &["Access by"])
            .add("Access", ticks(&["Group administrator", "Self"], &[false; 2]), &["Admin Access", "Self Access"])
            .add("", ticks(&["Moderator"], &[false]), &["Moderators"])
            .check(|s, filled| {
                let group = chosen(s, filled)?;
                let moderated = s.server.chs.properties(&group).is_ok_and(|(_, p)| p.contains(&property::MODERATORS));
                (boxed(filled, 3) && !moderated).then(|| (3, format!("Group named {group} is not moderated.")))
            })
            .confirm("Confirm changing Group Access"),
        "Change Group Moderation" => f.add("Group", name(), &["Group"]).add("Moderated", Kind::YesNo { default: None }, &["Moderated"]).then(|_, filled, f| {
            let on = filled.iter().any(|x| x.value == Value::YesNo(Some(true)));
            f.confirm(if on { "Confirm adding group moderation" } else { "Confirm removing group moderation.  WARNING: Doing so will permanently remove all moderators!" })
        }),
        "Change Password" => f.add("Name", name(), &["Name"]).add("Password", password(), &["Password"]).add("Retype Password", password(), &[]).confirm("Confirm changing Password"),
        "Change User" => f.add("Name", name(), &["Name"]).then(|s, filled, f| {
            let user = chosen(s, filled);
            let home = user.as_ref().and_then(|u| s.server.chs.retrieve_item(u, property::USER_DATA).ok()).and_then(|(_, w)| super::super::chs::home_of(&w)).unwrap_or_default();
            f.add("Description", text(0, 100, &description(s, user.as_ref(), property::USER)), &["Description"])
                .add("Home File Service", named(s, home, true), &["\"Home\" File Service"])
                .confirm("Confirm changing User")
        }),
        "Change Workstation" => f.add("Name", name(), &["Name"]).then(|s, filled, f| {
            let named = chosen(s, filled);
            let is = named.as_ref().and_then(|n| s.server.chs.workstation(n).ok()).unwrap_or_default();
            let at = named.as_ref().and_then(|n| super::super::chs::address_of(s, n));
            let names: Vec<&'static str> = Workaround::ALL.iter().map(|w| w.name()).collect();
            let on: Vec<bool> = Workaround::ALL.iter().map(|w| is.workarounds.contains(w)).collect();
            f.add("Network Number", Kind::Network { default: at.map_or(0, |a| a.0) }, &["Network Number"])
                .add("Processor Number", Kind::Host { default: at.map(|a| a.1).or(is.processor) }, &["Processor Number"])
                .add("Description", text(0, 100, &description(s, named.as_ref(), property::WORKSTATION)), &["Description"])
                .add("Workarounds", ticks(&names, &on), &names)
                .add("Offset from the server's clock", text(1, 60, &is.clock.map_or(ClockOffset::Y2K, |c| c.offset).to_string()), &[super::super::chs::OFFSET_PROMPT])
                .confirm("Confirm changing Workstation")
        }),
        "Delete" => f.add("Name", name(), &["Name"]).confirm("Confirm deleting Object"),
        "Delete Alias" => f.add("Delete alias", name(), &["Alias"]).confirm("Confirm deleting Alias"),
        "Delete Domain" => f.add("Domain", two(""), &["Domain Name"]).confirm("Confirm deleting Domain"),
        "Delete Member" => f.add("Group", name(), &["Group"]).add("Member", name(), &["Member"]).confirm("Confirm deleting Member"),
        "Delete Moderator" => f.add("Group", name(), &["Group"]).add("Moderator", name(), &["Moderator"]).confirm("Confirm deleting Moderator"),
        "Join Network" => f
            .add("Administrator on that network", name(), &["Administrator on that network"])
            .add("Password", password(), &["Password"])
            .confirm("Confirm joining Network"),
        "List Domains" => f.add("Pattern", two(&format!("*:{}", home.organization)), &["Pattern"]),
        "List Organizations" => f.add("Pattern", hinted(20, "*", ONE_PART), &["Pattern"]),
        "List Members" | "List Moderators" | "Show Group Access" => f.add("Group", name(), &["Group"]),
        "List Local Domains" | "List Local Organizations" => return None,
        w if w.starts_with("List ") => f.add("Pattern", pattern(s), &["Pattern"]),
        "Show Domain" => f.add("Name", two(""), &["Name"]),
        "Show Organization" => f.add("Name", hinted(20, "", ONE_PART), &["Name"]),
        "Show Default" | "Show Status" => return None,
        w if w.starts_with("Show ") => f.add("Name", name(), &["Name"]),
        _ => return None,
    })
}

/// The File Service a backup goes to unless another is named.
fn volume(s: &Session) -> Name {
    let (d, o) = s.server.domain();
    s.server.fs.volumes().unwrap_or_default().first().map(|v| Name::parse(&v.name, &Name::new("", &d, &o))).unwrap_or_default()
}

fn mail(s: &Session, words: &str) -> Option<Form> {
    let f = Form::default();
    Some(match words {
        "Add Mailboxes" => f.add("Mailbox Name", a_name(s), &["Name"]).then(|s, filled, f| {
            let was = chosen(s, filled).map(|u| servers_of(&s.server.chs, &u)).unwrap_or_default();
            let primary = was.first().cloned().unwrap_or_else(|| Name::parse(&s.server.name(), &Name::default()));
            f.add("Primary Mail Service", named(s, primary, false), &["Name"])
                .add("Secondary Mail Service", named(s, was.get(1).cloned().unwrap_or_default(), true), &["Secondary mailbox desired", "Name"])
                .confirm("Confirm adding Mailboxes")
        }),
        "Delete Mailboxes" => f.add("Mailbox Name", a_name(s), &["Name"]).then(|s, filled, f| {
            let user = chosen(s, filled);
            let has = user.as_ref().map_or(0, |u| servers_of(&s.server.chs, u).len());
            let mail = user.is_some_and(|u| s.server.mail.deliveries(&u.to_string()).is_ok_and(|d| !d.is_empty()));
            let f = match has {
                0 | 1 => f,
                _ => f.add("Delete", ticks(&["Primary mailbox", "Secondary mailbox"], &[true; 2]), &["Confirm delete"; 2]),
            };
            f.confirm(if mail { "Mailbox not empty; mail will be lost.  Confirm deleting Mailboxes" } else { "Confirm deleting Mailboxes" })
        }),
        "List Mailboxes" => {
            const SIZES: &str = "Show sizes (this takes longer)";
            f.add("Pattern", named(s, Name::new("*", "*", "*"), false), &["Pattern"]).add("", ticks(&[SIZES], &[false]), &[SIZES])
        }
        "Set Backup Parameters" => {
            let was = s.server.mail.backup_parameters().unwrap_or_default();
            let fs = if was.file_service.is_empty() { volume(s) } else { Name::parse(&was.file_service, &home(s)) };
            f.add("File Service", named(s, fs, false), &["File Service"])
                .add("File Drawer", text(1, 100, &was.drawer), &["File Drawer"])
                .add("Automatic backups", Kind::YesNo { default: Some(was.automatic.is_some()) }, &["Automatic backups"])
                .then(|s, filled, f| {
                    if !filled.iter().any(|x| x.value == Value::YesNo(Some(true))) {
                        return f;
                    }
                    let Automatic { days, hour } = s.server.mail.backup_parameters().and_then(|p| p.automatic).unwrap_or(Automatic { days: 1, hour: 0 });
                    f.add("Frequency (in days) of backup", Kind::Integer { min: 1, max: 30, default: days.into() }, &["Frequency (in days) of backup"])
                        .add("Hour of the Day", Kind::Integer { min: 0, max: 23, default: hour.into() }, &["Hour of the Day"])
                })
        }
        _ => return None,
    })
}
