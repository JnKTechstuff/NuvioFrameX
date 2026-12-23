//! What tells one video file from another whatever it is called: its size
//! and its first and last 64 KB.

use crate::source::ByteSource;
use std::io;
use std::time::Instant;

/// Bytes read at each end.
pub const REGION: usize = 65_536;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MovieHash {
    pub hash: String,
    pub size: u64,
    /// Modification time of the original file, in Unix seconds when available.
    pub modified: Option<i64>,
}

const KEY: &str = "file:";

impl MovieHash {
    /// The file as one word: `file:<size>:<hash>`.
    pub fn key(&self) -> String {
        format!("{KEY}{}:{}", self.size, self.hash)
    }
}

/// The start of the [key](MovieHash::key) of every file of `size` bytes.
pub fn key_start(size: u64) -> String {
    format!("{KEY}{size}:")
}

/// The size of the file a [key](MovieHash::key) is of; `None` for a word
/// that isn't one.
pub fn key_size(key: &str) -> Option<u64> {
    key.strip_prefix(KEY)?.split_once(':')?.0.parse().ok()
}

/// Fingerprints two regions of a separately opened original file. Unsupported
/// or small files return `None` without any reads. The deadline and cancel
/// check bound the job between reads. The reader must bound its own I/O waits.
pub fn movie_hash(
    source: &dyn ByteSource,
    deadline: Instant,
    cancelled: impl Fn() -> bool,
) -> io::Result<Option<MovieHash>> {
    if source.streamed() || !source.efficient_random_access() {
        return Ok(None);
    }
    let Some(size) = source.size().filter(|&size| size >= 2 * REGION as u64) else {
        return Ok(None);
    };
    let mut hash = size;
    let mut bytes = vec![0u8; REGION];
    let check = || -> io::Result<()> {
        if cancelled() {
            Err(io::ErrorKind::Interrupted.into())
        } else if Instant::now() >= deadline {
            Err(io::ErrorKind::TimedOut.into())
        } else {
            Ok(())
        }
    };
    for offset in [0, size - REGION as u64] {
        let mut filled = 0;
        while filled < bytes.len() {
            check()?;
            let read = source.read_at(offset + filled as u64, &mut bytes[filled..])?;
            if read == 0 || read > bytes.len() - filled {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            filled += read;
        }
        for &word in bytes.as_chunks::<8>().0 {
            hash = hash.wrapping_add(u64::from_le_bytes(word));
        }
    }
    check()?;
    Ok(Some(MovieHash {
        hash: format!("{hash:016x}"),
        size,
        modified: source.modified(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    struct Reader {
        len: u64,
        bytes_per_read: usize,
        efficient: bool,
        streamed: bool,
        reads: AtomicUsize,
    }

    impl ByteSource for Reader {
        fn size(&self) -> Option<u64> {
            Some(self.len)
        }
        fn read_at(&self, offset: u64, out: &mut [u8]) -> io::Result<usize> {
            self.reads.fetch_add(1, Ordering::Relaxed);
            let len = out.len().min(self.bytes_per_read);
            for (i, value) in out[..len].iter_mut().enumerate() {
                *value = (offset + i as u64) as u8;
            }
            Ok(len)
        }
        fn describe(&self) -> String {
            "test file".to_owned()
        }
        fn efficient_random_access(&self) -> bool {
            self.efficient
        }
        fn streamed(&self) -> bool {
            self.streamed
        }
    }

    const LEN: u64 = 3 * REGION as u64 + 1;

    fn reader() -> Reader {
        Reader {
            len: LEN,
            bytes_per_read: 2137,
            efficient: true,
            streamed: false,
            reads: AtomicUsize::new(0),
        }
    }

    fn deadline() -> Instant {
        Instant::now() + Duration::from_secs(2)
    }

    #[test]
    fn hashes_two_complete_regions_despite_short_reads() {
        let file = reader();
        assert_eq!(
            movie_hash(&file, deadline(), || false).unwrap(),
            Some(MovieHash {
                hash: "c0803fffbf822001".into(),
                size: LEN,
                modified: None,
            })
        );
        assert_eq!(file.reads.load(Ordering::Relaxed), 62);
    }

    #[test]
    fn a_key_starts_with_the_size() {
        let hash = movie_hash(&reader(), deadline(), || false)
            .unwrap()
            .unwrap();
        let key = hash.key();
        assert_eq!(key, format!("file:{LEN}:c0803fffbf822001"));
        assert!(key.starts_with(&key_start(LEN)));
        assert_eq!(key_size(&key), Some(LEN));
        assert_eq!(key_size("movie:imdb:133093"), None);
    }

    #[test]
    fn skips_or_stops_reads_when_they_cannot_produce_a_hash() {
        for file in [
            Reader {
                efficient: false,
                ..reader()
            },
            Reader {
                streamed: true,
                ..reader()
            },
            Reader {
                len: 2 * REGION as u64 - 1,
                ..reader()
            },
        ] {
            assert_eq!(movie_hash(&file, deadline(), || false).unwrap(), None);
            assert_eq!(file.reads.load(Ordering::Relaxed), 0);
        }
        let file = reader();
        let checks = Cell::new(0);
        let error = movie_hash(&file, deadline(), || {
            checks.set(checks.get() + 1);
            checks.get() == 2
        })
        .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::Interrupted);
        assert_eq!(file.reads.load(Ordering::Relaxed), 1);
        let error = movie_hash(&file, Instant::now(), || false).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
        let no_bytes = Reader {
            bytes_per_read: 0,
            ..reader()
        };
        assert_eq!(
            movie_hash(&no_bytes, deadline(), || false)
                .unwrap_err()
                .kind(),
            io::ErrorKind::UnexpectedEof
        );
    }
}
