//! The calls to the server.  A [`Wire`] carries them: over HTTP, or in the
//! same program for a test.  Nothing here waits: a page asks with an
//! [`Ask`] and takes the answer in a later frame.

use serde::de::DeserializeOwned;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

/// Why a call has no answer to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// The server does not answer.
    Unreachable,
    /// The session ended.
    LoggedOff,
    /// The name or the password is wrong.
    WrongPassword,
    /// Too many wrong passwords; how long to wait, in the server's words.
    TooMany(String),
    /// The server said no, by its code (`src/client/api.rs`).
    Refused(String),
    /// The answer is not one this client knows.
    NotUnderstood,
}

impl Problem {
    /// What the person reads.
    pub fn words(&self) -> String {
        let code = match self {
            Problem::Unreachable => return t!("problem-unreachable"),
            Problem::LoggedOff => return t!("problem-logged-off"),
            Problem::WrongPassword => return t!("problem-wrong-password"),
            Problem::NotUnderstood => return t!("problem-not-understood"),
            Problem::TooMany(why) => return why.clone(),
            Problem::Refused(code) => code,
        };
        let (code, named) = code.split_once(':').unwrap_or((code, ""));
        match code {
            "notFound" => t!("problem-not-found"),
            "notAllowed" => t!("problem-not-allowed"),
            "inUse" => t!("problem-in-use"),
            "notAFolder" => t!("problem-not-a-folder"),
            "nameTaken" => t!("problem-name-taken"),
            "badName" => t!("problem-bad-name"),
            "drawerFull" => t!("problem-drawer-full"),
            "diskFull" => t!("problem-disk-full"),
            "intoItself" => t!("problem-into-itself"),
            "tooLarge" => t!("problem-too-large"),
            "noFields" => t!("problem-no-fields"),
            "damaged" => t!("problem-damaged"),
            "noMailbox" => t!("problem-no-mailbox"),
            "noMailService" => t!("problem-no-mail-service"),
            "mailboxInUse" => t!("problem-mailbox-in-use"),
            "noRecipient" => t!("problem-no-recipient"),
            "unknownNames" => t!("problem-unknown-names", names = named),
            "unknownCharacters" => t!("problem-unknown-characters", characters = named),
            "tooLong" => t!("problem-too-long"),
            "wrongPassword" => t!("problem-document-password"),
            "unknownType" => t!("problem-unknown-type"),
            "tooLate" => t!("problem-too-late"),
            "held" => t!("problem-held"),
            "queueFull" => t!("problem-queue-full"),
            "notKept" => t!("problem-not-kept"),
            "unknownFont" => t!("problem-unknown-font"),
            "empty" => t!("problem-empty"),
            _ => t!("problem-failed"),
        }
    }

    pub fn is(&self, code: &str) -> bool {
        matches!(self, Problem::Refused(c) if c == code)
    }
}

