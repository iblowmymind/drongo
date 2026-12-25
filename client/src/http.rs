//! The calls over HTTP, by the manager's client: a program's own
//! connections, or the browser's.

use crate::link::{BrandPicture, Call, Problem, Wire};
use drongo_manager::client::{Client, Endpoint, Error, FaultKind};
use drongo_manager::host::{self, Heard, Inbox, Instant, Outbox};
use eframe::egui;
use serde_json::{json, Value};
use std::sync::mpsc;
use std::time::Duration;

/// How many calls are out at once, besides files.
const LANES: usize = 3;

type Answered = (u64, Result<Value, Problem>);

/// A server's address.  Files go one after another in a lane of their
/// own, so that nothing else waits behind a long one.
pub struct Http {
    endpoint: Endpoint,
    files: Outbox<(u64, Call)>,
    lanes: Vec<Outbox<(u64, Call)>>,
    next: usize,
    came: mpsc::Receiver<Answered>,
    ctx: egui::Context,
}

impl Http {
    pub fn new(ctx: &egui::Context, address: &str) -> Http {
        let endpoint = Endpoint::of_app(address, drongo::client::http::COOKIE);
        let (tx, came) = mpsc::channel();
        let lane = |n: usize| {
            let (to, from) = host::channel();
            let (client, tx, ctx) = (Client::new(endpoint.clone()), tx.clone(), ctx.clone());
            // Without it, a call is answered with nothing and the page
            // says the server does not answer.
            if let Err(e) = host::spawn(format!("client {n}"), move || Box::pin(work(client, from, tx, ctx))) {
                eprintln!("drongo-client: {e}");
            }
            to
        };
        let files = lane(0);
        let lanes = (1..=LANES).map(lane).collect();
        Http { endpoint, files, lanes, next: 0, came, ctx: ctx.clone() }
    }
}

impl Wire for Http {
    fn ask(&mut self, id: u64, call: Call) {
        let file = matches!(call, Call::Method("files.download" | "files.upload" | "files.copy" | "files.move" | "mail.attachment" | "print.copy", _));
        self.next += 1;
        let lane = if file { Some(&self.files) } else { self.lanes.get(self.next % LANES) };
        if let Some(lane) = lane {
            lane.send((id, call));
        }
    }

    fn answers(&mut self) -> Vec<Answered> {
        if self.ctx.input(|i| !i.events.is_empty()) {
            self.endpoint.touch();
        }
        self.came.try_iter().collect()
    }
}

/// Answer calls until the window closes.
async fn work(mut client: Client, mut from: Inbox<(u64, Call)>, to: mpsc::Sender<Answered>, ctx: egui::Context) {
    loop {
        let (id, call) = match from.next(Instant::now() + Duration::from_secs(60)).await {
            Heard::Got(t) => t,
            Heard::Late => continue,
            Heard::Closed => return,
        };
        let answer = answer(&mut client, call).await;
        if to.send((id, answer)).is_err() {
            return;
        }
        ctx.request_repaint();
    }
}

async fn answer(client: &mut Client, call: Call) -> Result<Value, Problem> {
    let r = match call {
        Call::LogOn { name, password } => client.log_on(&name, &password).await.map(|()| Value::Null),
        Call::LogOff => client.log_off().await.map(|()| Value::Null),
        Call::Appearance => client.ask("appearance", Value::Null).await,
        Call::Picture(which) => {
            let which = match which {
                BrandPicture::Logo => "logo",
                BrandPicture::Background => "background",
            };
            client.ask("picture", json!({"which": which})).await
        }
        Call::Method(name, params) => client.ask(name, params).await,
    };
    r.map_err(|e| match e {
        Error::Unreachable(_) => Problem::Unreachable,
        Error::LoggedOff(_) => Problem::LoggedOff,
        Error::Refused { status: 401, .. } => Problem::WrongPassword,
        Error::Refused { why, .. } => Problem::TooMany(why),
        Error::Protocol(_) => Problem::NotUnderstood,
        Error::Fault(f) if f.kind == FaultKind::Refused => Problem::Refused(f.message),
        Error::Fault(_) => Problem::NotUnderstood,
    })
}
