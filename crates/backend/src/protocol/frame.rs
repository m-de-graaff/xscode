//! Messages on a stream of bytes. Follows VS Code 1.150.0's `Protocol` in
//! `src/vs/base/parts/ipc/common/ipc.net.ts` (MIT, Copyright (c) Microsoft Corporation): a header
//! of fixed size, then the content. The header is the size of the content (4 bytes), the kind
//! (1 byte) and the id of the request it belongs to (8 bytes), with the low byte first.

use std::io::{Error, ErrorKind, Result};

use bytes::BufMut;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader, BufWriter};

const HEADER: usize = 13;

/// The most that one frame can hold. A larger size is taken for a broken stream.
pub(crate) const MAX_PAYLOAD: usize = 1 << 30;

const BUFFER: usize = 64 * 1024;

/// What a frame is. The kinds from `Item` on are answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd)]
pub(crate) enum Kind {
    /// The first frame of each side.
    Hello = 0,
    /// To the agent: a method and its request.
    Request = 1,
    /// To the agent: the answer is not needed any more.
    Cancel = 2,
    /// To the app: a part of the answer.
    Item = 3,
    /// To the app: the end of the answer.
    Reply = 4,
    /// To the app: the end of the answer, as the error of that request.
    Error = 5,
    /// To the app: the request could not be handled at all, in words.
    Fault = 6,
}

