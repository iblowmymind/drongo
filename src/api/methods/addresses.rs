//! Where the services people reach over HTTP or Telnet answer.

use super::{bad, refused, Call, Fault};
use crate::prefix::profile::{self, Kind, ADDRESSES};
use serde_json::{json, Value};

pub fn list(c: &Call) -> Result<Value, Fault> {
    let service = c.service()?;
    let entries = c.server.addresses(service).into_iter().map(|(entry, places)| {
        let places: Vec<Value> = places
            .into_iter()
            .map(|p| {
                let (at, error) = p.at.map_or((None, None), |r| r.map_or_else(|e| (None, Some(e)), |a| (Some(a.to_string()), None)));
                json!({"address": p.address, "at": at, "error": error})
            })
            .collect();
        json!({"entry": entry, "addresses": places})
    });
    Ok(entries.collect())
}

pub fn set(c: &Call) -> Result<Value, Fault> {
    let service = c.service()?;
    let entry = c.text_or("entry", ADDRESSES)?;
    let e = profile::entries(service.name()).find(|e| e.entry == entry && e.kind == Kind::Addresses).ok_or_else(|| refused("That service has no such addresses."))?;
    let list = c.params.get("addresses").and_then(Value::as_array).ok_or_else(|| bad("\"addresses\" is a list of host:port"))?;
    let list = list.iter().map(|a| a.as_str().ok_or_else(|| bad("\"addresses\" is a list of host:port"))).collect::<Result<Vec<_>, _>>()?;
    let value = profile::check(e.kind, &list.join(", ")).map_err(refused)?;
    c.server.set_profile(e, &value).map_err(refused)?;
    self::list(c)
}
