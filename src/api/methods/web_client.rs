//! The web client's methods: whether and where it is served, how it looks
//! to everyone, and the screen fonts its documents are drawn with.

use super::more::payload;
use super::{bad, base64, refused, Call, Fault};
use crate::client::http::Door;
use crate::client::store::{Appearance, Picture, Refused, MAX_FONTS};
use crate::prefix::profile::{self, Kind, SERVER};
use serde_json::{json, Value};
use xerox_documents::store::{Content, Pictures, StoreError};

type Answer = Result<Value, Fault>;

/// The profile entry with its address.
const ADDRESS: &str = "Web Client Address";

fn said(r: Refused) -> Fault {
    match r {
        Refused::Name => bad("The name is up to 60 characters."),
        Refused::Theme => bad("\"theme\" is a ready theme's name, or {light, dark} with colors as #RRGGBB"),
        Refused::NotAPicture => refused("That is not a PNG or JPEG picture."),
        Refused::PictureTooLarge => refused("A picture is at most 4 MB and 4096 pixels on a side."),
        Refused::Preferences => bad("Those are no preferences."),
        Refused::OutOfTurn => refused("Its parts did not come in order."),
        Refused::Failed => refused("It could not be saved."),
    }
}

pub fn status(c: &Call) -> Answer {
    let web = &c.server.web;
    let mut v = web.appearance().json();
    if let Some(o) = v.as_object_mut() {
        o.insert("on".into(), json!(web.on()));
        o.insert("address".into(), json!(c.server.profile(SERVER, ADDRESS)));
        o.insert("listening".into(), json!(c.server.web_door.at().map(|a| a.to_string())));
        o.insert("logo".into(), json!(web.picture_stamp(Picture::Logo)));
        o.insert("background".into(), json!(web.picture_stamp(Picture::Background)));
    }
    Ok(v)
}

pub fn serve(c: &Call) -> Answer {
    if let Some(address) = c.params.get("address") {
        let address = profile::check(Kind::Address, address.as_str().unwrap_or_default()).map_err(bad)?;
        let entry = profile::entries(SERVER).find(|e| e.entry == ADDRESS).ok_or_else(|| refused("There is no address."))?;
        let was = c.server.profile(SERVER, ADDRESS);
        if address != was {
            c.server.set_profile(entry, &address).map_err(refused)?;
            if let (true, Err(e)) = (c.server.web.on(), Door::open(c.server)) {
                // Where it was it is reached again.
                c.server.set_profile(entry, &was).map_err(refused)?;
                let _ = Door::open(c.server);
                return Err(refused(format!("The web client can't be reached at {address} ({e}).")));
            }
        }
    }
    if let Some(on) = c.flag("on")? {
        c.server.web.set_on(on).map_err(said)?;
        if let Err(e) = Door::open(c.server) {
            c.server.web.set_on(false).map_err(said)?;
            return Err(refused(format!("The web client can't be reached at its address ({e}).")));
        }
    }
    status(c)
}

pub fn appearance_set(c: &Call) -> Answer {
    c.server.web.set_appearance(&Appearance::parse(c.params).map_err(said)?).map_err(said)?;
    status(c)
}

fn which(c: &Call) -> Result<Picture, Fault> {
    Picture::parse(c.text("which")?).ok_or_else(|| bad("\"which\" is logo or background"))
}

pub fn picture(c: &Call) -> Answer {
    Ok(json!({"data": c.server.web.picture(which(c)?).map(|b| base64(&b))}))
}

pub fn picture_set(c: &Call) -> Answer {
    let bytes = match c.params.get("data") {
        None | Some(Value::Null) => None,
        Some(_) => Some(payload(c, "data")?),
    };
    c.server.web.set_picture(which(c)?, bytes.as_deref()).map_err(said)?;
    status(c)
}

pub fn fonts(c: &Call) -> Answer {
    let web = &c.server.web;
    let installed: Vec<Value> = web
        .fonts
        .list()
        .into_iter()
        .map(|f| {
            let (bytes, added) = web.font_file(&f.name);
            let mut v = match f.content {
                Content::Fonts(x) => {
                    json!({"families": x.families, "sizes": x.sizes, "styles": x.styles.iter().map(ToString::to_string).collect::<Vec<_>>(), "borrowed": x.pictures == Pictures::Borrowed})
                }
                Content::Dictionary(language) => json!({ "language": language }),
            };
            if let Some(o) = v.as_object_mut() {
                o.extend([("name".into(), json!(f.name)), ("bytes".into(), json!(bytes)), ("added".into(), json!(added))]);
            }
            v
        })
        .collect();
    let missing: Vec<Value> = web.missing().into_iter().map(|m| json!({"family": m.family, "size": m.size, "style": m.style.to_string()})).collect();
    Ok(json!({"installed": installed, "missing": missing}))
}

pub fn font_add(c: &Call) -> Answer {
    let data = payload(c, "data")?;
    let at = c.number("at")?.unwrap_or(0);
    let size = c.number("size")?.unwrap_or(data.len() as u64);
    if size > MAX_FONTS {
        return Err(refused(format!("That is more than {} MB.", MAX_FONTS >> 20)));
    }
    let Some(whole) = c.server.web.take_part(&c.caller.name, at, size, &data).map_err(said)? else { return Ok(Value::Null) };
    let added = c.server.web.install_fonts(&whole).map_err(|e| match e {
        StoreError::NothingFound => refused("There are no screen fonts in it."),
        e @ (StoreError::NoSuchFile | StoreError::Io(_)) => refused(e.to_string()),
    })?;
    Ok(json!({"fonts": added.fonts, "dictionaries": added.dictionaries, "known": added.known}))
}

pub fn font_delete(c: &Call) -> Answer {
    c.server.web.fonts.remove(c.text("name")?).map_err(|e| refused(e.to_string()))?;
    Ok(Value::Null)
}
