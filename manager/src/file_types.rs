//! NS file types: their names, the PC file suffixes GlobalView's
//! Convert From MSWindows gives each, and the types the desktop opens
//! like folders (ShowInsides).
//!
//! The numbers come from the Fuji Xerox GlobalView 2.3 Mesa sources
//! (NSAssignedTypes, StarFileTypes, BWSFileTypes and the applications
//! that define their own) and from GlobalView's conversion table.

/// Every type with a name, by number: the name's message id.
pub const NAMES: &[(u64, &str)] = &[
    (0, t_id!("file-type-unspecified")),
    (1, t_id!("file-type-folder")),
    (2, t_id!("file-type-text")),
    (3, t_id!("file-type-compressed-file")),
    (4, t_id!("file-type-empty-file")),
    (5, t_id!("file-type-mail")),
    (4097, t_id!("file-type-catalog")),
    (4098, t_id!("file-type-file-drawer")),
    (4101, t_id!("file-type-binary-file")),
    (4102, t_id!("file-type-press-file")),
    (4224, t_id!("file-type-floppy-device")),
    (4225, t_id!("file-type-network-in-basket")),
    (4226, t_id!("file-type-bravo-text")),
    (4298, t_id!("file-type-printer-font")),
    (4352, t_id!("file-type-desktop")),
    (4353, t_id!("file-type-document")),
    (4354, t_id!("file-type-foreign-document")),
    (4355, t_id!("file-type-in-basket")),
    (4356, t_id!("file-type-directory")),
    (4357, t_id!("file-type-message-queue")),
    (4358, t_id!("file-type-network-receiver")),
    (4359, t_id!("file-type-network-sender")),
    (4360, t_id!("file-type-out-basket")),
    (4361, t_id!("file-type-interpress-master")),
    (4362, t_id!("file-type-print-format-folder")),
    (4363, t_id!("file-type-pseudo-file-drawer")),
    (4364, t_id!("file-type-os6-receiver")),
    (4365, t_id!("file-type-record-file")),
    (4366, t_id!("file-type-record-processing")),
    (4367, t_id!("file-type-os6-sender")),
    (4368, t_id!("file-type-tty-terminal")),
    (4369, t_id!("file-type-3270-terminal")),
    (4370, t_id!("file-type-floppy-disk")),
    (4371, t_id!("file-type-printer")),
    (4372, t_id!("file-type-error-folder")),
    (4373, t_id!("file-type-form-folder")),
    (4374, t_id!("file-type-remote-container")),
    (4375, t_id!("file-type-japanese-dictionary")),
    (4376, t_id!("file-type-japanese-dictionary-folder")),
    (4377, t_id!("file-type-japanese-statistics")),
    (4378, t_id!("file-type-voice-box")),
    (4379, t_id!("file-type-reference")),
    (4380, t_id!("file-type-converter")),
    (4381, t_id!("file-type-spreadsheet")),
    (4382, t_id!("file-type-9750-terminal")),
    (4383, t_id!("file-type-spelling-dictionary")),
    (4384, t_id!("file-type-lexicon-folder")),
    (4385, t_id!("file-type-user-profile")),
    (4386, t_id!("file-type-application-loader")),
    (4387, t_id!("file-type-application-folder")),
    (4388, t_id!("file-type-simple-record-file")),
    (4389, t_id!("file-type-layout-view")),
    (4390, t_id!("file-type-local-devices-divider")),
    (4391, t_id!("file-type-emulators-divider")),
    (4392, t_id!("file-type-tty-emulation-divider")),
    (4393, t_id!("file-type-3270-emulation-divider")),
    (4394, t_id!("file-type-workstation-divider")),
    (4395, t_id!("file-type-user-information-divider")),
    (4396, t_id!("file-type-file-server")),
    (4397, t_id!("file-type-9750-emulation-divider")),
    (4398, t_id!("file-type-network-management-divider")),
    (4399, t_id!("file-type-catalogs")),
    (4400, t_id!("file-type-user-divider")),
    (4401, t_id!("file-type-user")),
    (4402, t_id!("file-type-domain-divider")),
    (4403, t_id!("file-type-organization-divider")),
    (4404, t_id!("file-type-domain")),
    (4405, t_id!("file-type-filing-divider")),
    (4406, t_id!("file-type-printing-divider")),
    (4407, t_id!("file-type-wastebasket")),
    (4408, t_id!("file-type-office-aids-divider")),
    (4409, t_id!("file-type-description-file")),
    (4410, t_id!("file-type-pc-emulator")),
    (4411, t_id!("file-type-virtual-floppy")),
    (4412, t_id!("file-type-emulated-rigid-disk")),
    (4413, t_id!("file-type-instance-data")),
    (4414, t_id!("file-type-system-file")),
    (4415, t_id!("file-type-root")),
    (4416, t_id!("file-type-in-basket-with-new-mail")),
    (4417, t_id!("file-type-mail-folder")),
    (4418, t_id!("file-type-message-file")),
    (4419, t_id!("file-type-message-master-creation-tool")),
    (4420, t_id!("file-type-message-runtime-creation-tool")),
    (4421, t_id!("file-type-message-master-file-editor")),
    (4422, t_id!("file-type-emulated-rigid-disk-icon")),
    (4423, t_id!("file-type-system-application")),
    (4424, t_id!("file-type-applizer-tool")),
    (4425, t_id!("file-type-typing-aid-divider")),
    (4426, t_id!("file-type-pc-emulation-divider")),
    (4427, t_id!("file-type-reference-icon")),
    (4428, t_id!("file-type-canvas")),
    (4429, t_id!("file-type-broken-document")),
    (4430, t_id!("file-type-data-catalog")),
    (4431, t_id!("file-type-group")),
    (4432, t_id!("file-type-group-divider")),
    (4433, t_id!("file-type-voice-annotation")),
    (4434, t_id!("file-type-calculator")),
    (4435, t_id!("file-type-clock")),
    (4436, t_id!("file-type-calendar")),
    (4437, t_id!("file-type-database-access-window")),
    (4438, t_id!("file-type-bitmap-brush")),
    (4439, t_id!("file-type-font-loader")),
    (4440, t_id!("file-type-mainframe-source-editor")),
    (4441, t_id!("file-type-distributed-print-sender")),
    (4442, t_id!("file-type-distributed-print-converter")),
    (4443, t_id!("file-type-distributed-print-printer")),
    (4444, t_id!("file-type-book")),
    (4445, t_id!("file-type-6650-terminal")),
    (4446, t_id!("file-type-560-terminal")),
    (4447, t_id!("file-type-6300-terminal")),
    (4448, t_id!("file-type-50-terminal")),
    (4449, t_id!("file-type-6650-emulation-divider")),
    (4450, t_id!("file-type-560-emulation-divider")),
    (4451, t_id!("file-type-6300-emulation-divider")),
    (4452, t_id!("file-type-50-emulation-divider")),
    (4453, t_id!("file-type-dca-revisable-form-text")),
    (4454, t_id!("file-type-dca-final-form-text")),
    (4455, t_id!("file-type-renamer")),
    (4456, t_id!("file-type-us-english-lexicon")),
    (4457, t_id!("file-type-database-access-divider")),
    (4458, t_id!("file-type-gaiji-file-pack")),
    (4459, t_id!("file-type-converter-data")),
    (4460, t_id!("file-type-converter-queue")),
    (4461, t_id!("file-type-tty-ports")),
    (4462, t_id!("file-type-mail-merge")),
    (4463, t_id!("file-type-streaming-tape")),
    (4464, t_id!("file-type-docket")),
    (4465, t_id!("file-type-hyphenation-dictionary")),
    (4466, t_id!("file-type-hyphenation-statistics")),
    (4467, t_id!("file-type-compressed-resource-file")),
    (4468, t_id!("file-type-compressed-hyphenation-dictionary")),
    (4469, t_id!("file-type-problem-logger")),
    (4470, t_id!("file-type-filing-filer")),
    (4471, t_id!("file-type-filing-searcher")),
    (4472, t_id!("file-type-filing-converter")),
    (4473, t_id!("file-type-network-management-terminal")),
    (4474, t_id!("file-type-parc-lexicon")),
    (4476, t_id!("file-type-keyboard")),
    (4499, t_id!("file-type-interpress-font")),
    (4500, t_id!("file-type-printer-font")),
    (4502, t_id!("file-type-cgm-picture")),
    (4503, t_id!("file-type-macpaint-picture")),
    (4505, t_id!("file-type-pcx-picture")),
    (4508, t_id!("file-type-postscript")),
    (4531, t_id!("file-type-shared-book")),
    (4533, t_id!("file-type-oda-document")),
    (4534, t_id!("file-type-book")),
    (4535, t_id!("file-type-unix-shell-terminal")),
    (4540, t_id!("file-type-unix-file")),
    (4547, t_id!("file-type-tcp-ip-data-file-divider")),
    (4551, t_id!("file-type-postscript-divider")),
    (4552, t_id!("file-type-ms-dos-divider")),
    (4553, t_id!("file-type-file-service-divider")),
    (4580, t_id!("file-type-keyboard-file")),
    (4581, t_id!("file-type-printwheel-file")),
    (4582, t_id!("file-type-national-data-file")),
    (4583, t_id!("file-type-scanned-image")),
    (5120, t_id!("file-type-860-document")),
    (5121, t_id!("file-type-860-program")),
    (5122, t_id!("file-type-860-system-softload")),
    (5123, t_id!("file-type-860-basic")),
    (5124, t_id!("file-type-860-encoded-basic")),
    (5125, t_id!("file-type-860-record-file")),
    (5126, t_id!("file-type-860-records-report")),
    (5136, t_id!("file-type-jeida-document")),
    (5137, t_id!("file-type-855-word-processor-document")),
    (5138, t_id!("file-type-6060-document")),
    (5139, t_id!("file-type-jis-6237-document")),
    (5140, t_id!("file-type-imageline-document")),
    (5141, t_id!("file-type-mdi-document")),
    (5142, t_id!("file-type-idems-converter")),
    (5143, t_id!("file-type-imageline-gks-document")),
    (5144, t_id!("file-type-simple-formatter")),
    (5145, t_id!("file-type-auto-dial")),
    (5146, t_id!("file-type-stardom-document")),
    (5147, t_id!("file-type-stardom-converter")),
    (5148, t_id!("file-type-stardom-formatter")),
    (5149, t_id!("file-type-stardom-index-creator")),
    (5150, t_id!("file-type-stardom-ais")),
    (5151, t_id!("file-type-stardom-image")),
    (5152, t_id!("file-type-shared-book-base")),
    (5159, t_id!("file-type-docket")),
    (5640, t_id!("file-type-shared-book-base")),
    (5670, t_id!("file-type-gem-image")),
    (5678, t_id!("file-type-scanner")),
    (6120, t_id!("file-type-vc-file")),
    (6121, t_id!("file-type-file-service-explorer")),
    (6122, t_id!("file-type-cts-converter")),
    (6123, t_id!("file-type-mdi-to-ibm-document-exchange")),
    (6124, t_id!("file-type-linked-folder")),
    (6125, t_id!("file-type-japanese-user-dictionary")),
    (6126, t_id!("file-type-japanese-group-dictionary")),
    (6127, t_id!("file-type-japanese-typing-aid-divider")),
    (6128, t_id!("file-type-japanese-print-option-divider")),
    (6129, t_id!("file-type-5-quarter-inch-scsi-floppy")),
    (6130, t_id!("file-type-3-half-inch-scsi-floppy")),
    (6131, t_id!("file-type-spreadsheet")),
    (6132, t_id!("file-type-flowshot-sheet")),
    (6133, t_id!("file-type-flowshot-library")),
    (6134, t_id!("file-type-ml-document")),
    (6135, t_id!("file-type-its-service-divider")),
    (6136, t_id!("file-type-cd-rom")),
    (6137, t_id!("file-type-database-divider")),
    (6138, t_id!("file-type-database-service")),
    (6139, t_id!("file-type-database-drawer")),
    (6140, t_id!("file-type-database-searcher")),
    (6141, t_id!("file-type-info-box")),
    (6142, t_id!("file-type-shared-info-box")),
    (6143, t_id!("file-type-electronic-dictionary")),
    (6144, t_id!("file-type-color-canvas")),
    (6145, t_id!("file-type-image-converter")),
    (6146, t_id!("file-type-color-scanner")),
    (6147, t_id!("file-type-mo-local-drawer")),
    (6148, t_id!("file-type-cd-rom-dictionary")),
    (6149, t_id!("file-type-rcc")),
    (6277, t_id!("file-type-bundle")),
    (6502, t_id!("file-type-sun-raster-image")),
    (6503, t_id!("file-type-tiff-image")),
    (6572, t_id!("file-type-extended-printer")),
    (6573, t_id!("file-type-extended-color-printer")),
    (6574, t_id!("file-type-extended-color-and-mono-printer")),
    (6581, t_id!("file-type-interleaf-document")),
    (6582, t_id!("file-type-rich-text-format")),
    (6584, t_id!("file-type-wordperfect-document")),
    (257_018, t_id!("file-type-postscript-type-1-font")),
    (257_024, t_id!("file-type-unix-directory")),
    (257_031, t_id!("file-type-framemaker-mif")),
    (257_032, t_id!("file-type-iges-drawing")),
    (257_033, t_id!("file-type-microsoft-word-document")),
    (257_034, t_id!("file-type-microsoft-excel-workbook")),
    (257_035, t_id!("file-type-lotus-1-2-3-worksheet")),
    (257_050, t_id!("file-type-ms-dos-name")),
    (257_154, t_id!("file-type-ami-pro-document")),
    (257_155, t_id!("file-type-pdf-document")),
    (257_156, t_id!("file-type-powerpoint-presentation")),
    (257_157, t_id!("file-type-quattro-pro-workbook")),
    (257_158, t_id!("file-type-microsoft-project")),
    (257_159, t_id!("file-type-microsoft-access-database")),
    (257_160, t_id!("file-type-bitmap-image")),
    (257_161, t_id!("file-type-microsoft-paint-image")),
    (257_162, t_id!("file-type-jpeg-image")),
    (257_163, t_id!("file-type-gif-image")),
    (257_164, t_id!("file-type-photoshop-image")),
    (257_165, t_id!("file-type-photo-cd-image")),
    (257_166, t_id!("file-type-targa-image")),
    (257_167, t_id!("file-type-paradox-database")),
    (262_000, t_id!("file-type-screen-layouter")),
    (262_001, t_id!("file-type-akane-editor")),
    (262_002, t_id!("file-type-fxis-search-tool")),
    (262_003, t_id!("file-type-unix-file-drawer")),
    (262_004, t_id!("file-type-postscript-printer")),
    (262_005, t_id!("file-type-facility-reservation")),
    (262_006, t_id!("file-type-facility-manager")),
    (262_007, t_id!("file-type-ipfep")),
    (262_008, t_id!("file-type-gdi-printer")),
    (262_009, t_id!("file-type-japanese-rich-text-format")),
    (262_010, t_id!("file-type-ichitaro-document")),
    (262_011, t_id!("file-type-gdi-remote-printer")),
    (262_012, t_id!("file-type-gdi-server")),
    (266_764, t_id!("file-type-cover-sheet")),
    (2_435_687, t_id!("file-type-coprocessor-file-access")),
    (2_435_688, t_id!("file-type-ms-dos-directory")),
    (2_435_689, t_id!("file-type-ms-dos-file")),
    (19_960_808, t_id!("file-type-gdi-attributes")),
];