impl Kind {
    fn from_byte(byte: u8) -> Option<Kind> {
        use Kind::*;
        [Hello, Request, Cancel, Item, Reply, Error, Fault]
            .into_iter()
            .find(|kind| *kind as u8 == byte)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Frame {
    pub kind: Kind,
    pub id: u64,
    pub payload: Vec<u8>,
}

/// Reads frames, however the bytes are cut up on the way.
pub(crate) struct FrameReader<R> {
    io: BufReader<R>,
    header: Vec<u8>,
    payload: Vec<u8>,
}

impl<R: AsyncRead + Unpin> FrameReader<R> {
    pub fn new(io: R) -> Self {
        FrameReader {
            io: BufReader::with_capacity(BUFFER, io),
            header: Vec::with_capacity(HEADER),
            payload: Vec::new(),
        }
    }

    /// The stream itself, for what comes before the first frame.
    pub fn stream(&mut self) -> &mut BufReader<R> {
        &mut self.io
    }

    /// The next frame, or `None` when the stream ended after a whole frame. When this future is
    /// dropped nothing is lost: the next call goes on where it was.
    pub async fn next(&mut self) -> Result<Option<Frame>> {
        while self.header.len() < HEADER {
            let missing = HEADER - self.header.len();
            let mut space = (&mut self.header).limit(missing);
            if self.io.read_buf(&mut space).await? == 0 {
                return if self.header.is_empty() {
                    Ok(None)
                } else {
                    Err(ErrorKind::UnexpectedEof.into())
                };
            }
        }
        let (size, rest) = self.header.split_at(4);
        let size = u32::from_le_bytes(size.try_into().expect("4 bytes")) as usize;
        let id = u64::from_le_bytes(rest[1..].try_into().expect("8 bytes"));
        let Some(kind) = Kind::from_byte(rest[0]) else {
            return Err(invalid(format!("Unknown kind of message: {}.", rest[0])));
        };
        if size > MAX_PAYLOAD {
            return Err(invalid(format!("A message of {size} bytes is too large.")));
        }
        self.payload.reserve_exact(size - self.payload.len());
        while self.payload.len() < size {
            let missing = size - self.payload.len();
            let mut space = (&mut self.payload).limit(missing);
            if self.io.read_buf(&mut space).await? == 0 {
                return Err(ErrorKind::UnexpectedEof.into());
            }
        }
        self.header.clear();
        let payload = std::mem::take(&mut self.payload);
        Ok(Some(Frame { kind, id, payload }))
    }
}

fn invalid(text: String) -> Error {
    Error::new(ErrorKind::InvalidData, text)
}

pub(crate) async fn write_frame<W: AsyncWrite + Unpin>(io: &mut W, frame: &Frame) -> Result<()> {
    let size = frame.payload.len();
    if size > MAX_PAYLOAD {
        return Err(invalid(format!("A message of {size} bytes is too large.")));
    }
    let mut header = [0; HEADER];
    header[..4].copy_from_slice(&(size as u32).to_le_bytes());
    header[4] = frame.kind as u8;
    header[5..].copy_from_slice(&frame.id.to_le_bytes());
    io.write_all(&header).await?;
    io.write_all(&frame.payload).await
}

/// Writes the frames of a queue until all its senders are gone, then ends the stream.
pub(crate) async fn write_queue<W: AsyncWrite + Unpin>(
    io: W,
    frames: flume::Receiver<Frame>,
) -> Result<()> {
    let mut io = BufWriter::with_capacity(BUFFER, io);
    while let Ok(frame) = frames.recv_async().await {
        write_frame(&mut io, &frame).await?;
        // Small frames that wait go out together.
        while let Ok(frame) = frames.try_recv() {
            write_frame(&mut io, &frame).await?;
        }
        io.flush().await?;
    }
    io.shutdown().await
}

#[cfg(test)]
mod tests {
    use std::io::ErrorKind;
    use std::time::Duration;

    use tokio::io::{AsyncWriteExt, duplex};
    use tokio::time::timeout;

    use super::{Frame, FrameReader, Kind, MAX_PAYLOAD, write_frame, write_queue};

    fn frame(kind: Kind, id: u64, payload: &[u8]) -> Frame {
        Frame {
            kind,
            id,
            payload: payload.to_vec(),
        }
    }

    /// VS Code's "read/write" of its socket protocol.
    #[tokio::test]
    async fn frames_come_out_as_they_went_in() {
        let sent = [
            frame(Kind::Hello, 0, b"foobarfarboo"),
            frame(Kind::Request, 1, &[123]),
            frame(Kind::Cancel, u64::MAX, b""),
            frame(Kind::Item, 2, &[7; 200_000]),
            frame(Kind::Reply, 3, b"r"),
            frame(Kind::Error, 4, b"e"),
            frame(Kind::Fault, 5, b"f"),
        ];
        // One byte at a time, all at once, and in between.
        for pipe in [1, 100, 1 << 20] {
            let (near, far) = duplex(pipe);
            let (sender, queue) = flume::unbounded();
            for frame in &sent {
                sender.send(frame.clone()).unwrap();
            }
            drop(sender);
            let writer = tokio::spawn(write_queue(near, queue));
            let mut reader = FrameReader::new(far);
            for frame in &sent {
                assert_eq!(reader.next().await.unwrap().as_ref(), Some(frame));
            }
            assert_eq!(reader.next().await.unwrap(), None);
            writer.await.unwrap().unwrap();
        }
    }

    #[tokio::test]
    async fn the_header_is_size_kind_and_id() {
        let mut bytes = Vec::new();
        write_frame(&mut bytes, &frame(Kind::Reply, 0x0102, b"abc"))
            .await
            .unwrap();
        assert_eq!(bytes, b"\x03\0\0\0\x04\x02\x01\0\0\0\0\0\0abc");
    }

    #[tokio::test]
    async fn a_read_that_is_given_up_loses_nothing() {
        let mut bytes = Vec::new();
        let sent = frame(Kind::Request, 9, b"content");
        write_frame(&mut bytes, &sent).await.unwrap();
        let (mut near, far) = duplex(1024);
        let mut reader = FrameReader::new(far);
        for part in [&bytes[..5], &bytes[5..15]] {
            near.write_all(part).await.unwrap();
            let waited = timeout(Duration::from_millis(10), reader.next()).await;
            assert!(waited.is_err(), "there is no whole frame yet");
        }
        near.write_all(&bytes[15..]).await.unwrap();
        assert_eq!(reader.next().await.unwrap(), Some(sent));
    }

    #[tokio::test]
    async fn a_stream_that_ends_in_a_frame_is_an_error() {
        let mut bytes = Vec::new();
        write_frame(&mut bytes, &frame(Kind::Request, 9, b"content"))
            .await
            .unwrap();
        for end in [5, 15] {
            let error = FrameReader::new(&bytes[..end]).next().await.unwrap_err();
            assert_eq!(error.kind(), ErrorKind::UnexpectedEof);
        }
    }

    #[tokio::test]
    async fn an_unknown_kind_or_an_impossible_size_is_an_error() {
        let unknown = b"\0\0\0\0\x63\0\0\0\0\0\0\0\0";
        let error = FrameReader::new(&unknown[..]).next().await.unwrap_err();
        assert_eq!(error.to_string(), "Unknown kind of message: 99.");

        let size = MAX_PAYLOAD as u32 + 1;
        let mut large = size.to_le_bytes().to_vec();
        large.extend([4, 0, 0, 0, 0, 0, 0, 0, 0]);
        let error = FrameReader::new(&large[..]).next().await.unwrap_err();
        assert_eq!(
            error.to_string(),
            format!("A message of {size} bytes is too large.")
        );
    }
}