/// One more parameter of a call.
pub fn add(call: &mut Value, name: &str, value: Value) {
    if let Some(all) = call.as_object_mut() {
        all.insert(name.to_string(), value);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BrandPicture {
    Logo,
    Background,
}

/// What can be asked.
#[derive(Clone, Debug, PartialEq)]
pub enum Call {
    /// The name, the theme and which pictures there are, before log on.
    Appearance,
    /// One of the brand's pictures: its bytes in base64.
    Picture(BrandPicture),
    LogOn { name: String, password: String },
    LogOff,
    /// A method of the client's table, for who is logged on.
    Method(&'static str, Value),
}

pub trait Wire {
    /// Send a call; its answer comes from `answers` under the same number.
    fn ask(&mut self, id: u64, call: Call);
    /// The answers that came since the last time.
    fn answers(&mut self) -> Vec<(u64, Result<Value, Problem>)>;
}

pub struct Link {
    wire: Box<dyn Wire>,
    last: u64,
    waiting: HashSet<u64>,
    came: HashMap<u64, Result<Value, Problem>>,
    /// The time of this frame, in seconds.
    pub now: f64,
    /// Calls went unanswered since the last that did not.
    pub down: bool,
    /// The server no longer knows the session.
    pub ended: bool,
}

impl Link {
    pub fn new(wire: Box<dyn Wire>) -> Link {
        Link { wire, last: 0, waiting: HashSet::new(), came: HashMap::new(), now: 0., down: false, ended: false }
    }

    fn ask(&mut self, call: Call) -> u64 {
        self.last += 1;
        self.waiting.insert(self.last);
        self.wire.ask(self.last, call);
        self.last
    }

    /// Take what came; call at the start of a frame.
    pub fn collect(&mut self, now: f64) {
        self.now = now;
        for (id, answer) in self.wire.answers() {
            match &answer {
                Err(Problem::Unreachable) => self.down = true,
                Err(Problem::LoggedOff) => self.ended = true,
                Ok(_) | Err(Problem::WrongPassword | Problem::TooMany(_) | Problem::Refused(_) | Problem::NotUnderstood) => self.down = false,
            }
            if self.waiting.remove(&id) {
                self.came.insert(id, answer);
            }
        }
    }

    pub fn busy(&self) -> bool {
        !self.waiting.is_empty()
    }

    /// The answer to `id` will not be fetched any more.
    fn forget(&mut self, id: u64) {
        self.waiting.remove(&id);
        self.came.remove(&id);
    }
}

/// A call and its last answer.
pub struct Ask<T> {
    id: Option<u64>,
    pub value: Option<Result<T, Problem>>,
    /// When it came.
    at: f64,
}

impl<T> Default for Ask<T> {
    fn default() -> Ask<T> {
        Ask { id: None, value: None, at: 0. }
    }
}

impl<T: DeserializeOwned> Ask<T> {
    /// Ask; an earlier call's answer still on its way is not taken.  What
    /// is there stays until the new answer comes.
    pub fn send(&mut self, link: &mut Link, call: Call) {
        if let Some(id) = self.id.take() {
            link.forget(id);
        }
        self.id = Some(link.ask(call));
    }

    pub fn method(&mut self, link: &mut Link, name: &'static str, params: Value) {
        self.send(link, Call::Method(name, params));
    }

    /// Take the answer; true when it came just now.
    pub fn poll(&mut self, link: &mut Link) -> bool {
        let Some(answer) = self.id.and_then(|id| link.came.remove(&id)) else { return false };
        self.id = None;
        self.at = link.now;
        self.value = Some(answer.and_then(|v| serde_json::from_value(v).map_err(|_| Problem::NotUnderstood)));
        true
    }

    /// Ask when there is no answer yet or it is `age` seconds old; true
    /// when a new one came just now.
    pub fn fresh(&mut self, link: &mut Link, age: f64, name: &'static str, params: impl FnOnce() -> Value) -> bool {
        let came = self.poll(link);
        if self.id.is_none() && (self.value.is_none() || link.now - self.at > age) {
            self.method(link, name, params());
        }
        came
    }

    /// Ask again at the next `fresh`.
    pub fn expire(&mut self) {
        self.at = f64::NEG_INFINITY;
    }

    pub fn waiting(&self) -> bool {
        self.id.is_some()
    }

    pub fn ok(&self) -> Option<&T> {
        self.value.as_ref().and_then(|v| v.as_ref().ok())
    }

    pub fn problem(&self) -> Option<&Problem> {
        self.value.as_ref().and_then(|v| v.as_ref().err())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    type Queue = Rc<RefCell<Vec<(u64, Result<Value, Problem>)>>>;
    struct Slow(Queue);
    impl Wire for Slow {
        fn ask(&mut self, id: u64, _: Call) {
            self.0.borrow_mut().push((id, Ok(Value::from(id))));
        }
        fn answers(&mut self) -> Vec<(u64, Result<Value, Problem>)> {
            std::mem::take(&mut self.0.borrow_mut())
        }
    }

    #[test]
    fn the_answer_to_a_question_asked_again_is_the_later_ones() {
        let mut link = Link::new(Box::new(Slow(Queue::default())));
        let mut a = Ask::<u64>::default();
        a.method(&mut link, "me", Value::Null);
        a.method(&mut link, "me", Value::Null);
        link.collect(1.);
        assert!(a.poll(&mut link));
        assert_eq!(a.ok(), Some(&2));
        assert!(link.came.is_empty() && !link.busy(), "nothing is kept that nobody takes");
        assert!(!a.fresh(&mut link, 10., "me", || Value::Null) && !a.waiting(), "it is still fresh");
    }

    #[test]
    fn an_answer_of_another_shape_is_a_problem_and_not_a_panic() {
        let mut link = Link::new(Box::new(Slow(Queue::default())));
        let mut a = Ask::<Vec<String>>::default();
        a.method(&mut link, "me", Value::Null);
        link.collect(1.);
        a.poll(&mut link);
        assert_eq!(a.problem(), Some(&Problem::NotUnderstood));
    }
}
