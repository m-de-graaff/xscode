//! The first thing that both sides say: that they speak this protocol, and which version of it.
//! As VS Code 1.150.0's `src/vs/server/node/remoteExtensionHostAgentServer.ts`, which refuses an
//! app of another version ("version mismatch").

use bytes::BufMut;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use super::frame::{Frame, FrameReader, Kind, write_frame};
use super::{ProtocolError, value};

/// The version of the protocol. It goes up with a change that the other side cannot skip: another
/// frame, or another meaning of a request. A new request or a new field with a default is no such
/// change.
pub const PROTOCOL: u32 = 1;

/// Comes before the first frame. No text starts with a zero byte, so an error of a shell is never
/// taken for an agent. This, the header of a frame and the fields of [`Hello`] stay as they are in
/// every version, so that two versions can still tell that they differ.
const MAGIC: [u8; 8] = *b"\0xscode\n";

/// Who is on a side of the connection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    /// The version of the protocol, [`PROTOCOL`].
    pub protocol: u32,
    /// The version of the program.
    pub version: String,
}

/// Says hello and waits for the hello of the other side. Both sides do this at the same time.
pub(crate) async fn shake_hands<R, W>(
    read: R,
    write: &mut W,
    ours: &Hello,
) -> Result<(FrameReader<R>, Hello), ProtocolError>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    // What the other side says tells more than that it does not listen, so a failed write waits.
    let (theirs, said) = tokio::try_join!(hear(read), async { Ok(say(write, ours).await) })?;
    said?;
    if theirs.1.protocol != ours.protocol {
        return Err(ProtocolError::Version {
            ours: ours.protocol,
            theirs: theirs.1.protocol,
        });
    }
    Ok(theirs)
}

async fn say<W: AsyncWrite + Unpin>(write: &mut W, hello: &Hello) -> Result<(), ProtocolError> {
    let mut payload = Vec::new();
    value::write(&mut payload, hello).map_err(|err| ProtocolError::Broken(err.to_string()))?;
    let hello = Frame {
        kind: Kind::Hello,
        id: 0,
        payload,
    };
    write.write_all(&MAGIC).await?;
    write_frame(write, &hello).await?;
    Ok(write.flush().await?)
}

async fn hear<R: AsyncRead + Unpin>(read: R) -> Result<(FrameReader<R>, Hello), ProtocolError> {
    let mut frames = FrameReader::new(read);
    let read = frames.stream();
    let mut magic = Vec::new();
    while magic.len() < MAGIC.len() {
        let missing = MAGIC.len() - magic.len();
        let mut space = (&mut magic).limit(missing);
        let ended = read.read_buf(&mut space).await? == 0;
        if !MAGIC.starts_with(&magic) {
            magic.extend_from_slice(read.buffer());
            return Err(ProtocolError::NotAnAgent(plain_text(&magic)));
        }
        if ended {
            return Err(ProtocolError::Broken("It ended before it began.".into()));
        }
    }
    match frames.next().await? {
        Some(frame) if frame.kind == Kind::Hello => {
            let hello = value::read(&frame.payload)
                .map_err(|err| ProtocolError::Broken(err.to_string()))?;
            Ok((frames, hello))
        }
        _ => Err(ProtocolError::Broken("There was no hello.".into())),
    }
}

/// What was said in place of a hello, or beside it. `wsl.exe` writes its own errors in UTF-16, in the language of
/// Windows, and the shell writes in UTF-8, so each line can be either.
pub(crate) fn plain_text(mut bytes: &[u8]) -> String {
    let mut text = String::new();
    while !bytes.is_empty() {
        let (units, _) = bytes.as_chunks::<2>();
        let end = bytes.iter().position(|byte| *byte == b'\n');
        let end = end.map_or(bytes.len(), |end| end + 1);
        if is_utf8_line(bytes, end) || units.iter().all(|unit| unit[1] != 0) {
            text += &String::from_utf8_lossy(&bytes[..end]);
            bytes = &bytes[end..];
        } else {
            let end = units.iter().position(|unit| unit == b"\n\0");
            let end = end.map_or(units.len(), |end| end + 1);
            let line: Vec<u16> = units[..end]
                .iter()
                .map(|u| u16::from_le_bytes(*u))
                .collect();
            text += &String::from_utf16_lossy(&line);
            // A last byte alone is half a character.
            bytes = bytes
                .get(end * 2..)
                .filter(|rest| rest.len() > 1)
                .unwrap_or_default();
        }
    }
    let text = text.replace(['\0', '\u{feff}'], "");
    text.trim().chars().take(1000).collect()
}

