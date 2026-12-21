use super::*;

const DOLPHIN: Asker = Asker::Pup { net: 5, host: 0o146 };
const DOVE: Asker = Asker::Xns([2, 0x60, 0x8c, 1, 2, 3]);

#[test]
fn a_request_repeated_until_it_is_answered_is_one_entry_with_a_count() {
    let r = Requests::default();
    r.note_at(100, DOLPHIN, false, 0o3425, Some("[Slate]<Boot>D0.eb"), Outcome::FileMissing);
    r.note_at(101, DOVE, true, 0xAA00_0800, None, Outcome::NoMapping);
    r.note_at(103, DOLPHIN, false, 0o3425, Some("[Slate]<Boot>D0.eb"), Outcome::FileMissing);
    let v = r.newest();
    assert_eq!(v.iter().map(|x| (x.from, x.first, x.last, x.count)).collect::<Vec<_>>(), [(DOLPHIN, 100, 103, 2), (DOVE, 101, 101, 1)], "newest first");
    // Mapped at last: another outcome is another entry.
    r.note_at(104, DOLPHIN, false, 0o3425, Some("[Slate]<Boot>D0.eb"), Outcome::Sent);
    r.note_at(150, DOLPHIN, false, 0o3425, Some("[Slate]<Boot>D0.eb"), Outcome::Sent);
    assert_eq!(r.newest().len(), 4, "a request much later is a new one");
}

#[test]
fn only_the_newest_requests_are_kept() {
    let r = Requests::default();
    for n in 0..KEPT as u64 + 5 {
        r.note_at(100, DOVE, true, n, None, Outcome::NoMapping);
    }
    let v = r.newest();
    assert_eq!((v.len(), v.last().map(|x| x.number)), (KEPT, Some(5)));
}
