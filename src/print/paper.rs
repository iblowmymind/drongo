//! The sizes of paper: those a printer's output is made for, and those a
//! Print Service offers.

/// A sheet size in PDF points (1/72 inch), portrait.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paper {
    pub name: &'static str,
    pub width: f32,
    pub height: f32,
}

impl Paper {
    pub const LETTER: Paper = Paper { name: "Letter", width: 612.0, height: 792.0 };
    pub const LEGAL: Paper = Paper { name: "Legal", width: 612.0, height: 1008.0 };
    pub const A4: Paper = Paper { name: "A4", width: 595.28, height: 841.89 };
    pub const A3: Paper = Paper { name: "A3", width: 841.89, height: 1190.55 };
    pub const LEDGER: Paper = Paper { name: "Ledger", width: 792.0, height: 1224.0 };
    pub const B4: Paper = Paper { name: "B4", width: 728.5, height: 1031.8 };

    pub const ALL: [Paper; 6] = [Paper::LETTER, Paper::LEGAL, Paper::A4, Paper::A3, Paper::LEDGER, Paper::B4];

    pub fn by_name(name: &str) -> Option<Paper> {
        Paper::ALL.into_iter().find(|p| p.name.eq_ignore_ascii_case(name.trim()))
    }

    /// Every size a Print Service offers, by the names SDS 14's Print
    /// Service gives them.  The first 35 are Printing's known sizes in
    /// the order KnownPaperSize numbers them, from 1.
    pub const KNOWN: [Paper; 42] = [
        Paper::LETTER,
        Paper::LEGAL,
        Paper::mm("A0", 841.0, 1189.0),
        Paper::mm("A1", 594.0, 841.0),
        Paper::mm("A2", 420.0, 594.0),
        Paper::A3,
        Paper::A4,
        Paper::mm("A5", 148.0, 210.0),
        Paper::mm("A6", 105.0, 148.0),
        Paper::mm("A7", 74.0, 105.0),
        Paper::mm("A8", 52.0, 74.0),
        Paper::mm("A9", 37.0, 52.0),
        Paper::mm("A10", 26.0, 37.0),
        Paper::mm("ISO B0", 1000.0, 1414.0),
        Paper::mm("ISO B1", 707.0, 1000.0),
        Paper::mm("ISO B2", 500.0, 707.0),
        Paper::mm("ISO B3", 353.0, 500.0),
        Paper::mm("ISO B4", 250.0, 353.0),
        Paper::mm("ISO B5", 176.0, 250.0),
        Paper::mm("ISO B6", 125.0, 176.0),
        Paper::mm("ISO B7", 88.0, 125.0),
        Paper::mm("ISO B8", 62.0, 88.0),
        Paper::mm("ISO B9", 44.0, 62.0),
        Paper::mm("ISO B10", 31.0, 44.0),
        Paper::mm("JIS B0", 1030.0, 1456.0),
        Paper::mm("JIS B1", 728.0, 1030.0),
        Paper::mm("JIS B2", 515.0, 728.0),
        Paper::mm("JIS B3", 364.0, 515.0),
        Paper::mm("JIS B4", 257.0, 364.0),
        Paper::mm("JIS B5", 182.0, 257.0),
        Paper::mm("JIS B6", 128.0, 182.0),
        Paper::mm("JIS B7", 91.0, 128.0),
        Paper::mm("JIS B8", 64.0, 91.0),
        Paper::mm("JIS B9", 45.0, 64.0),
        Paper::mm("JIS B10", 32.0, 45.0),
        Paper::inches("Executive", 7.25, 10.5),
        Paper::inches("Com-10", 4.125, 9.5),
        Paper::inches("Monarch", 3.875, 7.5),
        Paper::mm("C5", 162.0, 229.0),
        Paper::mm("DL", 110.0, 220.0),
        Paper::inches("Legal 13", 8.5, 13.0),
        Paper::inches("B", 11.0, 17.0),
    ];

    /// How many of `KNOWN` Printing has a number for.
    const NUMBERED: usize = 35;
    /// The name of a sheet given by its own width and length.
    const OTHER: &str = "Other";
    /// The least and most a sheet measures either way, in millimeters.
    const LIMITS: std::ops::RangeInclusive<f32> = 25.0..=1500.0;

