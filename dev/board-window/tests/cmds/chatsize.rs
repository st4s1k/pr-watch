use prw_core::cli::Cli;
use prw_dev::cmds::chatsize::ChatSize;
use std::io::{Cursor, Read, Seek, SeekFrom};

struct Counted {
    log: Cursor<Vec<u8>>,
    read: u64,
}

impl Read for Counted {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let got = self.log.read(buf)?;
        self.read += got as u64;
        Ok(got)
    }
}

impl Seek for Counted {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        self.log.seek(to)
    }
}

fn measure(lines: &[String]) -> (Option<u64>, u64) {
    let mut log = Counted {
        log: Cursor::new(lines.join("\n").into_bytes()),
        read: 0,
    };
    (ChatSize::newest(Cli::Claude, &mut log), log.read)
}

fn filler(bytes: usize) -> String {
    format!(r#"{{"type":"user","text":"{}"}}"#, "é".repeat(bytes / 2))
}

fn answer(tokens: u64) -> String {
    format!(r#"{{"type":"assistant","message":{{"usage":{{"input_tokens":{tokens}}}}}}}"#)
}

#[test]
fn only_the_end_of_the_log_is_read() {
    let (tokens, read) = measure(&[filler(6_000_000), answer(7), filler(1_000)]);
    assert_eq!(tokens, Some(7));
    assert!(read <= 128 * 1024, "read {read} bytes");
}

#[test]
fn an_answer_before_a_line_of_many_pieces_is_found() {
    let (tokens, read) = measure(&[filler(3_000_000), answer(7), filler(2_000_000)]);
    assert_eq!(tokens, Some(7));
    assert!(read < 2_200_000, "read {read} bytes");
}

#[test]
fn an_answer_cut_by_a_piece_s_edge_is_read_whole() {
    for after in (65_300..65_540).step_by(2) {
        let lines = [answer(5), answer(7), filler(after)];
        assert_eq!(measure(&lines).0, Some(7), "{after} bytes after it");
    }
}

#[test]
fn the_first_line_counts_and_an_empty_log_has_no_size() {
    assert_eq!(measure(&[answer(7)]).0, Some(7));
    assert_eq!(measure(&[]).0, None);
    assert_eq!(measure(&[filler(100)]).0, None);
}
