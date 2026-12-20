use super::*;
use std::collections::VecDeque;
use std::net::{TcpListener, TcpStream};

/// A line whose answers are scripted; what is sent is kept.
struct Scripted {
    answers: VecDeque<u8>,
    sent: Vec<u8>,
}

impl Line for Scripted {
    fn send(&mut self, b: &[u8]) -> io::Result<()> {
        self.sent.extend_from_slice(b);
        Ok(())
    }

    fn next(&mut self, _: Duration) -> io::Result<Option<u8>> {
        Ok(self.answers.pop_front())
    }
}

fn pair() -> (TcpStream, TcpStream) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let a = TcpStream::connect(l.local_addr().unwrap()).unwrap();
    let (b, _) = l.accept().unwrap();
    (a, b)
}

#[test]
fn transparent_text_doubles_dle_and_reads_back_as_sent() {
    let data = vec![0x00, DLE, ETX, 0x41, DLE, DLE];
    let f = frame(&data, true, true);
    assert_eq!(f, vec![DLE, STX, 0x00, DLE, DLE, ETX, 0x41, DLE, DLE, DLE, DLE, DLE, ETX]);
    let mut line = Scripted { answers: f.into_iter().collect(), sent: Vec::new() };
    assert_eq!(read_frame(&mut line, ANSWER).unwrap(), Some(Frame::Text { data, last: true, transparent: true }));
}

#[test]
fn control_sequences_read_as_their_frames() {
    let mut line = Scripted { answers: [ENQ, DLE, ACK0, DLE, ACK1, DLE, WACK, NAK, EOT, STX, 0xc1, ETB].into_iter().collect(), sent: Vec::new() };
    let mut got = Vec::new();
    while let Some(f) = read_frame(&mut line, ANSWER).unwrap() {
        got.push(f);
    }
    assert_eq!(got, vec![Frame::Enq, Frame::Ack(0), Frame::Ack(1), Frame::Wack, Frame::Nak, Frame::Eot, Frame::Text { data: vec![0xc1], last: false, transparent: false }]);
}

#[test]
fn a_block_nakd_by_the_partner_is_sent_again_and_counted() {
    // ACK0 to the bid, NAK to the first try, ACK1 to the second.
    let mut line = Scripted { answers: [DLE, ACK0, NAK, DLE, ACK1].into_iter().collect(), sent: Vec::new() };
    let mut st = Station { line: &mut line, primary: true, counts: Counts::default() };
    st.bid().unwrap();
    st.send_blocks(&[Block { data: vec![0xc1, 0xc2], last: true, transparent: false }]).unwrap();
    assert_eq!(st.counts.naks_received, 1);
    assert_eq!(st.counts.blocks_sent, 2);
    let one = [STX, 0xc1, 0xc2, ETX];
    assert_eq!(line.sent, [&[ENQ][..], &one, &one].concat());
}

#[test]
fn a_secondary_station_gives_way_when_both_bid() {
    let mut line = Scripted { answers: [ENQ].into_iter().collect(), sent: Vec::new() };
    let mut st = Station { line: &mut line, primary: false, counts: Counts::default() };
    assert_eq!(st.bid(), Err(Failed::Contention));
}

#[test]
fn files_sent_over_a_line_arrive_as_sent_with_acks_alternating() {
    let (mut a, mut b) = pair();
    let rx = std::thread::spawn(move || {
        let mut st = Station { line: &mut b, primary: false, counts: Counts::default() };
        assert_eq!(read_frame(st.line, RECEIVE).unwrap(), Some(Frame::Enq));
        let files = st.receive().unwrap();
        (files, st.counts)
    });
    let mut st = Station { line: &mut a, primary: true, counts: Counts::default() };
    st.bid().unwrap();
    let mut blocks = blocks(&[b"ONE".to_vec(), b"TWO".to_vec(), b"THREE".to_vec()], 8);
    blocks.extend(raw_blocks(&[DLE, 1, 2, 3, 4, 5], 4));
    st.send_blocks(&blocks).unwrap();
    st.end().unwrap();
    let (files, counts) = rx.join().unwrap();
    assert_eq!(files.len(), 2);
    assert_eq!(records(&files[0].blocks).1, vec![b"ONE".to_vec(), b"TWO".to_vec(), b"THREE".to_vec()]);
    assert!(files[1].transparent);
    assert_eq!(files[1].blocks.concat(), vec![DLE, 1, 2, 3, 4, 5]);
    assert_eq!(counts.blocks_received, blocks.len() as u64);
}

#[test]
fn records_split_at_irs_take_the_component_code_and_expand_blank_runs() {
    let rec = b"A     B".iter().map(|&c| if c == b' ' { 0x40 } else { c }).collect::<Vec<u8>>();
    let squeezed = compress(&rec);
    assert_eq!(squeezed, vec![b'A', IGS, 0x45, b'B']);
    let block = [&[DC2][..], &squeezed, &[IRS], b"C", &[IRS]].concat();
    let (component, recs) = records(&[block]);
    assert_eq!(component, Some(DC2));
    assert_eq!(recs, vec![rec, b"C".to_vec()]);
}
