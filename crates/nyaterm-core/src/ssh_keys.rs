use ssh_key::PrivateKey;
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
#[error("invalid or unsupported binary private key; expected PKCS#8 DER")]
pub struct SshKeyImportError;

/// Preserve text imports and wrap validated PKCS#8 DER without decrypting it.
/// Stored credentials remain text, including encrypted containers.
pub fn normalize_private_key_import(
    bytes: &[u8],
) -> Result<crate::SecretString, SshKeyImportError> {
    let label = if pkcs8::PrivateKeyInfoRef::try_from(bytes).is_ok() {
        Some("PRIVATE KEY")
    } else if pkcs8::EncryptedPrivateKeyInfoRef::try_from(bytes).is_ok() {
        Some("ENCRYPTED PRIVATE KEY")
    } else {
        None
    };
    if let Some(label) = label {
        let document = pkcs8::SecretDocument::try_from(bytes).map_err(|_| SshKeyImportError)?;
        let pem = document
            .to_pem(label, pkcs8::LineEnding::LF)
            .map_err(|_| SshKeyImportError)?;
        return Ok(pem.as_str().into());
    }
    let text = std::str::from_utf8(bytes).map_err(|_| SshKeyImportError)?;
    // Do not accept malformed binary DER merely because its bytes happen to be UTF-8.
    if text
        .chars()
        .any(|ch| ch.is_control() && !matches!(ch, '\n' | '\r' | '\t'))
    {
        return Err(SshKeyImportError);
    }
    Ok(text.into())
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PublicKeyCopyError {
    #[error("invalid or unsupported OpenSSH private key")]
    InvalidPrivateKey,
    #[error("failed to encode SSH public key")]
    Encoding,
}

pub fn derive_public_key_for_copy(content: &str) -> Result<String, PublicKeyCopyError> {
    // The public section is readable without decrypting an OpenSSH private payload.
    let key =
        PrivateKey::from_openssh(content).map_err(|_| PublicKeyCopyError::InvalidPrivateKey)?;
    key.public_key()
        .to_openssh()
        .map_err(|_| PublicKeyCopyError::Encoding)
}

#[cfg(test)]
pub(crate) fn test_ed25519_key(encrypted: bool) -> PrivateKey {
    let mut rng = rand::rng();
    let mut key = PrivateKey::random(&mut rng, ssh_key::Algorithm::Ed25519).unwrap();
    key.set_comment("user@example.com");
    if encrypted {
        key.encrypt(&mut rng, "fixture").unwrap()
    } else {
        key
    }
}

#[cfg(test)]
mod tests {
    use super::{PublicKeyCopyError, derive_public_key_for_copy, test_ed25519_key};
    use ssh_key::{LineEnding, PublicKey};

    #[test]
    fn encrypted_container_public_key_does_not_require_a_passphrase() {
        let key = test_ed25519_key(true);
        assert!(key.is_encrypted());
        let encrypted = key.to_openssh(LineEnding::LF).unwrap();
        let public = derive_public_key_for_copy(&encrypted).expect("public key");
        PublicKey::from_openssh(&public).expect("valid OpenSSH public key");
        assert_eq!(public, key.public_key().to_openssh().expect("encode"));
    }

    #[test]
    fn unencrypted_container_returns_standard_public_key() {
        let key = test_ed25519_key(false);
        let plain = key.to_openssh(LineEnding::LF).unwrap();
        let public = derive_public_key_for_copy(&plain).expect("public key");
        assert_eq!(public, key.public_key().to_openssh().unwrap());
        assert!(public.starts_with("ssh-ed25519 "));
        assert!(public.ends_with(" user@example.com"));
    }

    #[test]
    fn invalid_and_pem_keys_return_redacted_errors() {
        for content in [
            "secret-data",
            "-----BEGIN PRIVATE KEY-----\nsecret\n-----END PRIVATE KEY-----",
        ] {
            let error = derive_public_key_for_copy(content).expect_err("invalid key");
            assert_eq!(error, PublicKeyCopyError::InvalidPrivateKey);
            assert!(!error.to_string().contains(content));
        }
    }
}

#[cfg(test)]
mod security_key_tests {
    use super::derive_public_key_for_copy;
    use ssh_key::{LineEnding, PrivateKey, private::SkEd25519, public};

    #[test]
    fn imported_hardware_reference_exposes_its_public_key_without_device_access() {
        let public_key = public::Ed25519PublicKey([41; 32]);
        let key = PrivateKey::from(
            SkEd25519::new(public::SkEd25519::new(public_key, "ssh:"), 1, vec![9; 32]).unwrap(),
        );
        let pem = key.to_openssh(LineEnding::LF).unwrap();
        let public = derive_public_key_for_copy(&pem).unwrap();
        assert!(public.starts_with("sk-ssh-ed25519@openssh.com "));
        assert_eq!(public, key.public_key().to_openssh().unwrap());
    }
}

#[cfg(test)]
mod sm2_tests {
    use super::derive_public_key_for_copy;
    use ssh_key::{
        LineEnding, PrivateKey,
        private::{KeypairData, Sm2Keypair},
    };

    #[test]
    fn imported_sm2_key_exposes_its_public_key() {
        let key = PrivateKey::new(
            KeypairData::Sm2(Sm2Keypair::from_bytes(&[1; 32]).unwrap()),
            "fixture",
        )
        .unwrap();
        let pem = key.to_openssh(LineEnding::LF).unwrap();
        let public = derive_public_key_for_copy(&pem).unwrap();
        assert!(public.starts_with("sm2 "));
        assert_eq!(public, key.public_key().to_openssh().unwrap());
    }
}

#[cfg(test)]
mod import_tests {
    use super::normalize_private_key_import;
    use pkcs8::{AlgorithmIdentifierRef, ObjectIdentifier, PrivateKeyInfoRef, SecretDocument};

    #[test]
    fn der_is_normalized_without_changing_payload_and_text_is_preserved() {
        let scalar = [7u8; 32];
        let info = PrivateKeyInfoRef::new(
            AlgorithmIdentifierRef {
                oid: ObjectIdentifier::new_unwrap("1.3.101.112"),
                parameters: None,
            },
            pkcs8::der::asn1::OctetStringRef::new(&scalar).unwrap(),
        );
        let doc = SecretDocument::try_from(info).unwrap();
        let text = normalize_private_key_import(doc.as_bytes()).unwrap();
        let (label, decoded) = SecretDocument::from_pem(text.expose_secret()).unwrap();
        assert_eq!(label, "PRIVATE KEY");
        assert_eq!(decoded.as_bytes(), doc.as_bytes());
        assert_eq!(normalize_private_key_import(text.as_bytes()).unwrap(), text);
        let legacy = "legacy text\r\n";
        assert_eq!(
            normalize_private_key_import(legacy.as_bytes())
                .unwrap()
                .expose_secret(),
            legacy
        );
        assert!(normalize_private_key_import(&doc.as_bytes()[..doc.as_bytes().len() - 1]).is_err());
        assert!(normalize_private_key_import(&[0x30, 0x00]).is_err());
        assert!(normalize_private_key_import(&[0xff, 0xfe]).is_err());
    }
}

#[cfg(test)]
mod encrypted_import_tests {
    use super::normalize_private_key_import;
    use pkcs8::{EncryptedPrivateKeyInfoRef, SecretDocument, der::asn1::OctetStringRef, pkcs5};

    #[test]
    fn encrypted_der_wrapper_preserves_ciphertext_without_requesting_password() {
        let parameters =
            pkcs5::pbes2::Parameters::generate_pbkdf2_sha256_aes256cbc(2048, &[7; 16], [8; 16])
                .unwrap();
        let ciphertext = [0x8a; 48];
        let info = EncryptedPrivateKeyInfoRef {
            encryption_algorithm: pkcs5::EncryptionScheme::Pbes2(parameters),
            encrypted_data: OctetStringRef::new(&ciphertext).unwrap(),
        };
        let document = SecretDocument::try_from(info).unwrap();
        let pem = normalize_private_key_import(document.as_bytes()).unwrap();
        let (label, decoded) = SecretDocument::from_pem(pem.expose_secret()).unwrap();
        assert_eq!(label, "ENCRYPTED PRIVATE KEY");
        assert_eq!(decoded.as_bytes(), document.as_bytes());
        assert!(
            normalize_private_key_import(&document.as_bytes()[..document.as_bytes().len() - 1])
                .is_err()
        );
    }
}
