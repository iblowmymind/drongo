use super::*;
use std::net::TcpListener;

/// The two ends of a line.
pub fn line() -> (TcpStream, TcpStream) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let a = TcpStream::connect(l.local_addr().unwrap()).unwrap();
    (a, l.accept().unwrap().0)
}

const SOON: Duration = Duration::from_secs(20);

/// Frames as the other end of `line` gets and sends them.
struct Bare(TcpStream, Frames);

impl Bare {
    fn get(&mut self) -> Vec<u8> {
        self.0.set_read_timeout(Some(SOON)).unwrap();
        self.1.next(&mut self.0).unwrap().unwrap()
    }

    fn put(&mut self, frame: &[u8]) {
        lines::send(&mut self.0, frame).unwrap();
    }
}

/// Services 11.2 `HDLCDriver`: DISC and SABM from address 1, answered with
/// the address of the command.
#[test]
fn a_call_is_set_up_and_ended_with_the_frames_services_uses() {
    let (a, b) = line();
    let caller = std::thread::spawn(move || {
        let mut link = Link::call(a, SOON).unwrap();
        link.send(b"hi").unwrap();
        assert_eq!(link.receive(SOON).unwrap(), Some(b"yes".to_vec()));
        link.close();
    });
    let mut far = Bare(b, Frames::default());
    assert_eq!(far.get(), [1, 0x53]);
    far.put(&[1, 0x1f]);
    assert_eq!(far.get(), [1, 0x3f]);
    far.put(&[1, 0x73]);
    assert_eq!(far.get(), [1, 0x00, b'h', b'i']);
    far.put(&[3, 0x20, b'y', b'e', b's']);
    assert_eq!(far.get(), [3, 0x21], "an answer bears the address of what it answers");
    assert_eq!(far.get(), [1, 0x53]);
    far.put(&[1, 0x73]);
    caller.join().unwrap();
}

#[test]
fn many_packets_cross_in_order_both_ways_and_the_line_takes_another_call() {
    let (a, b) = line();
    let far = std::thread::spawn(move || {
        let mut link = Link::answering(b).unwrap();
        for _ in 0..2 {
            assert!(link.answer(Instant::now() + SOON).unwrap());
            while let Some(p) = link.receive(SOON).unwrap() {
                link.send(&p).unwrap();
            }
            link.hang_up().unwrap();
        }
    });
    for _ in 0..2 {
        let mut link = Link::call(a.try_clone().unwrap(), SOON).unwrap();
        for n in 0..50u8 {
            link.send(&[n; 200]).unwrap();
        }
        for n in 0..50u8 {
            assert_eq!(link.receive(SOON).unwrap(), Some(vec![n; 200]));
        }
        link.hang_up().unwrap();
    }
    far.join().unwrap();
}

#[test]
fn a_packet_lost_on_the_line_is_sent_again_and_one_sent_twice_comes_once() {
    let (a, b) = line();
    let mut link = Link::answering(b).unwrap();
    let mut far = Bare(a, Frames::default());
    far.put(&[1, 0x3f]);
    assert!(link.answer(Instant::now() + SOON).unwrap());
    assert_eq!(far.get(), [1, 0x73]);
    // Number 1 without number 0.
    far.put(&[1, 0x02, b'b']);
    far.put(&[1, 0x00, b'a']);
    far.put(&[1, 0x00, b'a']);
    far.put(&[1, 0x02, b'b']);
    assert_eq!([link.receive(SOON).unwrap(), link.receive(SOON).unwrap()], [Some(b"a".to_vec()), Some(b"b".to_vec())]);
    assert_eq!([far.get(), far.get(), far.get(), far.get()], [[1, 0x09], [1, 0x21], [1, 0x29], [1, 0x41]]);
    // The other end asks for both of these again.
    link.send(b"x").unwrap();
    link.send(b"y").unwrap();
    assert_eq!([far.get(), far.get()], [vec![3, 0x40, b'x'], vec![3, 0x42, b'y']]);
    far.put(&[3, 0x09]);
    far.put(&[1, 0x04, b'c']);
    assert_eq!(link.receive(SOON).unwrap(), Some(b"c".to_vec()));
    assert_eq!([far.get(), far.get()], [vec![3, 0x40, b'x'], vec![3, 0x42, b'y']]);
}

/// A real Services 11.0 on a slow line got every packet several times.
#[test]
fn while_the_other_end_is_asked_nothing_is_sent_and_one_answer_sends_packets_again_once() {
    let (a, b) = line();
    let mut link = Link::answering(b).unwrap();
    let mut far = Bare(a, Frames::default());
    far.put(&[1, 0x3f]);
    assert!(link.answer(Instant::now() + SOON).unwrap());
    assert_eq!(far.get(), [1, 0x73]);
    link.send(b"x").unwrap();
    assert_eq!(link.receive(ANSWER_WAIT + Duration::from_secs(1)).unwrap_err().kind(), ErrorKind::TimedOut);
    assert_eq!([far.get(), far.get()], [vec![3, 0x00, b'x'], vec![3, 0x11]]);
    let sender = std::thread::spawn(move || {
        link.send(b"y").unwrap();
        assert_eq!(link.receive(SOON).unwrap(), Some(b"end".to_vec()));
    });
    for _ in 0..2 {
        far.put(&[3, 0x11]);
    }
    far.put(&[1, 0x40, b'e', b'n', b'd']);
    assert_eq!([far.get(), far.get(), far.get()], [vec![3, 0x00, b'x'], vec![3, 0x02, b'y'], vec![1, 0x21]]);
    sender.join().unwrap();
}

#[test]
fn frames_that_mean_nothing_end_the_link_and_not_the_server() {
    for frame in [&[1u8, 0xe1][..], &[1, 0x87], &[3, 0x00], &[1, 0x3f]] {
        let (a, b) = line();
        let mut link = Link::answering(b).unwrap();
        let mut far = Bare(a, Frames::default());
        far.put(&[1, 0x3f]);
        assert!(link.answer(Instant::now() + SOON).unwrap());
        far.put(&[1, 0x00]);
        far.put(frame);
        assert_eq!(link.receive(SOON).unwrap(), Some(vec![]));
        assert!(link.receive(SOON).is_err(), "{frame:x?}");
    }
}
