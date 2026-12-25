//! A program's requests to a server, with the session it holds.

use super::{Answer, Endpoint, Error};
use drongo::web::call::{Connection, Problem};
use drongo::web::sessions::IDLE_HEADER;
use std::time::Duration;

#[derive(Default)]
pub struct Wire(Connection);

impl Wire {
    /// POST a body and return the answer.
    #[expect(clippy::unused_async, reason = "a browser's waits")]
    pub async fn post(&mut self, to: &Endpoint, path: &str, body: &str, wait: Duration) -> Result<Answer, Error> {
        let idle = to.idle().to_string();
        let cookie = to.session().id.as_ref().map(|id| format!("{}={id}", to.cookie));
        let mut headers = vec![(IDLE_HEADER, idle.as_str())];
        headers.extend(cookie.as_deref().map(|c| ("Cookie", c)));
        let a = self.0.post(&to.address, path, &headers, body.as_bytes(), wait).map_err(|p| Error::Unreachable(in_words(&p)))?;
        if let Some(id) = a.cookie(to.cookie) {
            to.session().id = Some(id.to_string()).filter(|id| !id.is_empty());
        }
        Ok(Answer { status: a.status, body: a.body })
    }
}

fn in_words(p: &Problem) -> String {
    match p {
        Problem::Io(e) => e.to_string(),
        Problem::NoHost => t!("connection-error-no-host"),
        Problem::Closed => t!("connection-error-closed"),
        Problem::NotHttp => t!("connection-error-not-http"),
        Problem::TooLong => t!("connection-error-too-long"),
    }
}
