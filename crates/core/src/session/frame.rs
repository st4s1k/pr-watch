//! The protocol over a session's socket. A frame is a kind (1 byte), a length (4 bytes, big endian) and a body.
//! Each side sends `Hello` with its protocol version first (version 1 is the only one so far, so nobody reads it yet);
//! a newer version must keep the frames of the older ones, and a frame of a kind the
//! reader does not know is skipped, so a host of an older version can still be watched.
use std::io::{self, Read, Write};

use tokio::io::{AsyncRead, AsyncReadExt};

pub const PROTOCOL: u32 = 1;

/// The most a frame carries; a longer one is a broken peer.
const LIMIT: usize = 4 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Both ways: the body is the sender's protocol version.
    Hello,
    /// To the host: the window's size; the host answers `Replay`, then streams `Output`.
    Attach,
    /// To the host: keys of an attached window, as they were typed.
    Keys,
    /// To the host: the window's new size.
    Resize,
    /// To the host: the window closes; the program goes on.
    Detach,
    /// To the host: a message typed in as a line; answered `Reply`.
    Send,
    /// To the host: the screen as lines and as the terminal's own formatted text (`ansi`); answered `Reply` with JSON.
    Screen,
    /// To the host: what the session is; answered `Reply` with JSON.
    Info,
    /// To the host: close the session; the program is killed and the host ends. Answered `Reply`. Added in version 1
    /// as an unknown kind to older hosts, which skip it.
    End,
    /// To the host: keys typed in as they are, with no Enter after them (a choice of Claude Code's dialog); answered
    /// `Reply`. Added in version 1 as an unknown kind to older hosts, which skip it.
    Press,
    /// From the host: the screen copy to draw at attach.
    Replay,
    /// From the host: what the program drew since.
    Output,
    /// From the host: the answer to a request.
    Reply,
    /// From the host: the program ended; the body is its exit code.
    Exit,
    /// A kind this version does not know.
    Unknown,
}

const KINDS: [(Kind, u8); 14] = [
    (Kind::Hello, 1),
    (Kind::Attach, 2),
    (Kind::Keys, 3),
    (Kind::Resize, 4),
    (Kind::Detach, 5),
    (Kind::Send, 6),
    (Kind::Screen, 7),
    (Kind::Info, 8),
    (Kind::Replay, 9),
    (Kind::Output, 10),
    (Kind::Reply, 11),
    (Kind::Exit, 12),
    (Kind::End, 13),
    (Kind::Press, 14),
];

#[derive(Debug)]
pub struct Frame {
    pub kind: Kind,
    pub body: Vec<u8>,
}

impl Frame {
    pub fn new(kind: Kind, body: impl Into<Vec<u8>>) -> Frame {
        Frame {
            kind,
            body: body.into(),
        }
    }

    pub fn hello() -> Frame {
        Frame::new(Kind::Hello, PROTOCOL.to_be_bytes())
    }

    /// A window size: columns, then rows.
    pub fn size(kind: Kind, cols: u16, rows: u16) -> Frame {
        let mut body = cols.to_be_bytes().to_vec();
        body.extend(rows.to_be_bytes());
        Frame::new(kind, body)
    }

    /// The columns and rows of an `Attach` or `Resize` body.
    pub fn window(&self) -> Option<(u16, u16)> {
        match self.body.as_slice() {
            [c0, c1, r0, r1] => Some((
                u16::from_be_bytes([*c0, *c1]),
                u16::from_be_bytes([*r0, *r1]),
            )),
            _ => None,
        }
    }

    /// The bytes on the wire.
    pub fn bytes(&self) -> Vec<u8> {
        let code = KINDS
            .iter()
            .find(|(kind, _)| *kind == self.kind)
            .map_or(0, |(_, code)| *code);
        let mut out = vec![code];
        out.extend(u32::try_from(self.body.len()).unwrap_or(0).to_be_bytes());
        out.extend(&self.body);
        out
    }

    pub fn write(&self, to: &mut impl Write) -> io::Result<()> {
        to.write_all(&self.bytes())?;
        to.flush()
    }

    /// The next frame, or None when the peer closed.
    pub fn read(from: &mut impl Read) -> io::Result<Option<Frame>> {
        let mut head = [0u8; 5];
        match from.read_exact(&mut head) {
            Ok(()) => {}
            Err(why) if why.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
            Err(why) => return Err(why),
        }
        let mut body = vec![0u8; length(&head)?];
        from.read_exact(&mut body)?;
        Ok(Some(Frame::new(kind(head[0]), body)))
    }

    /// The same, for the host and the attach, which run on tokio.
    pub async fn read_async(from: &mut (impl AsyncRead + Unpin)) -> io::Result<Option<Frame>> {
        let mut head = [0u8; 5];
        match from.read_exact(&mut head).await {
            Ok(_) => {}
            Err(why) if why.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
            Err(why) => return Err(why),
        }
        let mut body = vec![0u8; length(&head)?];
        from.read_exact(&mut body).await?;
        Ok(Some(Frame::new(kind(head[0]), body)))
    }
}

fn kind(code: u8) -> Kind {
    KINDS
        .iter()
        .find(|(_, known)| *known == code)
        .map_or(Kind::Unknown, |(kind, _)| *kind)
}

fn length(head: &[u8; 5]) -> io::Result<usize> {
    let length = u32::from_be_bytes([head[1], head[2], head[3], head[4]]) as usize;
    if length > LIMIT {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "a frame too long",
        ));
    }
    Ok(length)
}
