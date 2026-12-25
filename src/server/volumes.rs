//! The File Service's volumes and drawers as the running services see
//! them: the Filing service follows every change at once, with nobody's
//! connection dropped, and a volume's Clearinghouse entry goes with it.

use super::{Run, Server};
use crate::catalog::Service;
use crate::chs::{property, Name};
use crate::volumes::State;

/// Why a volume was not brought online.
#[derive(Debug)]
pub enum NotOnline {
    /// Its name is another object's in the Clearinghouse (SDS 14 fsadm5
    /// CheckVolumeRegistration, no file service property).
    NotAFileService,
    Clearinghouse(crate::chs::Error),
    Volumes(crate::prefix::Error),
}

impl std::fmt::Display for NotOnline {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NotOnline::NotAFileService => f.write_str("The specified volume name is not a file service.  Please change the volume name."),
            NotOnline::Clearinghouse(e) => f.write_str(&crate::exec::chs::problem(e)),
            NotOnline::Volumes(e) => write!(f, "{e}"),
        }
    }
}

impl Server {
    /// Volumes or drawers changed.  The Filing service sees that by
    /// itself; the Pup servers read their folders as they start, so they
    /// are started again.
    pub fn volumes_changed(&self) {
        let mut st = self.lock();
        if st.run.get(&Service::Pup) == Some(&Run::Started) {
            self.put_on_network(&mut st);
        }
    }

    /// Register a volume as a file service at this server's address and
    /// bring it online.
    pub fn volume_online(&self, volume: &str) -> Result<(), NotOnline> {
        let n = Name::parse(volume, &self.chs.default);
        if crate::xns::is_another_object(&self.chs, &n, &Name::parse(&self.name(), &Name::default()), property::FILE_SERVICE, &[self.processor()]) {
            return Err(NotOnline::NotAFileService);
        }
        crate::xns::register_service(&self.chs, &n, self.courier_address(), property::FILE_SERVICE).map_err(NotOnline::Clearinghouse)?;
        self.fs.set_state(volume, State::Online).map_err(NotOnline::Volumes)?;
        self.offer_no_filing_of_its_own();
        self.volumes_changed();
        Ok(())
    }

    /// Without volumes the server's own entry is a file service, for clients
    /// to find; once it has some, only a volume of its name makes it one
    /// (a Xerox server's volumes are entries of their own).
    fn offer_no_filing_of_its_own(&self) {
        let own = self.name();
        let is_own = |v: &str| Name::parse(v, &self.chs.default).to_string().eq_ignore_ascii_case(&own);
        if self.fs.volumes().is_ok_and(|all| !all.iter().any(|v| is_own(&v.name))) {
            let _ = self.chs.delete_property(&Name::parse(&own, &Name::default()), property::FILE_SERVICE);
        }
    }

    /// Take a volume off-line, or close it, ending its users' sessions.
    pub fn volume_offline(&self, volume: &str, to: State) -> Result<(), crate::prefix::Error> {
        self.fs.set_state(volume, to)?;
        self.filing_activity.disconnect(Some(volume));
        self.volumes_changed();
        Ok(())
    }

    /// Rename a volume; false if another has the name.  The old name's
    /// file service entry goes (SDS 14 fsadm5 ChangeVolumeName); the new
    /// one's is made as the volume is brought online.
    pub fn rename_volume(&self, volume: &str, new: &str) -> Result<bool, crate::prefix::Error> {
        let done = self.fs.rename(volume, new)?;
        if done {
            self.pcfs.shares.volume_renamed(volume, new)?;
            if !volume.eq_ignore_ascii_case(new) {
                self.unregister("File Service", volume, property::FILE_SERVICE);
            }
            self.volumes_changed();
        }
        Ok(done)
    }

    /// Delete a volume with everything on it, and its file service entry
    /// (SDS 14 fsadm5 DeleteVolume).
    pub fn delete_volume(&self, volume: &str) -> Result<(), crate::prefix::Error> {
        self.fs.delete(volume)?;
        self.pcfs.shares.clear(Some(volume))?;
        self.filing_activity.disconnect(Some(volume));
        self.unregister("File Service", volume, property::FILE_SERVICE);
        self.volumes_changed();
        Ok(())
    }

    /// Delete the Clearinghouse entry of a volume or printer if it has
    /// `prop` at this server and is not the server's own.
    pub(super) fn unregister(&self, service: &str, volume: &str, prop: u32) {
        let n = Name::parse(volume, &self.chs.default);
        let own = n.to_string().eq_ignore_ascii_case(&self.name());
        if own || self.chs.retrieve_item(&n, prop).is_err() || !crate::xns::is_at(&self.chs, &n, self.here()) {
            return;
        }
        if let Err(e) = self.chs.delete_object(&n) {
            self.log(service, &format!("{volume} is still in the Clearinghouse: {}", crate::exec::chs::problem(&e)));
        }
    }
}