/// Whether the line up to `end` is UTF-8. In UTF-16 it has zeros or other control characters in it,
/// or a zero after it, or is not valid.
fn is_utf8_line(bytes: &[u8], end: usize) -> bool {
    let control = |c: char| c.is_control() && !c.is_whitespace() && c != '\u{1b}';
    bytes.get(end) != Some(&0)
        && std::str::from_utf8(&bytes[..end]).is_ok_and(|line| !line.contains(control))
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt, duplex, split};

    use super::{Hello, PROTOCOL, shake_hands};
    use crate::protocol::ProtocolError;

    fn hello(protocol: u32, version: &str) -> Hello {
        Hello {
            protocol,
            version: version.into(),
        }
    }

    /// What each side hears, over a pipe that holds one byte at a time.
    async fn meet(app: &Hello, agent: &Hello) -> [Result<Hello, ProtocolError>; 2] {
        let (near, far) = duplex(1);
        let one = |stream, ours: Hello| async move {
            let (read, mut write) = split(stream);
            let result = shake_hands(read, &mut write, &ours).await;
            // The stream stays open until the other side is done as well.
            (result.map(|(_, theirs)| theirs), write)
        };
        let ((app, _near), (agent, _far)) =
            tokio::join!(one(near, app.clone()), one(far, agent.clone()));
        [app, agent]
    }

    /// What the app makes of an other side that says `bytes` and stops.
    async fn hear(bytes: &[u8]) -> ProtocolError {
        let mut write = Vec::new();
        let ours = hello(PROTOCOL, "1.0.0");
        match shake_hands(bytes, &mut write, &ours).await {
            Ok(_) => panic!("they shook hands"),
            Err(error) => error,
        }
    }

    #[tokio::test]
    async fn both_sides_hear_who_the_other_is() {
        let (app, agent) = (hello(PROTOCOL, "1.2.0"), hello(PROTOCOL, "1.1.0"));
        assert_eq!(meet(&app, &agent).await, [Ok(agent), Ok(app)]);
    }

    #[tokio::test]
    async fn another_version_of_the_protocol_is_refused_by_both() {
        let [app, agent] = meet(&hello(2, "2.0.0"), &hello(1, "1.0.0")).await;
        assert_eq!(app, Err(ProtocolError::Version { ours: 2, theirs: 1 }));
        assert_eq!(agent, Err(ProtocolError::Version { ours: 1, theirs: 2 }));
    }

    #[tokio::test]
    async fn an_error_of_the_shell_is_told() {
        let error = hear(b"bash: agent: not found\n").await;
        assert_eq!(
            error,
            ProtocolError::NotAnAgent("bash: agent: not found".into())
        );
        // Shorter than what an agent starts with.
        assert_eq!(hear(b"no").await, ProtocolError::NotAnAgent("no".into()));
        // As `wsl.exe` writes it.
        for said in [
            "There is no distribution.",
            "Le système n’a pas été trouvé.",
            "ディストリビューションがありません。",
        ] {
            let utf16: Vec<u8> = format!("{said}\r\n")
                .encode_utf16()
                .flat_map(u16::to_le_bytes)
                .collect();
            assert_eq!(hear(&utf16).await, ProtocolError::NotAnAgent(said.into()));

            // With an error of the shell after it, or before it.
            let shell = "bash: agént: not found\n";
            let after = [&utf16, shell.as_bytes()].concat();
            let both = format!("{said}\r\n{}", shell.trim());
            assert_eq!(hear(&after).await, ProtocolError::NotAnAgent(both));
            let before = [shell.as_bytes(), &utf16].concat();
            let both = format!("{shell}{said}");
            assert_eq!(hear(&before).await, ProtocolError::NotAnAgent(both));
        }
    }

    #[tokio::test]
    async fn an_error_of_the_shell_is_told_when_the_shell_does_not_listen() {
        let (near, mut far) = duplex(1024);
        far.write_all(b"not found").await.unwrap();
        drop(far);
        let (read, mut write) = split(near);
        let error = shake_hands(read, &mut write, &hello(PROTOCOL, "1.0.0")).await;
        assert_eq!(
            error.err(),
            Some(ProtocolError::NotAnAgent("not found".into()))
        );
    }

    #[tokio::test]
    async fn a_side_that_says_nothing_is_an_error() {
        let ended = ProtocolError::Broken("It ended before it began.".into());
        assert_eq!(hear(b"").await, ended);
        assert_eq!(hear(b"\0xsc").await, ended);
        assert_eq!(
            hear(b"\0xscode\n").await,
            ProtocolError::Broken("There was no hello.".into())
        );
    }

    /// The start of the stream may never change, or two versions cannot tell that they differ.
    #[tokio::test]
    async fn the_hello_is_the_same_in_every_version() {
        let (near, mut far) = duplex(1024);
        let (read, mut write) = split(near);
        let ours = hello(1, "0.1.0");
        let talk = tokio::spawn(async move { shake_hands(read, &mut write, &ours).await.is_ok() });
        let mut said = [0; 46];
        far.read_exact(&mut said).await.unwrap();
        let expected =
            b"\0xscode\n\x19\0\0\0\0\0\0\0\0\0\0\0\0\x82\xa8protocol\x01\xa7version\xa50.1.0";
        assert_eq!(said, *expected);
        far.write_all(expected).await.unwrap();
        assert!(talk.await.unwrap());
    }
}
