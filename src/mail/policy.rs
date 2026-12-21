//! The Mail Service's operations and their limits (SDS 14 `MSPolicyImpl`):
//! each operation may be closed, and only so many of it run at once.  An
//! operation counts against the one it belongs to as well, up to `Work`,
//! which holds them all.  Show Usage prints the counts; network management
//! (program 135) reads them and sets the limits.  Both start again at each
//! boot, as SDS keeps them in memory.

use std::sync::{Arc, Mutex, MutexGuard};

/// `MSPolicyImpl`'s operations, in its order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Work,
    BulkData,
    /// Posting (Show Usage's Post).
    ClientInput,
    /// Mail other Mail Services forward here.
    ServerInput,
    /// MailTransport retrieval (Show Usage's Deliver).
    Delivery,
    /// Inbasket retrieval.
    Retrieval,
    Listing,
    BackDoorPost,
    BackDoorRead,
    ProtocolOps,
    Logon,
    Misc,
    InbasketPoll,
    SlotPoll,
    NetworkManagement,
    LogWatch,
    RemoteMailbox,
    Statistics,
    MainLine,
    ReadExpress,
    ReadInput,
    ReadPending,
    /// Sending what is on the forward queue.
    ReadForward,
    ReadPostXns,
    ReadPostX400,
    ReadPreGateway,
    Background,
    ReadMail,
    AntiEntropy,
    Backup,
}

impl Op {
    pub const ALL: [Op; 30] = [
        Op::Work,
        Op::BulkData,
        Op::ClientInput,
        Op::ServerInput,
        Op::Delivery,
        Op::Retrieval,
        Op::Listing,
        Op::BackDoorPost,
        Op::BackDoorRead,
        Op::ProtocolOps,
        Op::Logon,
        Op::Misc,
        Op::InbasketPoll,
        Op::SlotPoll,
        Op::NetworkManagement,
        Op::LogWatch,
        Op::RemoteMailbox,
        Op::Statistics,
        Op::MainLine,
        Op::ReadExpress,
        Op::ReadInput,
        Op::ReadPending,
        Op::ReadForward,
        Op::ReadPostXns,
        Op::ReadPostX400,
        Op::ReadPreGateway,
        Op::Background,
        Op::ReadMail,
        Op::AntiEntropy,
        Op::Backup,
    ];

    /// The operation this one counts against too.
    fn parent(self) -> Option<Op> {
        match self {
            Op::Work => None,
            Op::BulkData | Op::ProtocolOps | Op::NetworkManagement | Op::MainLine | Op::Background => Some(Op::Work),
            Op::ClientInput | Op::ServerInput | Op::Delivery | Op::Retrieval | Op::Listing | Op::BackDoorPost | Op::BackDoorRead => Some(Op::BulkData),
            Op::Logon | Op::Misc | Op::InbasketPoll | Op::SlotPoll => Some(Op::ProtocolOps),
            Op::LogWatch | Op::RemoteMailbox | Op::Statistics => Some(Op::NetworkManagement),
            Op::ReadExpress | Op::ReadInput | Op::ReadPending | Op::ReadForward | Op::ReadPostXns | Op::ReadPostX400 | Op::ReadPreGateway => Some(Op::MainLine),
            Op::ReadMail | Op::AntiEntropy | Op::Backup => Some(Op::Background),
        }
    }

    fn default_limit(self) -> u16 {
        match self {
            Op::Work => 25,
            Op::ProtocolOps => 12,
            Op::InbasketPoll | Op::SlotPoll | Op::MainLine => 10,
            Op::Logon | Op::Misc => 8,
            Op::BulkData => 6,
            Op::ClientInput | Op::Delivery | Op::Retrieval | Op::Listing | Op::NetworkManagement | Op::RemoteMailbox | Op::Statistics => 4,
            Op::ServerInput | Op::BackDoorPost | Op::BackDoorRead | Op::ReadForward => 3,
            Op::LogWatch | Op::ReadExpress | Op::ReadInput | Op::ReadPending | Op::ReadPostXns | Op::ReadPostX400 | Op::ReadPreGateway | Op::Background | Op::ReadMail | Op::AntiEntropy | Op::Backup => 1,
        }
    }
}

/// Why an operation may not start: `CheckOp`'s 1 and 3.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// As many are running as may.
    Busy,
    /// The operation is closed.
    Closed,
}

/// One operation's limit and counts since boot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Control {
    pub allowed: bool,
    pub limit: u16,
    pub current: u16,
    pub max: u16,
    pub refused: u32,
    pub total: u32,
}

pub struct Policy(Mutex<[Control; Op::ALL.len()]>);