/// GlobalView's Convert From MSWindows: a PC file's suffix (upper case,
/// without the dot) and the type it becomes.
pub const SUFFIXES: &[(&str, u64)] = &[
    ("PS", 4508),
    ("PFB", 257_018),
    ("CGM", 4502),
    ("860", 5120),
    ("IAF", 6581),
    ("RTF", 6582),
    ("WP", 6584),
    ("WPD", 6584),
    ("TXT", 2),
    ("ODA", 4533),
    ("ODF", 4533),
    ("XIF", 5141),
    ("MDI", 5141),
    ("DCA", 4453),
    ("RFT", 4453),
    ("FFT", 4454),
    ("MIF", 257_031),
    ("IGS", 257_032),
    ("DOC", 257_033),
    ("XLS", 257_034),
    ("XLW", 257_034),
    ("WK1", 257_035),
    ("WK2", 257_035),
    ("WK3", 257_035),
    ("MAC", 4503),
    ("PCX", 4505),
    ("IMG", 5670),
    ("RS", 6502),
    ("SR", 6502),
    ("TIF", 6503),
    ("SAM", 257_154),
    ("PDF", 257_155),
    ("PPT", 257_156),
    ("WB1", 257_157),
    ("WB2", 257_157),
    ("MPP", 257_158),
    ("MDB", 257_159),
    ("BMP", 257_160),
    ("MSP", 257_161),
    ("JPG", 257_162),
    ("GIF", 257_163),
    ("PSD", 257_164),
    ("PCD", 257_165),
    ("TGA", 257_166),
    ("DB", 257_167),
];

