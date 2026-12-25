//! `site` in a browser, which has no connections of this kind: Drongo's
//! library is part of the web pages, its server is not.

use super::{Archive, Museum, Refused};
use std::io::Read;

#[derive(Default)]
pub struct Site;

impl Site {
    pub fn new() -> Site {
        Site
    }
}

impl Museum for Site {
    fn get(&self, _: Archive, _: &str) -> Result<Box<dyn Read>, Refused> {
        Err(Refused::Never("not in a browser".into()))
    }
}
