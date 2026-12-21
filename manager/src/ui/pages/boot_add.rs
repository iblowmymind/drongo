//! Adding boot mappings of files on the File Service that belong to no
//! preset: one line a file, each with its machine, kind and number.

use super::super::kit;
use super::super::{icons, style, widgets};
use super::boot::{chosen_or_prompt, is_xns_hardware, kind_label, number_text, MappingForm, HARDWARE, KINDS};
use crate::model::BootEntry;
use eframe::egui::{self, RichText};

#[derive(Default)]
pub struct Form {
    rows: Vec<MappingForm>,
}

/// A number asked for by one kind of machine: XNS or Pup, and itself.
type Key = (bool, u64);

impl Form {
    /// Add a line for each file not on one yet.
    pub fn add(&mut self, paths: Vec<String>) {
        for path in paths {
            if !self.rows.iter().any(|r| r.path == path) {
                self.rows.push(MappingForm { path, ..MappingForm::default() });
            }
        }
    }

    fn keys(&self) -> Vec<Key> {
        self.rows.iter().filter_map(|r| Some((is_xns_hardware(&r.hardware), r.ready()?))).collect()
    }

    /// A number two lines have.
    fn twice(&self) -> Option<Key> {
        let keys = self.keys();
        keys.iter().enumerate().find(|(n, k)| keys.iter().skip(n + 1).any(|x| x == *k)).map(|(_, k)| *k)
    }

    /// The mappings with their numbers, once every line is complete.
    pub(super) fn ready(&self) -> Option<Vec<(MappingForm, u64)>> {
        if self.rows.is_empty() || self.twice().is_some() {
            return None;
        }
        self.rows.iter().map(|r| Some((r.clone(), r.ready()?))).collect()
    }

    /// The lines; true when more files are asked for.
    pub fn show(&mut self, ui: &mut egui::Ui, mapped: &[BootEntry]) -> bool {
        let mut remove = None;
        let mut machine_for_all = None;
        let several = self.rows.len() > 1;
        egui::ScrollArea::vertical().max_height(360.).auto_shrink([false, true]).show(ui, |ui| {
            egui::Grid::new("boot-add-files").num_columns(5).spacing([style::GAP, 6.]).show(ui, |ui| {
                for title in [t!("boot-col-file"), t!("boot-col-machine"), t!("boot-col-type"), t!("boot-col-number")] {
                    widgets::quiet(ui, RichText::new(title).small());
                }
                ui.end_row();
                for (n, r) in self.rows.iter_mut().enumerate() {
                    ui.add_sized([310., style::CONTROL], widgets::text_edit(&mut r.path));
                    egui::ComboBox::from_id_salt(("boot-add-machine", n)).width(110.).selected_text(chosen_or_prompt(&r.hardware, r.hardware.clone())).show_ui(ui, |ui| {
                        for h in HARDWARE {
                            ui.selectable_value(&mut r.hardware, (*h).to_string(), *h);
                        }
                    });
                    egui::ComboBox::from_id_salt(("boot-add-kind", n)).width(96.).selected_text(chosen_or_prompt(&r.kind, kind_label(&r.kind))).show_ui(ui, |ui| {
                        for k in KINDS {
                            ui.selectable_value(&mut r.kind, (*k).to_string(), kind_label(k));
                        }
                    });
                    let hint = if is_xns_hardware(&r.hardware) { "AA000200H" } else { "3110B" };
                    ui.add_sized([130., style::CONTROL], widgets::text_edit(&mut r.number).hint_text(hint));
                    if widgets::icon_button(ui, icons::Icon::Cross, false, &t!("boot-add-remove-line")).clicked() {
                        remove = Some(n);
                    }
                    ui.end_row();
                }
            });
        });
        let mut more = false;
        ui.horizontal(|ui| {
            more = ui.button(t!("boot-add-more")).clicked();
            if several {
                ui.menu_button(t!("boot-add-machine-for-all"), |ui| {
                    for h in HARDWARE {
                        if widgets::menu_item(ui, *h, true).clicked() {
                            machine_for_all = Some(*h);
                        }
                    }
                });
            }
        });
        if let Some(h) = machine_for_all {
            self.rows.iter_mut().for_each(|r| r.hardware = h.to_string());
        }
        if let Some(n) = remove {
            self.rows.remove(n);
        }
        self.warnings(ui, mapped);
        more
    }

    fn warnings(&self, ui: &mut egui::Ui, mapped: &[BootEntry]) {
        for r in &self.rows {
            r.warnings(ui);
        }
        let shown = |(xns, n): Key| if xns { kit::boot_number(n) } else { format!("{n:o}B") };
        if let Some(k) = self.twice() {
            widgets::warning(ui, &t!("boot-add-number-twice", number = shown(k)));
        }
        let keys = self.keys();
        for e in mapped.iter().filter(|e| keys.contains(&(e.xns, e.number)) && !self.rows.iter().any(|r| r.path.trim() == e.name)) {
            kit::state(ui, Some(style::amber(ui.visuals())), &t!("boot-add-replaces", number = number_text(e), file = &e.name));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(path: &str, hardware: &str, number: &str) -> MappingForm {
        MappingForm { path: path.into(), hardware: hardware.into(), kind: "Boot".into(), number: number.into() }
    }

    #[test]
    fn files_are_added_only_once_every_line_is_complete_and_no_number_is_on_two() {
        let mut f = Form::default();
        assert!(f.ready().is_none());
        f.add(vec!["[V]<D>a".into(), "[V]<D>b".into(), "[V]<D>a".into()]);
        assert_eq!(f.rows.len(), 2, "a file has one line");
        f.rows = vec![line("[V]<D>a", "Alto", "10B"), line("[V]<D>b", "Alto", "")];
        assert!(f.ready().is_none(), "a line without a number");
        f.rows = vec![line("[V]<D>a", "Alto", "10B"), line("[V]<D>b", "Dolphin", "0x8")];
        assert!(f.ready().is_none() && f.twice() == Some((false, 8)), "both are Pup number 10B");
        f.rows = vec![line("[V]<D>a", "Alto", "10B"), line("[V]<D>b", "DLion", "0x8")];
        assert_eq!(f.ready().map(|v| v.iter().map(|(_, n)| *n).collect()), Some(vec![8, 8]), "an XNS and a Pup number are apart");
    }
}