/// The type of a GlobalView application: a folder that acts as a file.
pub const APPLICATION: u64 = 4387;
/// The type of a GlobalView system application: also a folder that acts as a file.
pub const SYSTEM_APPLICATION: u64 = 4423;

/// Whether a folder of this type is a GlobalView application shown as a file.
pub fn is_application(t: u64) -> bool {
    matches!(t, APPLICATION | SYSTEM_APPLICATION)
}

/// The types the desktop opens to show what is inside (ShowInsides).
pub const CONTAINERS: &[u64] = &[1, 4355, 4416, 4417, 6277, 4444, 4534, 4386, 4551, 4552, 4553, 4398, 4368, 4473, 4535, 4547];

/// Books and shared books, which the server shows whole.
pub const BOOKS: &[u64] = &[4444, 4534, 4531, 5152, 5640];

/// A stack of ViewCards, a folder that the server shows as its cards.
pub const STACK: u64 = 6120;

/// A type's name in the language shown, or its number when it has none.
pub fn name(t: u64) -> String {
    NAMES.iter().find(|(n, _)| *n == t).map_or_else(|| t.to_string(), |(_, id)| crate::i18n::text(id, None))
}

/// The type a name in the language shown gives, ignoring case.
pub fn by_name(text: &str) -> Option<u64> {
    let text = text.to_lowercase();
    NAMES.iter().find(|(_, id)| crate::i18n::text(id, None).to_lowercase() == text).map(|(n, _)| *n)
}

