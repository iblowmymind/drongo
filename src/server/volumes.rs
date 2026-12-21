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
        let own = n.to_string().eq_ignore_ascii_case(&self.name());
        if !own && self.chs.distinguished(&n).is_some() && self.chs.retrieve_item(&n, property::FILE_SERVICE).is_err() {
            return Err(NotOnline::NotAFileService);
        }
        crate::xns::register_service(&self.chs, &n, self.courier_address(), property::FILE_SERVICE).map_err(NotOnline::Clearinghouse)?;
        self.fs.set_state(volume, State::Online).map_err(NotOnline::Volumes)?;
        self.volumes_changed();
        Ok(())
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
            if !volume.eq_ignore_ascii_case(new) {
                self.unregister_volume(volume);
            }
            self.volumes_changed();
        }
        Ok(done)
    }

    /// Delete a volume with everything on it, and its file service entry
    /// (SDS 14 fsadm5 DeleteVolume).
    pub fn delete_volume(&self, volume: &str) -> Result<(), crate::prefix::Error> {
        self.fs.delete(volume)?;
        self.filing_activity.disconnect(Some(volume));
        self.unregister_volume(volume);
        self.volumes_changed();
        Ok(())
    }

    /// Delete a volume's Clearinghouse entry if it is a file service at
    /// this server's address and not the server's own.
    fn unregister_volume(&self, volume: &str) {
        let n = Name::parse(volume, &self.chs.default);
        let own = n.to_string().eq_ignore_ascii_case(&self.name());
        let here = crate::xns::address_item(self.courier_address());
        let ours = self.chs.retrieve_item(&n, property::FILE_SERVICE).is_ok() && self.chs.retrieve_item(&n, property::ADDRESS_LIST).is_ok_and(|(_, at)| at == here);
        if own || !ours {
            return;
        }
        if let Err(e) = self.chs.delete_object(&n) {
            self.log("File Service", &format!("{volume} is still in the Clearinghouse: {}", crate::exec::chs::problem(&e)));
        }
    }
}
