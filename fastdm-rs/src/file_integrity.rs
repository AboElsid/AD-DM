use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use md5::Md5;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HashStatus {
    #[default]
    Idle,
    Checking,
    CheckingCompletion,
    Failed,
}

impl HashStatus {
    pub fn is_checking(self) -> bool {
        matches!(self, Self::Checking | Self::CheckingCompletion)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HashMatch {
    NoExpected,
    Invalid,
    Pending,
    Match,
    Mismatch,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FileDigests {
    pub sha256: String,
    pub md5: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct FileIntegrity {
    pub expected_sha256: String,
    pub expected_md5: String,
    pub computed: Option<FileDigests>,
    #[serde(skip)]
    pub status: HashStatus,
}

impl FileIntegrity {
    pub fn has_expected_hash(&self) -> bool {
        [self.sha256_match(), self.md5_match()]
            .iter()
            .any(|result| {
                matches!(
                    result,
                    HashMatch::Pending | HashMatch::Match | HashMatch::Mismatch
                )
            })
    }

    pub fn sha256_match(&self) -> HashMatch {
        compare_hash(
            &self.expected_sha256,
            self.computed.as_ref().map(|hashes| hashes.sha256.as_str()),
            64,
        )
    }

    pub fn md5_match(&self) -> HashMatch {
        compare_hash(
            &self.expected_md5,
            self.computed.as_ref().map(|hashes| hashes.md5.as_str()),
            32,
        )
    }
}

fn compare_hash(expected: &str, actual: Option<&str>, length: usize) -> HashMatch {
    let expected = expected.trim();
    if expected.is_empty() {
        return HashMatch::NoExpected;
    }
    if expected.len() != length || !expected.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return HashMatch::Invalid;
    }
    match actual {
        Some(actual) if expected.eq_ignore_ascii_case(actual) => HashMatch::Match,
        Some(_) => HashMatch::Mismatch,
        None => HashMatch::Pending,
    }
}

pub fn compute(path: &Path) -> io::Result<FileDigests> {
    let mut input = File::open(path)?;
    let before = input.metadata()?;
    if !before.is_file() {
        return Err(io::Error::other("Download is not a regular file"));
    }
    let mut sha256 = Sha256::new();
    let mut md5 = Md5::new();
    let mut buffer = vec![0_u8; 256 * 1024];
    let mut bytes_read = 0;
    loop {
        let count = input.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        bytes_read += count as u64;
        sha256.update(&buffer[..count]);
        md5.update(&buffer[..count]);
    }
    let after = input.metadata()?;
    if bytes_read != before.len()
        || before.len() != after.len()
        || before.modified().ok() != after.modified().ok()
    {
        return Err(io::Error::other("Download changed during verification"));
    }
    Ok(FileDigests {
        sha256: format!("{:x}", sha256.finalize()),
        md5: format!("{:x}", md5.finalize()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_valid_hashes_case_insensitively_and_reports_invalid_input() {
        let actual = "abcdef".repeat(11);
        let actual = &actual[..64];
        assert_eq!(
            compare_hash(&format!("  {} ", actual.to_uppercase()), Some(actual), 64),
            HashMatch::Match
        );
        assert_eq!(
            compare_hash(&"0".repeat(64), Some(actual), 64),
            HashMatch::Mismatch
        );
        assert_eq!(compare_hash(&"0".repeat(32), None, 32), HashMatch::Pending);
        assert_eq!(compare_hash(&"z".repeat(32), None, 32), HashMatch::Invalid);
        assert_eq!(compare_hash("", None, 32), HashMatch::NoExpected);
    }

    #[test]
    fn computes_sha256_and_md5_from_the_same_file() {
        let path = std::env::temp_dir().join(format!("addm-integrity-{}", uuid::Uuid::new_v4()));
        std::fs::write(&path, b"abc").unwrap();
        let hashes = compute(&path);
        std::fs::remove_file(path).unwrap();
        let hashes = hashes.unwrap();
        assert_eq!(
            hashes.sha256,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(hashes.md5, "900150983cd24fb0d6963f7d28e17f72");
    }
}