/// The type a PC file name's suffix stands for, if GlobalView knows it.
pub fn for_file_name(file: &str) -> Option<u64> {
    let (_, suffix) = file.rsplit_once('.')?;
    SUFFIXES.iter().find(|(s, _)| s.eq_ignore_ascii_case(suffix)).map(|(_, t)| *t)
}

/// Whether the desktop opens a file of this type like a folder.
pub fn is_container(t: u64) -> bool {
    CONTAINERS.contains(&t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pc_file_suffix_gives_the_type_globalview_converts_it_to() {
        assert_eq!(for_file_name("Report.TXT"), Some(2));
        assert_eq!(for_file_name("budget.xls"), Some(257_034));
        assert_eq!(for_file_name("scan.tif"), Some(6503));
        assert_eq!(for_file_name("Xerox.XC1:e1:e1.Elite.Printwheel"), None);
        assert_eq!(for_file_name("README"), None);
    }

    #[test]
    fn every_type_is_named_once_and_every_suffix_and_container_has_a_name() {
        for (i, (n, _)) in NAMES.iter().enumerate() {
            assert!(NAMES.iter().skip(i + 1).all(|(m, _)| m != n), "{n} is named twice");
        }
        for (s, t) in SUFFIXES {
            assert_ne!(name(*t), t.to_string(), "{s}");
        }
        for t in CONTAINERS {
            assert_ne!(name(*t), t.to_string());
        }
        assert_eq!((name(4353), by_name("in-basket"), name(99)), ("Document".to_string(), Some(4355), "99".to_string()));
    }
}
