//! The content of a frame: MessagePack, with the names of the fields in it. A field that one side
//! does not know is skipped, and one that is missing takes its `#[serde(default)]`, so a field can
//! be added without breaking the other side.

use rmp_serde::config::BytesMode;
use rmp_serde::{Serializer, decode, encode};
use serde::Serialize;
use serde::de::DeserializeOwned;

/// Adds `value` to the end of `bytes`. Fails for what MessagePack or serde cannot hold, such as a
/// path that is not Unicode.
pub(crate) fn write<T: Serialize>(bytes: &mut Vec<u8>, value: &T) -> Result<(), encode::Error> {
    // A `Vec<u8>` goes as bytes, not as a list of numbers, which takes up to twice the room.
    let mut serializer = Serializer::new(bytes)
        .with_struct_map()
        .with_bytes(BytesMode::ForceAll);
    value.serialize(&mut serializer)
}

pub(crate) fn read<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, decode::Error> {
    rmp_serde::from_slice(bytes)
}

#[cfg(test)]
mod tests {
    use serde::{Deserialize, Serialize};

    use super::{read, write};

    fn bytes<T: Serialize>(value: &T) -> Vec<u8> {
        let mut bytes = Vec::new();
        write(&mut bytes, value).unwrap();
        bytes
    }

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Old {
        path: String,
    }

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct New {
        path: String,
        #[serde(default)]
        depth: u32,
    }

    #[test]
    fn a_field_can_be_added() {
        let new = New {
            path: "/home".into(),
            depth: 2,
        };
        let old = Old {
            path: "/home".into(),
        };
        assert_eq!(read::<Old>(&bytes(&new)).unwrap(), old);
        assert_eq!(
            read::<New>(&bytes(&old)).unwrap(),
            New {
                path: "/home".into(),
                depth: 0
            }
        );
    }

    #[test]
    fn bytes_take_their_own_size() {
        let content = vec![0xff_u8; 100_000];
        let sent = bytes(&content);
        assert!(sent.len() < content.len() + 10, "{} bytes", sent.len());
        assert_eq!(read::<Vec<u8>>(&sent).unwrap(), content);
    }

    /// VS Code's "round trips numbers" and "read/write, object data".
    #[test]
    fn numbers_and_text_come_back_the_same() {
        for number in [0, 1, -1, 12345, -12345, i64::MAX, i64::MIN] {
            assert_eq!(read::<i64>(&bytes(&number)).unwrap(), number);
        }
        let data = (std::f64::consts::PI, "bar".to_owned(), true, vec!['H', 'é']);
        assert_eq!(
            read::<(f64, String, bool, Vec<char>)>(&bytes(&data)).unwrap(),
            data
        );
    }
}
