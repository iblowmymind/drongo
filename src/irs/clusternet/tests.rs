use super::*;

const HERE: Host = [0, 0, 0xAA, 0, 0, 1];
const THERE: Host = [0, 0, 0xAA, 0x20, 0x20, 0x20];

fn options(version: u8, host: Host, size: u16) -> Vec<u8> {
    [&[0, 10, version, 2][..], &host, &[3], &size.to_be_bytes()].concat()
}

fn ack(host: Host) -> Vec<u8> {
    [&[0, 11][..], &host].concat()
}

fn up(now: Instant) -> Line {
    let mut line = Line::new(HERE);
    line.hear(&options(3, THERE, 600), now);
    assert_eq!(line.hear(&ack(HERE), now), (vec![], Some(Event::Up(THERE))));
    line
}

#[test]
fn a_workstation_is_answered_in_its_version_and_a_newer_one_told_the_newest_spoken_here() {
    let now = Instant::now();
    let mut line = Line::new(HERE);
    assert_eq!(line.hear(&options(5, THERE, 600), now), (vec![vec![0, 12, 4]], None));
    // ViewPoint 2.0's opening, as its serial port sent it.
    let opening = [0x00, 0x0a, 0x04, 0x02, 0x00, 0x00, 0xaa, 0x20, 0x20, 0x20, 0x03, 0x02, 0x58];
    let ours = |version| [&[0, 10, version, 3][..], &HERE, &[1, 0x02, 0x42]].concat();
    assert_eq!(line.hear(&opening, now), (vec![ack(THERE), ours(4)], None));
    assert_eq!(line.hear(&options(3, THERE, 600), now), (vec![ack(THERE), ours(3)], None));
}

#[test]
fn options_are_sent_again_until_acknowledged_and_given_up_after_a_while() {
    let start = Instant::now();
    let mut line = Line::new(HERE);
    assert_eq!(line.tick(start + GIVE_UP), (None, None), "nothing is sent before a workstation calls");
    line.hear(&options(3, THERE, 600), start);
    assert_eq!(line.tick(start + RETRANSMIT / 2), (None, None));
    assert!(line.tick(start + RETRANSMIT).0.is_some());
    assert_eq!(line.tick(start + GIVE_UP), (None, None));
    assert_eq!(line.hear(&ack(HERE), start + GIVE_UP), (vec![], None), "it has to call again");
}

#[test]
fn a_workstation_that_starts_again_on_the_same_line_gets_both_halves_again() {
    let now = Instant::now();
    let mut line = up(now);
    let (answers, event) = line.hear(&options(3, THERE, 600), now);
    assert_eq!((answers.len(), event), (2, None));
    assert_eq!(line.hear(&data(b"idp"), now), (vec![], Some(Event::Packet(b"idp".to_vec()))));
}

#[test]
fn a_workstation_that_falls_silent_is_asked_and_then_taken_for_gone() {
    let start = Instant::now();
    let mut line = up(start);
    assert_eq!(line.tick(start + GIVE_UP), (Some(vec![0, 4]), None));
    line.hear(&[0, 5], start + GIVE_UP);
    assert_eq!(line.tick(start + GIVE_UP), (None, None), "it answered");
    line.tick(start + 2 * GIVE_UP);
    assert_eq!(line.tick(start + 3 * GIVE_UP), (None, Some(Event::Down)));
}

#[test]
fn options_this_router_cannot_keep_are_refused_and_packets_wait_for_an_agreement() {
    let now = Instant::now();
    let mut line = Line::new(HERE);
    assert_eq!(line.hear(&options(3, [0; 6], 600), now).0, [[0, 14]]);
    assert_eq!(line.hear(&options(3, THERE, 100), now).0, [[0, 15]]);
    assert_eq!(line.hear(&data(b"idp"), now), (vec![], Some(Event::Rejected)));
}

#[test]
fn any_frame_is_taken_without_a_fault() {
    let now = Instant::now();
    let mut line = Line::new(HERE);
    let mut x = 1u32;
    for n in 0..20_000 {
        let frame: Vec<u8> = (0..n % 16)
            .map(|i| {
                x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let b = (x >> 24) as u8;
                if i < 2 { b & 15 } else { b }
            })
            .collect();
        line.hear(&frame, now);
        line.tick(now);
    }
}
