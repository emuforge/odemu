//! What names a title in results: the SHA-1 of its file's data.

/// The SHA-1 of the data, in small hexadecimal digits.
#[must_use]
pub fn identify(data: &[u8]) -> String {
    sha1_smol::Sha1::from(data).digest().to_string()
}
