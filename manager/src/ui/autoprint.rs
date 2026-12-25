//! A printer's default action: each document it finishes from now on is
//! fetched as PDF and printed on this computer, straight to the default
//! printer or through the print dialog (`system_print`). Documents
//! finished before the action was chosen, or before the manager started,
//! are left in the printer's History.

use super::kit::Fetch;
use crate::fleet::Connection;
use crate::model::{Job, JobStatus, Pdf};
use crate::saved::PrinterAction;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::Duration;

/// How often a printer's History is read for new documents.
const EVERY: Duration = Duration::from_secs(5);

/// One printer watched: its History, and the documents already seen.
#[derive(Default)]
struct Watch {
    jobs: Fetch<Vec<Job>>,
    /// None until the first answer, which is only taken as seen.
    seen: Option<BTreeSet<i64>>,
}

/// A document to print: its number, name and how.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Order {
    pub id: i64,
    pub name: String,
    pub action: PrinterAction,
}

/// One server's printers with an action.
#[derive(Default)]
pub struct AutoPrint {
    watches: BTreeMap<String, Watch>,
    queue: VecDeque<Order>,
    fetching: Option<(Order, Fetch<Pdf>)>,
}

/// The documents in `jobs` not in `seen` that finished printing and so
/// have a PDF, in order; all of `jobs` is seen afterwards.
pub fn new_documents(seen: &mut BTreeSet<i64>, jobs: &[Job]) -> Vec<(i64, String)> {
    let mut out: Vec<(i64, String)> = jobs.iter().filter(|j| !seen.contains(&j.id) && matches!(j.status, JobStatus::Completed | JobStatus::CompletedWithWarnings)).map(|j| (j.id, j.name.clone())).collect();
    out.sort();
    seen.extend(jobs.iter().map(|j| j.id));
    out
}

impl AutoPrint {
    /// Watch the printers that have an action, fetch and print what they
    /// finish; notes on what was printed or why not.
    pub fn pump(&mut self, conn: &mut Connection, actions: Option<&BTreeMap<String, PrinterAction>>) -> Vec<Result<String, String>> {
        let mut notes = Vec::new();
        let wanted: BTreeMap<&String, PrinterAction> = actions.into_iter().flatten().filter(|(_, a)| **a != PrinterAction::None).map(|(p, a)| (p, *a)).collect();
        // A printer whose action went back to None stops being watched;
        // choosing one again starts from its History as it is then.
        self.watches.retain(|p, _| wanted.contains_key(p));
        for (printer, action) in &wanted {
            let w = self.watches.entry((*printer).clone()).or_default();
            w.jobs.keep_fresh(conn, "print.jobs", json!({"printer": printer, "done": true}), EVERY);
            let Some(Ok(jobs)) = &w.jobs.value else { continue };
            match &mut w.seen {
                None => w.seen = Some(jobs.iter().map(|j| j.id).collect()),
                Some(seen) => {
                    for (id, name) in new_documents(seen, jobs) {
                        self.queue.push_back(Order { id, name, action: *action });
                    }
                }
            }
        }
        if let Some((order, mut f)) = self.fetching.take() {
            if f.poll(conn) {
                notes.push(match f.value.take() {
                    Some(Ok(pdf)) => print_pdf(&pdf, order.action == PrinterAction::Dialog),
                    Some(Err(e)) => Err(t!("autoprint-failed", name = order.name, error = e)),
                    None => Err(t!("autoprint-failed", name = order.name, error = t!("autoprint-no-answer"))),
                });
            } else {
                self.fetching = Some((order, f));
            }
        }
        if self.fetching.is_none() {
            if let Some(order) = self.queue.pop_front() {
                let mut f = Fetch::default();
                f.request(conn, "print.document.pdf", json!({"id": order.id}));
                self.fetching = Some((order, f));
            }
        }
        notes
    }
}

/// Save a document's PDF in the print folder and print it; what happened.
pub fn print_pdf(pdf: &Pdf, dialog: bool) -> Result<String, String> {
    let fail = |e: String| t!("autoprint-failed", name = pdf.name, error = e);
    let dir = crate::system_print::folder().map_err(fail)?;
    let stem = pdf.name.strip_suffix(".pdf").unwrap_or(&pdf.name);
    let path = super::kit::save_in(&dir, &format!("{stem}.pdf"), &pdf.pdf, None).map_err(fail)?;
    crate::system_print::print(&path, dialog).map_err(fail)?;
    Ok(if dialog { t!("autoprint-dialog-opened", name = pdf.name) } else { t!("autoprint-printed", name = pdf.name) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(id: i64, status: JobStatus) -> Job {
        Job { id, name: format!("Doc {id}"), sender: "Alice Ames:PARC:Xerox".into(), submitted: 0, status, message: String::new(), pages: 1, copies: 1, priority: crate::model::Priority::Normal }
    }

    #[test]
    fn only_documents_finished_since_the_last_look_and_with_a_pdf_are_printed() {
        let mut seen: BTreeSet<i64> = [1, 2].into();
        let jobs = [job(1, JobStatus::Completed), job(2, JobStatus::Completed), job(4, JobStatus::CompletedWithWarnings), job(3, JobStatus::Completed), job(5, JobStatus::Aborted)];
        assert_eq!(new_documents(&mut seen, &jobs), vec![(3, "Doc 3".to_string()), (4, "Doc 4".to_string())]);
        assert!(new_documents(&mut seen, &jobs).is_empty(), "each is printed once");
        assert!(seen.contains(&5), "an aborted document is seen, never printed");
    }
}
