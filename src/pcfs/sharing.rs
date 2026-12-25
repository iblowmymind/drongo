//! Who has a file open and which of its bytes they have locked (Services
//! 11.0 `PCFileLockImpl`).

use super::smb::{Access, Fail, Sharing};

/// A program of a PC's, as the locks know it: the session and the process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Program {
    pub session: u32,
    pub process: u16,
}

/// One opening of a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Opening {
    pub by: Program,
    /// The PC's number for it.
    pub file: u16,
    pub access: Access,
    pub sharing: Sharing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Lock {
    by: Program,
    file: u16,
    at: u32,
    count: u32,
}

impl Lock {
    fn meets(&self, at: u32, count: u32) -> bool {
        let end = |at: u32, count: u32| u64::from(at) + u64::from(count);
        u64::from(self.at) < end(at, count) && u64::from(at) < end(self.at, self.count)
    }
}

/// A file somebody has open.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Users {
    openings: Vec<Opening>,
    locks: Vec<Lock>,
}

/// The most locks one file may have.
const MAX_LOCKS: usize = 1000;

impl Users {
    /// Open the file once more, if those who have it open allow it and the
    /// new one allows them.
    pub fn open(&mut self, new: Opening) -> Result<(), Fail> {
        let others = |o: &Opening| o.by.session != new.by.session;
        let refused = self.openings.iter().any(|o| match (o.sharing, new.sharing) {
            // Many PCs may read, one may write.
            (Sharing::Compatible, Sharing::Compatible) => others(o) && (o.access.writes() || new.access.writes()),
            (Sharing::Compatible, _) | (_, Sharing::Compatible) => true,
            _ => denies(o.sharing, new.access) || denies(new.sharing, o.access),
        });
        if refused {
            return Err(Fail::Sharing);
        }
        self.openings.push(new);
        Ok(())
    }

    /// Whether anybody has it open to write.
    pub fn writes(&self) -> bool {
        self.openings.iter().any(|o| o.access.writes())
    }

    pub fn openings(&self) -> &[Opening] {
        &self.openings
    }

    pub fn locks(&self) -> usize {
        self.locks.len()
    }

    /// Forget the openings that `which` picks, and their locks; whether
    /// somebody still has the file open.
    pub fn close(&mut self, which: impl Fn(&Opening) -> bool) -> bool {
        let gone: Vec<Opening> = self.openings.iter().copied().filter(|o| which(o)).collect();
        self.openings.retain(|o| !gone.contains(o));
        self.locks.retain(|l| !gone.iter().any(|o| o.by.session == l.by.session && o.file == l.file));
        !self.openings.is_empty()
    }

    /// Whether a program may reach these bytes: no other has locked any.
    pub fn may_reach(&self, by: Program, at: u32, count: u32) -> bool {
        !self.locks.iter().any(|l| l.by != by && l.meets(at, count))
    }

    pub fn lock(&mut self, by: Program, file: u16, at: u32, count: u32) -> Result<(), Fail> {
        if count == 0 || self.locks.len() >= MAX_LOCKS || self.locks.iter().any(|l| l.meets(at, count)) {
            return Err(Fail::Locked);
        }
        self.locks.push(Lock { by, file, at, count });
        Ok(())
    }

    /// Give up a lock: exactly one the program has.
    pub fn unlock(&mut self, by: Program, file: u16, at: u32, count: u32) -> Result<(), Fail> {
        let found = self.locks.iter().position(|l| *l == Lock { by, file, at, count }).ok_or(Fail::Locked)?;
        self.locks.remove(found);
        Ok(())
    }
}

fn denies(sharing: Sharing, access: Access) -> bool {
    match sharing {
        Sharing::DenyAll => true,
        Sharing::DenyWrite => access.writes(),
        Sharing::DenyRead => access.reads(),
        Sharing::DenyNone | Sharing::Compatible => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Program = Program { session: 1, process: 7 };
    const B: Program = Program { session: 2, process: 7 };

    fn opening(by: Program, access: Access, sharing: Sharing) -> Opening {
        Opening { by, file: 1, access, sharing }
    }

    #[test]
    fn many_pcs_read_a_file_in_the_compatible_mode_and_one_writes_it() {
        let mut u = Users::default();
        u.open(opening(A, Access::Read, Sharing::Compatible)).unwrap();
        u.open(opening(B, Access::Read, Sharing::Compatible)).unwrap();
        assert_eq!(u.open(opening(A, Access::Write, Sharing::Compatible)), Err(Fail::Sharing));
        u.close(|o| o.by == B);
        u.open(opening(A, Access::Write, Sharing::Compatible)).unwrap();
        assert_eq!(u.open(opening(B, Access::Read, Sharing::Compatible)), Err(Fail::Sharing));
    }

    #[test]
    fn a_file_opened_to_be_shared_keeps_out_what_it_denies() {
        let mut u = Users::default();
        u.open(opening(A, Access::Read, Sharing::DenyWrite)).unwrap();
        assert_eq!(u.open(opening(B, Access::Both, Sharing::DenyNone)), Err(Fail::Sharing));
        assert_eq!(u.open(opening(B, Access::Read, Sharing::DenyRead)), Err(Fail::Sharing));
        assert_eq!(u.open(opening(B, Access::Read, Sharing::Compatible)), Err(Fail::Sharing));
        u.open(opening(B, Access::Read, Sharing::DenyNone)).unwrap();
    }

    #[test]
    fn locked_bytes_are_for_the_program_that_locked_them_until_it_closes_the_file() {
        let mut u = Users::default();
        for p in [A, B] {
            u.open(opening(p, Access::Both, Sharing::DenyNone)).unwrap();
        }
        u.lock(A, 1, 10, 10).unwrap();
        assert!(u.may_reach(A, 0, 100) && u.may_reach(B, 0, 10) && u.may_reach(B, 20, 5));
        assert!(!u.may_reach(B, 19, 1) && !u.may_reach(Program { process: 8, ..A }, 10, 1));
        assert_eq!(u.lock(B, 1, 19, 5), Err(Fail::Locked));
        assert_eq!(u.unlock(A, 1, 10, 5), Err(Fail::Locked));
        assert_eq!(u.unlock(B, 1, 10, 10), Err(Fail::Locked));
        u.close(|o| o.by == A);
        assert!(u.may_reach(B, 10, 10));
    }
}