impl Default for Policy {
    fn default() -> Policy {
        Policy(Mutex::new(Op::ALL.map(|op| Control { allowed: true, limit: op.default_limit(), current: 0, max: 0, refused: 0, total: 0 })))
    }
}

/// An operation under way; it ends when this is dropped.
pub struct Running {
    policy: Arc<Policy>,
    op: Op,
}

impl Drop for Running {
    fn drop(&mut self) {
        let mut c = self.policy.controls();
        let mut op = Some(self.op);
        while let Some(o) = op {
            c[o as usize].current = c[o as usize].current.saturating_sub(1);
            op = o.parent();
        }
    }
}

impl Policy {
    fn controls(&self) -> MutexGuard<'_, [Control; Op::ALL.len()]> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn check(c: &[Control], op: Op) -> Result<(), Refusal> {
        let mine = &c[op as usize];
        if !mine.allowed {
            return Err(Refusal::Closed);
        }
        if mine.current >= mine.limit {
            return Err(Refusal::Busy);
        }
        op.parent().map_or(Ok(()), |p| Policy::check(c, p))
    }

    /// `CheckOp`: an operation is refused when it, or one it belongs to, is
    /// closed or full.  Each one asked on the way up counts the try.
    fn start(c: &mut [Control], op: Op) -> Result<(), Refusal> {
        let i = op as usize;
        let answer = if !c[i].allowed {
            Err(Refusal::Closed)
        } else if c[i].current >= c[i].limit {
            Err(Refusal::Busy)
        } else {
            op.parent().map_or(Ok(()), |p| Policy::start(c, p))
        };
        let mine = &mut c[i];
        mine.total = mine.total.saturating_add(1);
        if answer.is_ok() {
            mine.current += 1;
            mine.max = mine.max.max(mine.current);
        } else {
            mine.refused = mine.refused.saturating_add(1);
        }
        answer
    }

    /// Start an operation, if it may.
    pub fn begin(self: &Arc<Self>, op: Op) -> Result<Running, Refusal> {
        Policy::start(&mut *self.controls(), op)?;
        Ok(Running { policy: self.clone(), op })
    }

    /// Whether an operation could start now; nothing is counted.
    pub fn would_allow(&self, op: Op) -> Result<(), Refusal> {
        Policy::check(&*self.controls(), op)
    }

    pub fn read(&self, op: Op) -> Control {
        self.controls()[op as usize]
    }

    /// Open every operation, as when the service starts
    /// (`StartUpServer`).
    pub fn open_all(&self) {
        for c in self.controls().iter_mut() {
            c.allowed = true;
        }
    }

    /// Open or close an operation and set how many may run at once; those
    /// under way go on.
    pub fn set(&self, op: Op, allowed: bool, limit: u16) {
        let c = &mut self.controls()[op as usize];
        c.allowed = allowed;
        c.limit = limit;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_operation_is_refused_when_it_or_the_one_it_belongs_to_is_full() {
        let p = Arc::new(Policy::default());
        let posts: Vec<Running> = (0..4).map(|_| p.begin(Op::ClientInput).unwrap()).collect();
        assert_eq!(p.begin(Op::ClientInput).err(), Some(Refusal::Busy), "four post at once");
        let _two = [p.begin(Op::Retrieval).unwrap(), p.begin(Op::Retrieval).unwrap()];
        assert_eq!(p.begin(Op::Listing).err(), Some(Refusal::Busy), "six bulk transfers at once, whatever they are");
        assert_eq!((p.read(Op::Listing).current, p.read(Op::Listing).refused, p.read(Op::BulkData).refused), (0, 1, 1), "both count the refusal");
        drop(posts);
        assert_eq!(p.read(Op::ClientInput), Control { allowed: true, limit: 4, current: 0, max: 4, refused: 1, total: 5 });
        assert_eq!((p.read(Op::BulkData).current, p.read(Op::Work).current), (2, 2));
        assert!(p.begin(Op::Listing).is_ok());
    }

    #[test]
    fn closing_an_operation_closes_those_that_belong_to_it() {
        let p = Arc::new(Policy::default());
        p.set(Op::ProtocolOps, false, 12);
        assert_eq!(p.begin(Op::Logon).err(), Some(Refusal::Closed));
        assert_eq!(p.would_allow(Op::SlotPoll), Err(Refusal::Closed));
        assert_eq!(p.read(Op::SlotPoll).total, 0, "asking counts nothing");
        assert!(p.begin(Op::ClientInput).is_ok());
    }

    #[test]
    fn the_operations_are_numbered_in_their_order() {
        for (i, op) in Op::ALL.into_iter().enumerate() {
            assert_eq!(op as usize, i);
        }
    }
}
