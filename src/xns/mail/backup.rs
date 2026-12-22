//! The Mail Service's backup on a File Service (SDS 14 `MSBackupImpl`,
//! `DoActualWork`): the file `<Mail Service>.MSBackup` in the drawer the
//! backup parameters name, on this server or another.  The Mail Service
//! writes it as itself, so setting the parameters puts it on the drawer's
//! access list; the user who restores it reads it as themselves.

use crate::chs::Name;
use crate::exec::remote::{resolve_as, Caller, Place, Unread, Unreached};
use crate::exec::User;
use crate::mail::backup::{Parameters, Why};
use crate::mail::policy::Op;
use crate::server::Server;
use crate::store::now_unix;
use crate::volumes::rights;
use crate::xns::client::filing::Failure;
use crate::xns::client::{clearinghouse, Error};
use crate::xns::filing::attributes::{access_list_value, long_value, read_access_list, read_long, string_value, Attribute, ACCESS_LIST, CREATED_ON, DATA_SIZE, NAME, TYPE, T_FILE_DRAWER};
use crate::xns::filing::tree;

/// What went wrong, as the Mail Service's message file says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    NotADrawer,
    /// The restored file is not a backup.
    Damaged,
    /// This server's own disk is too full for it.
    NoRoomHere,
    RightsUnknown,
    NoRights,
    Authentication,
    NoSuchService,
    NoDrawer,
    NoBackup,
    Access,
    CannotContact,
    Transfer,
    NotThere,
    NoRoom,
    Filing,
    NoAnswer,
    Courier,
    NoClearinghouse,
    /// This server's own trouble writing the backup.
    Database,
}

impl Problem {
    pub fn text(self) -> &'static str {
        match self {
            Problem::NotADrawer => "Not a File Drawer",
            Problem::Damaged => "Backup database is damaged or in wrong format.",
            Problem::NoRoomHere => "Not enough disk space to restore backup database.",
            Problem::RightsUnknown => "Cannot determine access rights for backup database.",
            Problem::NoRights => "Insufficient access rights for backup database.",
            Problem::Authentication => "Authentication problem.",
            Problem::NoSuchService => "No such File Service in Clearinghouse.",
            Problem::NoDrawer => "File drawer not found.",
            Problem::NoBackup => "Backup database not found.",
            Problem::Access => "Unexpected problem with File Service (File Access).",
            Problem::CannotContact => "Cannot contact File Service.",
            Problem::Transfer => "File Service data transfer problem.",
            Problem::NotThere => "No File Service with that name on machine at address given",
            Problem::NoRoom => "Not enough disk space on File Service.",
            Problem::Filing => "Unexpected problem with File Service (Filing).",
            Problem::NoAnswer => "Cannot contact File Service (no answer or busy).",
            Problem::Courier => "Unexpected problem with File Service (Courier).",
            Problem::NoClearinghouse => "Cannot contact Clearinghouse.",
            Problem::Database => "Unexpected problem.",
        }
    }

    /// Whether trying again soon may help (`ErrorTransient`).
    fn passes(self) -> bool {
        matches!(self, Problem::CannotContact | Problem::Transfer | Problem::NoRoom | Problem::NoAnswer | Problem::NoClearinghouse)
    }
}

/// `TranslateNSFileError` and `TranslateCourierError`.
impl From<Failure> for Problem {
    fn from(f: Failure) -> Problem {
        match f {
            Failure::Net(Error::NoAnswer | Error::Busy) => Problem::NoAnswer,
            Failure::Net(Error::Detached) => Problem::CannotContact,
            Failure::Net(Error::Lost) => Problem::Transfer,
            Failure::Net(Error::Protocol(_) | Error::TooLong | Error::Unreadable | Error::Unwritable(_)) | Failure::Refused(_) | Failure::Protocol => Problem::Courier,
            Failure::Remote { error: 6, problem: 0 } => Problem::NoRights,
            Failure::Remote { error: 6, problem: 1 } => Problem::RightsUnknown,
            Failure::Remote { error: 6, problem: 5 } => Problem::NoBackup,
            Failure::Remote { error: 6, .. } => Problem::Access,
            Failure::Remote { error: 7, .. } => Problem::Authentication,
            Failure::Remote { error: 11, problem: 0 } => Problem::NoClearinghouse,
            Failure::Remote { error: 11, problem: 1 | 2 } => Problem::CannotContact,
            Failure::Remote { error: 11, problem: 4 } => Problem::NotThere,
            Failure::Remote { error: 13, .. } => Problem::NoRoom,
            Failure::Remote { error: 14, .. } => Problem::Transfer,
            Failure::Remote { .. } => Problem::Filing,
        }
    }
}

