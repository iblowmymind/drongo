//! A client's connection in a browser: the browser's own, to the server
//! the page is from, which passes on what is for another server.

use super::{Answer, Endpoint, Error};
use crate::host;
use std::time::Duration;

#[derive(Default)]
pub struct Wire {}

impl Wire {
    pub async fn post(&mut self, to: &Endpoint, path: &str, body: &str, wait: Duration) -> Result<Answer, Error> {
        let other = if to.address == host::address() { "" } else { &to.address };
        let (status, body) = host::post(path, other, to.idle(), body, wait).await.map_err(Error::Unreachable)?;
        Ok(Answer { status, body })
    }
}
