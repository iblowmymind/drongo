//! Where a user's ITS profile lives: as on Services, a file named for
//! the user in the "ITS User Profiles" drawer of their home File Service
//! (ITS booklet, chapter 4); where that drawer can't be reached, in the
//! ITS's own `its/config.db`.

use super::Profile;
use crate::chs::{property, Name};
use crate::exec::remote::{resolve_for, Place};
use crate::exec::User;
use crate::server::Server;

/// The drawer the booklet names.
pub const DRAWER: &str = "ITS User Profiles";

/// The most a profile file may hold.
const MAX_PROFILE: u64 = 64 << 10;

fn drawer(server: &Server, user: &User) -> Option<(Place, String)> {
    let n = Name::parse(&user.name, &Name::default());
    let (_, data) = server.chs.retrieve_item(&n, property::USER_DATA).ok()?;
    let home = crate::exec::chs::home_of(&data).filter(|h| !h.object.is_empty())?;
    let place = resolve_for(server, Some(user), &format!("({home}){DRAWER}")).ok()?;
    Some((place, n.object))
}

pub fn load(server: &Server, user: &User) -> Profile {
    if let Some((mut place, file)) = drawer(server, user) {
        let found = place.highest(&file).filter(|e| e.size <= MAX_PROFILE).and_then(|e| place.read(&e).ok());
        place.finish();
        if let Some(data) = found {
            return Profile::parse(&String::from_utf8_lossy(&data));
        }
    }
    server.its.profile(&user.name)
}

pub fn store(server: &Server, user: &User, p: &Profile) {
    if let Some((mut place, file)) = drawer(server, user) {
        let who = {
            let n = Name::parse(&user.name, &Name::default());
            Some([n.organization, n.domain, n.object])
        };
        // The guide gives users read, write and add on the drawer, not
        // remove: a profile there is written over, not made again.
        let r = match place.highest(&file) {
            Some(old) => place.replace(&old, p.text().as_bytes()),
            None => place.store_typed(&file, p.text().as_bytes(), crate::xns::filing::tree::now(), who, None),
        };
        place.finish();
        if r.is_ok() {
            return;
        }
    }
    let _ = server.its.save_profile(&user.name, p);
}
