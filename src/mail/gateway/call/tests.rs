use super::super::link::tests::line;
use super::*;

fn soon() -> Instant {
    Instant::now() + Duration::from_secs(20)
}

/// Each message's pieces as the answerer gets them.
fn carried(sizes: &'static [usize]) -> Vec<Vec<Piece>> {
    let (a, b) = line();
    let caller = std::thread::spawn(move || {
        let mut call = Call::place(a, "host:4070").unwrap();
        for (n, size) in sizes.iter().enumerate() {
            let mut m = call.message(n + 1 == sizes.len());
            m.write(&vec![n as u8; *size]).unwrap();
            assert_eq!(m.finish().unwrap(), Verdict::Taken);
        }
        call.close();
    });
    let mut call = Call::answering(b).unwrap();
    assert!(call.answer(soon()).unwrap());
    let mut got = Vec::new();
    for size in sizes {
        let mut pieces = Vec::new();
        while pieces.iter().map(|p: &Piece| p.bytes.len()).sum::<usize>() < *size {
            pieces.push(call.piece().unwrap().unwrap());
        }
        call.tell(Verdict::Taken).unwrap();
        got.push(pieces);
    }
    assert_eq!(call.piece().unwrap(), None, "the caller hung up");
    caller.join().unwrap();
    got
}

/// `MGWStreamImpl` reads on after a full packet.
#[test]
fn a_message_is_cut_into_packets_the_last_of_which_is_never_full() {
    let shape: Vec<Vec<(usize, bool)>> = carried(&[10, 566, 1132, 2000]).iter().map(|m| m.iter().map(|p| (p.bytes.len(), p.last)).collect()).collect();
    assert_eq!(shape, [vec![(10, false)], vec![(564, false), (2, false)], vec![(566, false), (564, false), (2, false)], vec![(566, false), (566, false), (566, false), (302, true)]]);
}

#[test]
fn a_message_refused_before_its_end_is_not_sent_whole_and_the_next_goes_through() {
    let (a, b) = line();
    let caller = std::thread::spawn(move || {
        let mut call = Call::place(a, "").unwrap();
        let mut verdicts = Vec::new();
        for size in [4 << 20, 5] {
            let mut m = call.message(size == 5);
            m.write(&vec![1; size]).unwrap();
            verdicts.push(m.finish().unwrap());
        }
        call.close();
        verdicts
    });
    let mut call = Call::answering(b).unwrap();
    assert!(call.answer(soon()).unwrap());
    assert_eq!(call.piece().unwrap().unwrap().bytes.len(), 566);
    call.tell(Verdict::Refused).unwrap();
    assert_eq!(call.piece().unwrap(), Some(Piece { bytes: vec![1; 5], last: true }));
    call.tell(Verdict::Taken).unwrap();
    assert_eq!(caller.join().unwrap(), [Verdict::Refused, Verdict::Taken]);
}

/// A real Services 11.0 sends the digits of its number, then its messages.
#[test]
fn a_caller_that_only_says_its_number_is_an_older_one_and_goes_on_at_once() {
    let (a, b) = line();
    let caller = std::thread::spawn(move || {
        let mut link = Link::call(a, Duration::from_secs(20)).unwrap();
        link.send(&[0, 5, 0, 1]).unwrap();
        link.send(b"\0\x01mail").unwrap();
        assert_eq!(link.receive(WAIT).unwrap().as_deref(), Some(&[0, 1, TAKEN][..]), "the first answer is to the message");
        link.send(&[]).unwrap();
        link.close();
    });
    let mut call = Call::answering(b).unwrap();
    assert!(call.answer(soon()).unwrap());
    assert_eq!(call.form(), Form::Old);
    assert_eq!(call.piece().unwrap(), Some(Piece { bytes: b"mail".to_vec(), last: true }));
    call.tell(Verdict::Taken).unwrap();
    caller.join().unwrap();
}

#[test]
fn an_older_gateway_that_is_called_takes_the_probe_for_a_message_and_shows_itself() {
    let (a, b) = line();
    let answerer = std::thread::spawn(move || {
        let mut link = Link::answering(b).unwrap();
        assert!(link.answer(soon()).unwrap());
        link.receive(WAIT).unwrap().unwrap();
        let probe = link.receive(WAIT).unwrap().unwrap();
        assert!(probe.starts_with(&[0, 1, 0, 0, 0, 4]), "a last message, for nobody, with four items in its envelope");
        link.send(&[0, 1, TAKEN]).unwrap();
        assert_eq!(link.receive(WAIT).unwrap(), Some(Vec::new()));
        link.close();
    });
    assert_eq!(Call::place(a, "555").unwrap().form(), Form::Old);
    answerer.join().unwrap();
}
