//! The addresses a service answers on, which an administrator can change
//! while the server runs.

use super::{serve, Answers, Listening};
use std::io;
use std::net::{SocketAddr, TcpListener};
use std::sync::{Arc, Mutex, PoisonError};

/// Where one app is reached: at several addresses with the same sessions,
/// or nowhere while its service is stopped.
#[derive(Default)]
pub struct Door(Mutex<Option<Open>>);

struct Open {
    name: &'static str,
    app: Arc<dyn Answers>,
    places: Vec<Place>,
}

struct Place {
    address: String,
    at: Result<Listening, String>,
}

/// An address, and where it is reached or why it is not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reached {
    pub address: String,
    pub at: Result<SocketAddr, String>,
}

impl Open {
    fn place(&self, address: &str) -> Place {
        self.on(address, TcpListener::bind(address))
    }

    fn on(&self, address: &str, l: io::Result<TcpListener>) -> Place {
        let at = l.and_then(|l| serve(self.name, l, self.app.clone()));
        Place { address: address.to_string(), at: at.map_err(|e| e.to_string()) }
    }

    /// Every one of `addresses`, or the first that can't be had and why.
    fn all(&self, addresses: &[&String]) -> Result<Vec<Place>, String> {
        addresses.iter().map(|a| self.place(a)).map(|p| match &p.at {
            Ok(_) => Ok(p),
            Err(why) => Err(format!("{}: {why}", p.address)),
        }).collect()
    }
}

impl Door {
    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Open>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Serve `app` at `addresses`: one that can't be had leaves the others.
    pub fn open(&self, name: &'static str, addresses: &[String], app: Arc<dyn Answers>) -> Vec<Reached> {
        let mut door = self.lock();
        // What was open lets go of its addresses first.
        *door = None;
        let mut open = Open { name, app, places: Vec::new() };
        open.places = addresses.iter().map(|a| open.place(a)).collect();
        *door = Some(open);
        drop(door);
        self.reached()
    }

    /// Serve `app` where someone already listens for it, each under the
    /// address it was asked for.
    pub fn open_at(&self, name: &'static str, bound: Vec<(String, TcpListener)>, app: Arc<dyn Answers>) -> Vec<Reached> {
        let mut open = Open { name, app, places: Vec::new() };
        open.places = bound.into_iter().map(|(a, l)| open.on(&a, Ok(l))).collect();
        *self.lock() = Some(open);
        self.reached()
    }

    /// Serve at `addresses` from now on, if every one of them can be had;
    /// else nothing changes.  Whoever is logged on stays so, and a request
    /// under way, such as the one that asks for this, is still answered.
    pub fn move_to(&self, addresses: &[String]) -> Result<(), String> {
        let mut door = self.lock();
        let Some(open) = door.as_mut() else { return Ok(()) };
        let (mut stay, go): (Vec<Place>, Vec<Place>) = std::mem::take(&mut open.places).into_iter().partition(|p| p.at.is_ok() && addresses.contains(&p.address));
        let new: Vec<&String> = addresses.iter().filter(|a| !stay.iter().any(|p| p.address == **a)).collect();
        let moved = match open.all(&new) {
            Ok(places) => {
                stay.extend(places);
                Ok(())
            }
            Err(_) => {
                // One address may be part of another: `0.0.0.0` has all of
                // them.  What goes makes room, and comes back if that is
                // not why.
                let before: Vec<String> = go.into_iter().map(|p| p.address).collect();
                match open.all(&new) {
                    Ok(places) => {
                        stay.extend(places);
                        Ok(())
                    }
                    Err(why) => {
                        stay.extend(before.iter().map(|a| open.place(a)));
                        Err(why)
                    }
                }
            }
        };
        open.places = stay;
        moved
    }

    /// Reached nowhere; everyone is logged off.
    pub fn close(&self) {
        *self.lock() = None;
    }

    pub fn reached(&self) -> Vec<Reached> {
        let door = self.lock();
        let places = door.iter().flat_map(|o| &o.places);
        places.map(|p| Reached { address: p.address.clone(), at: p.at.as_ref().map(|l| l.addr).map_err(Clone::clone) }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::http::{Answer, Request, Status};
    use super::super::App;
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpStream;

    struct Hello;

    impl App for Hello {
        fn answer(&self, req: &mut Request) -> io::Result<Answer> {
            let _ = req.whole(10)?;
            Ok(Answer::empty(Status::NO_CONTENT))
        }
    }

    fn free() -> String {
        TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().to_string()
    }

    /// What someone who asked at `address` is told, while `during` happens.
    fn told_during(address: &str, during: impl FnOnce()) -> String {
        let mut c = TcpStream::connect(address).unwrap();
        c.write_all(b"POST / HTTP/1.1\r\nHost: x\r\nContent-Length: 2\r\n\r\n1").unwrap();
        // The app waits for the body's last byte.
        std::thread::sleep(std::time::Duration::from_millis(100));
        during();
        c.write_all(b"2").unwrap();
        let mut said = String::new();
        c.read_to_string(&mut said).unwrap();
        said
    }

    fn answers(address: &str) -> bool {
        TcpStream::connect(address).is_ok()
    }

    #[test]
    fn a_door_is_reached_at_every_address_and_says_why_not_at_another() {
        let (a, b, taken) = (free(), free(), TcpListener::bind("127.0.0.1:0").unwrap());
        let taken = taken.local_addr().map(|t| (t.to_string(), taken)).unwrap();
        let door = Door::default();
        let all = door.open("test", &[a.clone(), taken.0.clone(), b.clone()], Arc::new(Hello));
        assert!(all[0].at.is_ok() && all[1].at.is_err() && all[2].at.is_ok(), "{all:?}");
        assert!(answers(&a) && answers(&b));
        door.close();
        assert!(!answers(&a) && !answers(&b) && door.reached().is_empty());
    }

    #[test]
    fn a_door_moves_only_to_where_it_can_be_and_else_stays() {
        let (a, b) = (free(), free());
        let taken = TcpListener::bind("127.0.0.1:0").unwrap();
        let door = Door::default();
        door.open("test", std::slice::from_ref(&a), Arc::new(Hello));
        assert!(door.move_to(&[b.clone(), taken.local_addr().unwrap().to_string()]).is_err());
        assert!(answers(&a) && !answers(&b));
        door.move_to(std::slice::from_ref(&b)).unwrap();
        assert!(!answers(&a) && answers(&b));
    }

    #[test]
    fn a_door_on_this_computer_opens_to_every_address_on_the_same_port() {
        let a = free();
        let everywhere = a.replace("127.0.0.1", "0.0.0.0");
        let door = Door::default();
        door.open("test", std::slice::from_ref(&a), Arc::new(Hello));
        door.move_to(std::slice::from_ref(&everywhere)).unwrap();
        assert!(answers(&a));
        assert!(door.reached()[0].at.as_ref().is_ok_and(|a| a.ip().is_unspecified()));
        door.move_to(std::slice::from_ref(&a)).unwrap();
        assert!(answers(&a));
    }

    #[test]
    fn a_request_under_way_is_answered_though_its_address_closes() {
        let (a, b) = (free(), free());
        let door = Door::default();
        door.open_at("test", vec![(a.clone(), TcpListener::bind(&a).unwrap())], Arc::new(Hello));
        let said = told_during(&a, || door.move_to(std::slice::from_ref(&b)).unwrap());
        assert!(said.starts_with("HTTP/1.1 204"), "{said:?}");
        assert!(!answers(&a) && answers(&b));
    }
}
