use std::io;
#[cfg(all(test, unix))]
use std::io::{Read, Write};

use tokio::io::{AsyncRead, AsyncReadExt};

pub const PROTOCOL: u32 = 2;

const SIZE_ASKED: u32 = 2;

const LIMIT: usize = 4 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Hello,
    Attach,
    Keys,
    Resize,
    Detach,
    Send,
    Screen,
    Info,
    End,
    Press,
    Replay,
    Output,
    Reply,
    Exit,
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

impl Kind {
    pub fn asked_since(self) -> u32 {
        match self {
            Kind::Resize => SIZE_ASKED,
            Kind::Hello
            | Kind::Attach
            | Kind::Keys
            | Kind::Detach
            | Kind::Send
            | Kind::Screen
            | Kind::Info
            | Kind::End
            | Kind::Press
            | Kind::Replay
            | Kind::Output
            | Kind::Reply
            | Kind::Exit
            | Kind::Unknown => 1,
        }
    }
}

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

    pub fn size(kind: Kind, cols: u16, rows: u16) -> Frame {
        let mut body = cols.to_be_bytes().to_vec();
        body.extend(rows.to_be_bytes());
        Frame::new(kind, body)
    }

    pub fn protocol(&self) -> u32 {
        <[u8; 4]>::try_from(self.body.as_slice()).map_or(0, u32::from_be_bytes)
    }

    pub fn window(&self) -> Option<(u16, u16)> {
        match self.body.as_slice() {
            [c0, c1, r0, r1] => Some((
                u16::from_be_bytes([*c0, *c1]),
                u16::from_be_bytes([*r0, *r1]),
            )),
            _ => None,
        }
    }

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

    #[cfg(all(test, unix))]
    pub fn write(&self, to: &mut impl Write) -> io::Result<()> {
        to.write_all(&self.bytes())?;
        to.flush()
    }

    #[cfg(all(test, unix))]
    pub fn read(from: &mut impl Read) -> io::Result<Option<Frame>> {
        let mut head = [0u8; 5];
        match from.read_exact(&mut head) {
            Ok(()) => {}
            Err(why) if why.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
            Err(why) => return Err(why),
        }
        let mut body = vec![0u8; length(head)?];
        from.read_exact(&mut body)?;
        Ok(Some(Frame::new(kind(head[0]), body)))
    }

    pub async fn read_async(from: &mut (impl AsyncRead + Unpin)) -> io::Result<Option<Frame>> {
        let mut head = [0u8; 5];
        match from.read_exact(&mut head).await {
            Ok(_) => {}
            Err(why) if why.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
            Err(why) => return Err(why),
        }
        let mut body = vec![0u8; length(head)?];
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

fn length(head: [u8; 5]) -> io::Result<usize> {
    let length = u32::from_be_bytes([head[1], head[2], head[3], head[4]]) as usize;
    if length > LIMIT {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "a frame too long",
        ));
    }
    Ok(length)
}
