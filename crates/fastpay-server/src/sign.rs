//! Ed25519 merchant request signing.

use std::collections::BTreeMap;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use rand::Rng;
use thiserror::Error;

/// Name exposed to API clients and documentation.
pub const SIGNATURE_ALGORITHM: &str = "Ed25519";

/// A newly generated Ed25519 signing key pair encoded as standard Base64.
#[derive(Clone, PartialEq, Eq)]
pub struct Ed25519KeyPair {
    /// Public key used for verification.
    pub public_key: String,
    /// Private 32-byte seed used for signing.
    pub private_key: String,
}

/// Errors caused by malformed Base64 or invalid Ed25519 key material.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum MerchantSignatureError {
    /// The private key must decode to an Ed25519 32-byte seed.
    #[error("无效的 Ed25519 私钥")]
    InvalidPrivateKey,
    /// The public key must decode to a valid Ed25519 32-byte public key.
    #[error("无效的 Ed25519 公钥")]
    InvalidPublicKey,
}

/// Generates a fresh Ed25519 key pair for platform configuration and tests.
#[must_use]
pub fn generate_key_pair() -> Ed25519KeyPair {
    let mut private_key = [0_u8; 32];
    rand::rng().fill(&mut private_key);
    let signing_key = SigningKey::from_bytes(&private_key);
    Ed25519KeyPair {
        public_key: STANDARD.encode(signing_key.verifying_key().as_bytes()),
        private_key: STANDARD.encode(private_key),
    }
}

/// Validates and canonicalizes a Base64-encoded Ed25519 public key.
///
/// # Errors
///
/// Returns an error unless the input is a standard-Base64-encoded, valid
/// 32-byte Ed25519 public key.
pub fn normalize_public_key(public_key: &str) -> Result<String, MerchantSignatureError> {
    let bytes = STANDARD
        .decode(public_key.trim())
        .map_err(|_| MerchantSignatureError::InvalidPublicKey)?;
    let bytes: [u8; 32] = bytes
        .try_into()
        .map_err(|_| MerchantSignatureError::InvalidPublicKey)?;
    VerifyingKey::from_bytes(&bytes).map_err(|_| MerchantSignatureError::InvalidPublicKey)?;
    Ok(STANDARD.encode(bytes))
}

/// Builds the UTF-8 payload covered by the merchant signature.
///
/// Parameters are sorted by name by `BTreeMap`; `sign` and empty values are
/// excluded. Values are preserved exactly as received.
#[must_use]
pub fn canonicalize(params: &BTreeMap<String, String>) -> String {
    params
        .iter()
        .filter(|(key, value)| key.as_str() != "sign" && !value.is_empty())
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join("&")
}

/// Signs merchant parameters with a Base64-encoded Ed25519 private key.
///
/// # Errors
///
/// Returns an error when the private key is not a Base64-encoded 32-byte seed.
pub fn generate_sign(
    params: &BTreeMap<String, String>,
    private_key: &str,
) -> Result<String, MerchantSignatureError> {
    let signing_key = decode_signing_key(private_key)?;
    let signature = signing_key.sign(canonicalize(params).as_bytes());
    Ok(STANDARD.encode(signature.to_bytes()))
}

/// Derives the Base64 public key for a Base64-encoded private key.
///
/// # Errors
///
/// Returns an error when the private key is not a Base64-encoded 32-byte seed.
pub fn public_key_from_private(private_key: &str) -> Result<String, MerchantSignatureError> {
    let signing_key = decode_signing_key(private_key)?;
    Ok(STANDARD.encode(signing_key.verifying_key().as_bytes()))
}

fn decode_signing_key(private_key: &str) -> Result<SigningKey, MerchantSignatureError> {
    let bytes = STANDARD
        .decode(private_key)
        .map_err(|_| MerchantSignatureError::InvalidPrivateKey)?;
    let seed: [u8; 32] = bytes
        .try_into()
        .map_err(|_| MerchantSignatureError::InvalidPrivateKey)?;
    Ok(SigningKey::from_bytes(&seed))
}

/// Verifies a Base64 Ed25519 signature with the merchant's public key.
#[must_use]
pub fn verify_sign(params: &BTreeMap<String, String>, sign: &str, public_key: &str) -> bool {
    let Ok(public_key) = STANDARD.decode(public_key) else {
        return false;
    };
    let Ok(public_key) = <[u8; 32]>::try_from(public_key) else {
        return false;
    };
    let Ok(verifying_key) = VerifyingKey::from_bytes(&public_key) else {
        return false;
    };
    let Ok(signature) = STANDARD.decode(sign) else {
        return false;
    };
    let Ok(signature) = Signature::from_slice(&signature) else {
        return false;
    };
    verifying_key
        .verify_strict(canonicalize(params).as_bytes(), &signature)
        .is_ok()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{
        canonicalize, generate_key_pair, generate_sign, normalize_public_key, verify_sign,
    };

    #[test]
    fn canonicalize_should_sort_parameters_and_exclude_signature_and_empty_values() {
        let params = BTreeMap::from([
            ("subject".into(), "测试订单".into()),
            ("sign".into(), "not-covered".into()),
            ("empty".into(), String::new()),
            ("amount".into(), "0.01".into()),
        ]);

        assert_eq!(canonicalize(&params), "amount=0.01&subject=测试订单");
    }

    #[test]
    fn generated_signature_should_verify_with_matching_public_key() {
        let params = BTreeMap::from([
            ("amount".into(), "0.01".into()),
            ("merchantNo".into(), "M10001".into()),
        ]);
        let key_pair = generate_key_pair();
        let signature = generate_sign(&params, &key_pair.private_key)
            .unwrap_or_else(|error| panic!("generated private key should sign: {error}"));

        assert!(verify_sign(&params, &signature, &key_pair.public_key));
    }

    #[test]
    fn verification_should_reject_tampered_parameters() {
        let mut params = BTreeMap::from([("amount".into(), "0.01".into())]);
        let key_pair = generate_key_pair();
        let signature = generate_sign(&params, &key_pair.private_key)
            .unwrap_or_else(|error| panic!("generated private key should sign: {error}"));
        params.insert("amount".into(), "100.00".into());

        assert!(!verify_sign(&params, &signature, &key_pair.public_key));
    }

    #[test]
    fn normalize_public_key_should_accept_a_locally_generated_public_key() {
        let key_pair = generate_key_pair();

        assert_eq!(
            normalize_public_key(&format!("  {}\n", key_pair.public_key)),
            Ok(key_pair.public_key)
        );
    }

    #[test]
    fn normalize_public_key_should_reject_non_key_material() {
        assert!(normalize_public_key("not-a-public-key").is_err());
    }
}
