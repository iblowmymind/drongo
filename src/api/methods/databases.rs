//! What is wrong with the server's own databases, for the Manager's alarms,
//! and putting a damaged one back (`crate::maintenance`).

use super::{refused, Call, Fault};
use crate::maintenance::request;
use serde_json::{json, Value};

pub(super) fn status(c: &Call) -> Result<Value, Fault> {
    let t = c.server.database_trouble(crate::store::now_unix());
    let damaged: Vec<Value> = t.damaged.iter().map(|d| json!({"title": d.database.title, "path": d.database.path, "copy": d.copy, "waits": d.waits})).collect();
    let mended: Vec<Value> = t.mended.iter().map(|(d, copy)| json!({"title": d.title, "path": d.path, "copy": copy})).collect();
    Ok(json!({"damaged": damaged, "unsaved": t.unsaved.map(|u| json!({"why": u.why, "last": u.last})), "mended": mended}))
}

pub(super) fn restore(c: &Call) -> Result<Value, Fault> {
    let r = request(&c.server.prefix.root, c.text("database")?, crate::store::now_unix()).map_err(refused)?;
    for i in &r.items {
        c.server.log("Management", &format!("{} asked for the {} database to be put back when the server next starts.", c.caller.name, i.database.title));
    }
    Ok(Value::Null)
}