    const fn mm(name: &'static str, width: f32, height: f32) -> Paper {
        Paper { name, width: width * 72.0 / 25.4, height: height * 72.0 / 25.4 }
    }

    const fn inches(name: &'static str, width: f32, height: f32) -> Paper {
        Paper { name, width: width * 72.0, height: height * 72.0 }
    }

    /// A sheet of its own size, in millimeters.
    pub fn other(width: f32, height: f32) -> Option<Paper> {
        (Self::LIMITS.contains(&width) && Self::LIMITS.contains(&height)).then(|| Paper::mm(Self::OTHER, width, height))
    }

    /// Its width and length in millimeters.
    pub fn millimeters(&self) -> (f32, f32) {
        (self.width * 25.4 / 72.0, self.height * 25.4 / 72.0)
    }

    /// Its KnownPaperSize (Printing3.cr), if it has one.
    pub fn number(&self) -> Option<u16> {
        Paper::KNOWN[..Self::NUMBERED].iter().position(|p| p.name == self.name).map(|i| i as u16 + 1)
    }

    pub fn from_number(n: u16) -> Option<Paper> {
        Paper::KNOWN[..Self::NUMBERED].get(usize::from(n).checked_sub(1)?).copied()
    }

    /// As it is kept and typed: its name, or width x length in
    /// millimeters.
    pub fn code(&self) -> String {
        if self.name == Self::OTHER {
            let (w, h) = self.millimeters();
            format!("{}x{}", tenths(w), tenths(h))
        } else {
            self.name.to_string()
        }
    }

    /// The sheet `code` or a person names.
    pub fn parse(s: &str) -> Option<Paper> {
        let s = s.trim();
        let name = s.strip_prefix("US ").unwrap_or(s);
        Paper::KNOWN.into_iter().find(|p| p.name.eq_ignore_ascii_case(name)).or_else(|| {
            let (w, h) = s.split_once(['x', 'X'])?;
            Paper::other(w.trim().parse().ok()?, h.trim().parse().ok()?)
        })
    }

    /// As the Print Service shows it: "A4", or "Other, 100 X 200
    /// millimeters".
    pub fn text(&self) -> String {
        if self.name == Self::OTHER {
            let (w, h) = self.millimeters();
            format!("Other, {} X {} millimeters", tenths(w), tenths(h))
        } else {
            self.name.to_string()
        }
    }

    /// The sheet nearest to `width` x `height` inches.
    pub fn nearest(width_in: f32, height_in: f32) -> Paper {
        let (w, h) = (width_in * 72.0, height_in * 72.0);
        let (w, h) = if w > h { (h, w) } else { (w, h) };
        Paper::ALL
            .into_iter()
            .min_by(|a, b| {
                let da = (a.width - w).abs() + (a.height - h).abs();
                let db = (b.width - w).abs() + (b.height - h).abs();
                da.partial_cmp(&db).unwrap()
            })
            .unwrap()
    }
}

/// A measure to a tenth, the tenth left out when there is none.
fn tenths(v: f32) -> String {
    let t = (v * 10.0).round() / 10.0;
    format!("{t}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_paper_size_reads_back_as_it_is_kept_and_has_its_printing_number() {
        for p in Paper::KNOWN {
            assert_eq!(Paper::parse(&p.code()), Some(p));
        }
        for n in 1..=35 {
            assert_eq!(Paper::from_number(n).and_then(|p| p.number()), Some(n));
        }
        assert_eq!([Paper::LETTER, Paper::LEGAL, Paper::A3, Paper::A4].map(|p| p.number()), [Some(1), Some(2), Some(6), Some(7)]);
        assert_eq!((Paper::from_number(0), Paper::from_number(36)), (None, None));
    }

    #[test]
    fn a_sheet_of_its_own_size_is_kept_in_millimeters_within_what_a_printer_takes() {
        let p = Paper::parse("100x215.9").unwrap();
        assert_eq!((p.code().as_str(), p.text().as_str(), p.number()), ("100x215.9", "Other, 100 X 215.9 millimeters", None));
        assert_eq!(Paper::parse(&p.code()), Some(p));
        assert_eq!((Paper::parse("5x100"), Paper::parse("100x9999"), Paper::parse("NaNx100")), (None, None, None));
    }
}
