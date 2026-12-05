//! Streaming file checksums.
//!
//! Files are read once in fixed-size blocks, so memory use stays flat no matter
//! how large the file is. Both digests can be produced from a single pass, which
//! is what the checksum dialog uses.

use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use md5::{Digest as _, Md5};
use sha2::Sha256;
use thiserror::Error;

const BLOCK: usize = 64 * 1024;

/// A supported hash algorithm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Algorithm {
    Sha256,
    Md5,
}

impl Algorithm {
    /// Short display name used by the UI.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Sha256 => "SHA-256",
            Self::Md5 => "MD5",
        }
    }
}

/// Both digests of one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checksums {
    pub sha256: String,
    pub md5: String,
}

/// A hashing failure, with the file that could not be read.
#[derive(Debug, Error)]
#[error("{path}: {source}")]
pub struct HashError {
    pub path: PathBuf,
    #[source]
    pub source: io::Error,
}

/// Hashes `path` with `algorithm` and returns a lower-case hex digest.
pub fn hash_file(path: &Path, algorithm: Algorithm) -> Result<String, HashError> {
    match algorithm {
        Algorithm::Sha256 => digest(path, Sha256::new()),
        Algorithm::Md5 => digest(path, Md5::new()),
    }
}

/// Hashes `path` with SHA-256 and MD5 in one pass over the file.
pub fn checksums(path: &Path) -> Result<Checksums, HashError> {
    let mut file =
        File::open(path).map_err(|source| HashError { path: path.to_path_buf(), source })?;
    let mut sha = Sha256::new();
    let mut md5 = Md5::new();
    let mut buffer = vec![0_u8; BLOCK];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|source| HashError { path: path.to_path_buf(), source })?;
        if read == 0 {
            break;
        }
        sha.update(&buffer[..read]);
        md5.update(&buffer[..read]);
    }
    Ok(Checksums { sha256: hex(&sha.finalize()), md5: hex(&md5.finalize()) })
}

fn digest<D: sha2::Digest>(path: &Path, mut hasher: D) -> Result<String, HashError> {
    let mut file =
        File::open(path).map_err(|source| HashError { path: path.to_path_buf(), source })?;
    let mut buffer = vec![0_u8; BLOCK];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|source| HashError { path: path.to_path_buf(), source })?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex(&hasher.finalize()))
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        text.push(char::from(DIGITS[usize::from(byte >> 4)]));
        text.push(char::from(DIGITS[usize::from(byte & 0x0f)]));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_vectors_for_abc() {
        let dir = tempfile::tempdir().expect("temp dir");
        let file = dir.path().join("abc.txt");
        std::fs::write(&file, b"abc").expect("write");
        let both = checksums(&file).expect("hash");
        assert_eq!(both.sha256, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(both.md5, "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(hash_file(&file, Algorithm::Sha256).expect("sha"), both.sha256);
        assert_eq!(hash_file(&file, Algorithm::Md5).expect("md5"), both.md5);
    }

    #[test]
    fn empty_file_has_known_digests() {
        let dir = tempfile::tempdir().expect("temp dir");
        let file = dir.path().join("empty");
        std::fs::write(&file, b"").expect("write");
        let both = checksums(&file).expect("hash");
        assert_eq!(both.sha256, "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(both.md5, "d41d8cd98f00b204e9800998ecf8427e");
    }

    #[test]
    fn missing_file_is_a_clean_error() {
        let err = hash_file(Path::new("Z:\\definitely\\missing"), Algorithm::Sha256);
        assert!(matches!(err, Err(HashError { .. })));
    }
}