fn from_host(e: &std::io::Error) -> Problem {
    match e.kind() {
        std::io::ErrorKind::StorageFull | std::io::ErrorKind::QuotaExceeded => Problem::NoRoom,
        _ => Problem::Filing,
    }
}

fn me(server: &Server) -> Name {
    Name::parse(&server.name(), &Name::default())
}

/// The backup's name in the drawer.
pub fn file_name(service: &Name) -> String {
    format!("{service}.MSBackup")
}

/// Open the drawer the parameters name.
fn drawer(server: &Server, caller: Caller, p: &Parameters) -> Result<Place, Problem> {
    resolve_as(server, caller, &format!("({}){}", server.qualify(&p.file_service), p.drawer)).map_err(|why| match why {
        Unreached::NotFound | Unreached::Filing(Failure::Remote { error: 6, problem: 5 }) => Problem::NoDrawer,
        Unreached::Malformed(_) => Problem::NoSuchService,
        Unreached::Stopped => Problem::CannotContact,
        Unreached::NoKey => Problem::Authentication,
        Unreached::NotADirectory => Problem::NotADrawer,
        Unreached::Filing(f) => f.into(),
        Unreached::Unknown(_) => {
            let n = Name::parse(&server.qualify(&p.file_service), &Name::default());
            if server.chs.lookup(&n).is_ok() {
                Problem::CannotContact
            } else if server.chs.domain_exists(&n.organization, &n.domain) || !clearinghouse::find_clearinghouses(&server.client).is_empty() {
                Problem::NoSuchService
            } else {
                Problem::NoClearinghouse
            }
        }
    })
}

/// Check that the drawer is one and, as `user`, put the Mail Service on
/// its access list with every right, unless it is there.
pub fn admit(server: &Server, user: Option<&User>, p: &Parameters) -> Result<(), Problem> {
    if p.drawer.contains('/') {
        return Err(Problem::NotADrawer);
    }
    let service = me(server);
    match drawer(server, Caller::User(user), p)? {
        Place::Local(_) => {
            let at = server.qualify(&p.file_service);
            let volumes = server.fs.volumes().unwrap_or_default();
            let volume = volumes.iter().find(|v| server.qualify(&v.name).eq_ignore_ascii_case(&at)).ok_or(Problem::NoSuchService)?;
            let d = server.fs.drawer(&volume.name, &p.drawer).ok().flatten().ok_or(Problem::NoDrawer)?;
            if d.access.iter().any(|(m, r)| *r == rights::ALL && Name::parse(m, &Name::default()).same(&service)) {
                return Ok(());
            }
            server.fs.set_access(&volume.name, &p.drawer, &service.to_string(), rights::ALL).map_err(|_| Problem::Filing)
        }
        Place::Remote { mut filing, dir } => {
            let r = (|| {
                let got = filing.attributes(dir, &[TYPE, ACCESS_LIST])?;
                let value = |k: u32| got.iter().find(|a| a.kind == k).map(|a| a.value.as_slice());
                if value(TYPE).and_then(|v| read_long(v).ok()) != Some(T_FILE_DRAWER) {
                    return Err(Problem::NotADrawer);
                }
                let (mut entries, _) = value(ACCESS_LIST).and_then(|v| read_access_list(v).ok()).ok_or(Problem::RightsUnknown)?;
                let listed = |(n, r): &([String; 3], u8)| *r == rights::ALL && Name::new(&n[0], &n[1], &n[2]).same(&service);
                if entries.iter().any(listed) {
                    return Ok(());
                }
                entries.push(([service.object.clone(), service.domain.clone(), service.organization.clone()], rights::ALL));
                Ok(filing.change(dir, vec![Attribute { kind: ACCESS_LIST, value: access_list_value(&entries, false) }])?)
            })();
            filing.logoff();
            r
        }
    }
}

