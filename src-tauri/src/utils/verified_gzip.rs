//! A gzip stream received chunk by chunk and decompressed into a file as it
//! comes (Plumed fork, written with Claude Code). Both sides are checked
//! against their expected size and SHA-256: the compressed bytes received and
//! the decompressed bytes written. Used by the medical data updates, whose
//! signed manifest gives both.
//!
//! Zip bomb guard: the decompressed bytes go through a [`VerifiedFile`],
//! which refuses anything past the expected size before writing it, and the
//! decoder inflates into a fixed 32 KiB buffer, so a stream inflating to
//! 100 GB stops after `size` bytes on disk and a few KiB in memory. The
//! compressed bytes are capped the same way.

use std::io::{self, Write};
use std::path::Path;

use flate2::write::GzDecoder;

use super::verified_file::{Expected, VerifiedFile, VerifyError};

pub struct VerifiedGzip {
    compressed: Expected,
    decoder: GzDecoder<Capped>,
}

impl VerifiedGzip {
    /// Creates (or empties) `path`, which receives the decompressed bytes.
    pub fn create(
        path: &Path,
        compressed_size: u64,
        compressed_sha256: &str,
        size: u64,
        sha256: &str,
    ) -> io::Result<Self> {
        Ok(Self {
            compressed: Expected::new(compressed_size, compressed_sha256),
            decoder: GzDecoder::new(Capped(VerifiedFile::create(path, size, sha256)?)),
        })
    }

    /// Decompresses `chunk` (compressed bytes) into the file.
    pub fn write(&mut self, chunk: &[u8]) -> Result<(), VerifyError> {
        self.compressed.update(chunk)?;
        self.decoder.write_all(chunk).map_err(decode_error)
    }

    /// Checks the gzip trailer (CRC and length), both sizes and hashes, and
    /// flushes the file to disk.
    pub fn finish(mut self) -> Result<(), VerifyError> {
        self.decoder.try_finish().map_err(decode_error)?;
        self.compressed.check()?;
        let Capped(file) = self.decoder.finish().map_err(decode_error)?;
        file.finish()
    }
}

/// The decompressed side: a [`VerifiedFile`] as an [`io::Write`] for the
/// decoder, its size refusal carried through as [`TooLong`].
struct Capped(VerifiedFile);

#[derive(Debug)]
struct TooLong;

impl std::fmt::Display for TooLong {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("decompressed data longer than expected")
    }
}

impl std::error::Error for TooLong {}

impl Write for Capped {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self.0.write(buf) {
            Ok(()) => Ok(buf.len()),
            Err(VerifyError::Mismatch) => Err(io::Error::other(TooLong)),
            Err(VerifyError::Io(e)) => Err(e),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A corrupt stream (bad header, deflate data or trailer, data after the
/// end) or too much output is a mismatch; anything else is the disk's error.
fn decode_error(e: io::Error) -> VerifyError {
    let too_long = e.get_ref().is_some_and(|inner| inner.is::<TooLong>());
    match e.kind() {
        _ if too_long => VerifyError::Mismatch,
        io::ErrorKind::InvalidInput
        | io::ErrorKind::InvalidData
        | io::ErrorKind::WriteZero
        | io::ErrorKind::UnexpectedEof => VerifyError::Mismatch,
        _ => VerifyError::Io(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::verified_file::hex_of;
    use std::fs;

    fn temp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("plumed-gzip-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        dir.join(name)
    }

    fn sha(bytes: &[u8]) -> String {
        hex_of(ring::digest::digest(&ring::digest::SHA256, bytes).as_ref())
    }

    fn gzip(bytes: &[u8]) -> Vec<u8> {
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
        encoder.write_all(bytes).unwrap();
        encoder.finish().unwrap()
    }

    /// Feeds `compressed` in 1000 byte chunks, as a download would.
    fn receive(
        path: &Path,
        compressed: &[u8],
        declared: (u64, &str),
        plain: (u64, &str),
    ) -> Result<(), VerifyError> {
        let mut file = VerifiedGzip::create(path, declared.0, declared.1, plain.0, plain.1)?;
        for chunk in compressed.chunks(1000) {
            file.write(chunk)?;
        }
        file.finish()
    }

    fn text() -> Vec<u8> {
        (0..20_000)
            .map(|i| format!("rule {i}: paracétamol\n"))
            .collect::<String>()
            .into_bytes()
    }

    #[test]
    fn decompresses_the_expected_stream() {
        let plain = text();
        let compressed = gzip(&plain);
        assert!(compressed.len() < plain.len() / 5);
        let path = temp("ok");
        let declared = (compressed.len() as u64, sha(&compressed));
        let expected = (plain.len() as u64, sha(&plain));
        receive(
            &path,
            &compressed,
            (declared.0, &declared.1),
            (expected.0, &expected.1),
        )
        .unwrap();
        assert_eq!(fs::read(&path).unwrap(), plain);
    }

    #[test]
    fn stops_a_zip_bomb_at_the_declared_size() {
        // 50 MB of zeros gzip to about 50 KB.
        let bomb = gzip(&vec![0u8; 50_000_000]);
        assert!(bomb.len() < 100_000);
        let path = temp("bomb");
        let declared = sha(&bomb);
        let result = receive(
            &path,
            &bomb,
            (bomb.len() as u64, &declared),
            (1000, &sha(b"x")),
        );
        assert!(matches!(result, Err(VerifyError::Mismatch)));
        assert!(fs::metadata(&path).unwrap().len() <= 1000);
    }

    #[test]
    fn refuses_a_stream_other_than_the_signed_one() {
        let plain = text();
        let compressed = gzip(&plain);
        let (size, hash) = (plain.len() as u64, sha(&plain));
        let path = temp("other");

        // Same decompressed bytes, another compressed stream (signed hash differs).
        let mut other = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        other.write_all(&plain).unwrap();
        let other = other.finish().unwrap();
        let declared = sha(&compressed);
        let result = receive(
            &path,
            &other,
            (other.len() as u64, &declared),
            (size, &hash),
        );
        assert!(matches!(result, Err(VerifyError::Mismatch)));

        // More compressed bytes than declared.
        let result = receive(&path, &compressed, (100, &declared), (size, &hash));
        assert!(matches!(result, Err(VerifyError::Mismatch)));

        // Wrong decompressed hash.
        let len = compressed.len() as u64;
        let result = receive(&path, &compressed, (len, &declared), (size, &sha(b"x")));
        assert!(matches!(result, Err(VerifyError::Mismatch)));
    }

    #[test]
    fn refuses_a_broken_stream() {
        let plain = text();
        let compressed = gzip(&plain);
        let (size, hash) = (plain.len() as u64, sha(&plain));
        let path = temp("broken");
        let cases: Vec<Vec<u8>> = vec![
            compressed[..compressed.len() - 4].to_vec(),
            compressed[..compressed.len() / 2].to_vec(),
            [compressed.as_slice(), b"trailing garbage"].concat(),
            [compressed.as_slice(), compressed.as_slice()].concat(),
            plain.clone(),
            {
                let mut flipped = compressed.clone();
                let middle = flipped.len() / 2;
                flipped[middle] ^= 0xff;
                flipped
            },
        ];
        for case in cases {
            // Declared as itself, so only the gzip checks can refuse it.
            let declared = sha(&case);
            let result = receive(&path, &case, (case.len() as u64, &declared), (size, &hash));
            assert!(matches!(result, Err(VerifyError::Mismatch)), "{result:?}");
        }
    }
}
