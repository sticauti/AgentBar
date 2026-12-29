use super::*;
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use windows_sys::Win32::Security::Cryptography::*;
use zeroize::{Zeroize, Zeroizing};

const PREFIX: &str = "dpapi:v1:";

fn dpapi(input: &[u8], encrypt: bool) -> Option<Zeroizing<Vec<u8>>> {
    let data = CRYPT_INTEGER_BLOB {
        cbData: input.len().try_into().ok()?,
        pbData: input.as_ptr().cast_mut(),
    };
    unsafe {
        let mut out: CRYPT_INTEGER_BLOB = zeroed();
        let ok = if encrypt {
            CryptProtectData(
                &data,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &data,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        if ok == 0 || out.pbData.is_null() {
            return None;
        }
        let bytes = std::slice::from_raw_parts_mut(out.pbData, out.cbData as usize);
        let copy = Zeroizing::new(bytes.to_vec());
        bytes.zeroize();
        LocalFree(out.pbData as _);
        Some(copy)
    }
}
pub fn encode(password: &str) -> Option<String> {
    let mut salt = [0; 16];
    getrandom::fill(&mut salt).ok()?;
    let salt = SaltString::encode_b64(&salt).ok()?;
    let hash = Zeroizing::new(
        Argon2::default()
            .hash_password(password.as_bytes(), &salt)
            .ok()?
            .to_string(),
    );
    let sealed = dpapi(hash.as_bytes(), true)?;
    Some(format!("{PREFIX}{}", hex::encode(&*sealed)))
}
pub fn legacy(value: &str) -> bool {
    value.starts_with("$argon2id$")
}
pub fn verify(value: &str, password: &str) -> Option<bool> {
    let decrypted;
    let phc = if legacy(value) {
        value
    } else {
        let blob = value.strip_prefix(PREFIX)?;
        if blob.len() > 8192 {
            return None;
        }
        decrypted = dpapi(&hex::decode(blob).ok()?, false)?;
        std::str::from_utf8(&decrypted).ok()?
    };
    let parsed = PasswordHash::new(phc).ok()?;
    if parsed.algorithm.as_str() != "argon2id" {
        return None;
    }
    Some(
        Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok(),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_roundtrip() {
        let sample = "  Test7 words 🪴  ";
        let stored = encode(sample).unwrap();
        assert!(stored.starts_with(PREFIX));
        assert!(!stored.contains(sample) && !stored.contains("argon2id"));
        assert_eq!(verify(&stored, sample), Some(true));
        assert_eq!(verify(&stored, sample.trim()), Some(false));
        assert_eq!(verify(&stored, &sample.to_lowercase()), Some(false));
        assert_eq!(verify(&stored[..stored.len() - 16], sample), None);
    }
    #[test]
    fn legacy_pin() {
        let salt = SaltString::encode_b64(&[42; 16]).unwrap();
        let phc = Argon2::default()
            .hash_password(b"1234", &salt)
            .unwrap()
            .to_string();
        assert_eq!(verify(&phc, "1234"), Some(true));
        assert_eq!(verify("", "1234"), None);
    }
}