/// Back the Mail Service up as its parameters say (`BackupInternal`), and
/// note how it went.  None if it is being backed up or restored already,
/// or has no parameters.
pub fn back_up(server: &Server, why: Why) -> Option<Result<(), Problem>> {
    let p = server.mail.backup_parameters()?;
    let _turn = server.mail.backup.begin()?;
    server.log("Mail Service", "Backup started");
    server.mail.backup.set_started(Some(now_unix()));
    let r = store(server, &p);
    server.mail.backup.set_started(None);
    let failure = r.err().map(|e| (e.text(), e.passes()));
    let _ = server.mail.backed_up(why, failure, now_unix(), crate::time::host_utc_offset());
    match r {
        Ok(()) => server.log("Mail Service", "Backup finished"),
        Err(e) => server.log_failure("Mail Service", e.text()),
    }
    Some(r)
}

/// Make the backup that is due at `now`, if one is.  An automatic one is
/// one of the Mail Service's operations and waits while that is closed;
/// one asked for is not.
pub fn back_up_due(server: &Server, now: i64) {
    let Some(why) = server.mail.backup_due(now, crate::time::host_utc_offset()) else { return };
    let running = match why {
        Why::Forced => None,
        Why::Automatic => match server.mail.policy.begin(Op::Backup) {
            Ok(r) => Some(r),
            Err(_) => return,
        },
    };
    let _ = back_up(server, why);
    drop(running);
}

/// Write the backup and store it as a new version; then, and only then,
/// delete the older ones.
fn store(server: &Server, p: &Parameters) -> Result<(), Problem> {
    let service = me(server);
    let name = file_name(&service);
    let mut place = drawer(server, Caller::Server, p)?;
    let tmp = server.prefix.path("mail/backup.tmp");
    let r = (|| {
        server.mail.write_backup(&tmp).map_err(|_| Problem::Database)?;
        let data = std::fs::read(&tmp).map_err(|e| from_host(&e))?;
        let created = server.file_time();
        match &mut place {
            Place::Local(_) => {
                let who = Some([service.organization.clone(), service.domain.clone(), service.object.clone()]);
                place.store_version(&name, &data, created, who, 0).map_err(|_| Problem::Filing)?;
            }
            Place::Remote { filing, dir } => {
                let size = u32::try_from(data.len()).map_err(|_| Problem::NoRoom)?;
                let attributes = [
                    Attribute { kind: NAME, value: string_value(name.as_bytes()) },
                    Attribute { kind: CREATED_ON, value: long_value(created) },
                    Attribute { kind: DATA_SIZE, value: long_value(size) },
                ];
                let h = filing.store(*dir, &attributes, &data)?;
                let _ = filing.close(h);
            }
        }
        place.keep_newest(&name, 1).map_err(|_| Problem::Transfer)
    })();
    let _ = std::fs::remove_file(&tmp);
    place.finish();
    r
}

/// Put back the newest backup of the Mail Service `service` in the drawer,
/// read as `user`.
pub fn restore(server: &Server, user: Option<&User>, service: &Name, p: &Parameters) -> Result<(), Problem> {
    let Some(_turn) = server.mail.backup.begin() else { return Err(Problem::Database) };
    let mut place = drawer(server, Caller::User(user), p)?;
    let tmp = server.prefix.path("mail/restore.tmp");
    let r = (|| {
        let file = place.highest(&file_name(service)).ok_or(Problem::NoBackup)?;
        server.mail.log.write(|| {
            let made = crate::exec::format::local_date(i64::from(file.created) - tree::XEROX_EPOCH);
            format!("Restoring database of {made} obtained from {} {} {}", p.file_service, p.drawer, file.name)
        });
        place.read_to(&file, &tmp).map_err(|e| match e {
            Unread::There(_) => Problem::Transfer,
            Unread::Here(e) => match from_host(&e) {
                Problem::NoRoom => Problem::NoRoomHere,
                other => other,
            },
        })?;
        server.mail.restore_from(&tmp).map_err(|e| if e.is_full() { Problem::NoRoomHere } else { Problem::Damaged })
    })();
    let _ = std::fs::remove_file(&tmp);
    place.finish();
    r
}

#[cfg(test)]
mod tests;
