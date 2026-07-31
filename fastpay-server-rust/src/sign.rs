//! Legacy-compatible merchant request signing.

use std::collections::BTreeMap;

/// Generates the uppercase MD5 signature used by existing `FastPay` clients.
#[must_use]
pub fn generate_sign(params: &BTreeMap<String, String>, api_secret: &str) -> String {
    let mut canonical = params
        .iter()
        .filter(|(key, _)| key.as_str() != "sign")
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join("&");
    canonical.push_str("&key=");
    canonical.push_str(api_secret);
    format!("{:X}", md5::compute(canonical))
}

/// Verifies a signature without depending on parameter insertion order.
#[must_use]
pub fn verify_sign(params: &BTreeMap<String, String>, sign: &str, api_secret: &str) -> bool {
    !sign.is_empty() && generate_sign(params, api_secret).eq_ignore_ascii_case(sign)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{generate_sign, verify_sign};

    #[test]
    fn generated_signature_should_match_legacy_contract() {
        let params = BTreeMap::from([
            ("amount".into(), "0.01".into()),
            ("merchantNo".into(), "M10001".into()),
            ("outTradeNo".into(), "ORDER-1".into()),
        ]);

        let signature = generate_sign(&params, "secret");

        assert_eq!(signature, "8CEDBDADAC5028D4B043F00AE3F9B9FF");
    }

    #[test]
    fn verification_should_ignore_hexadecimal_case() {
        let params = BTreeMap::from([("amount".into(), "0.01".into())]);
        let signature = generate_sign(&params, "secret").to_lowercase();

        assert!(verify_sign(&params, &signature, "secret"));
    }
}
