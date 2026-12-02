//! Short-lived guest JWTs for the browser's live subscription. LOCAL/DEV ONLY.
//!
//! `scripts/bootstrap.sh` writes an ES256 key pair to `.vitral-dev/dev-identity.json` (gitignored)
//! and its public half to `scenes/auth.config.json`, so the engine verifies these tokens like any
//! OIDC provider's. The issuer must be `http://localhost/…`, so a token signed here is never mistaken
//! for a real provider's. Anyone who can read the private key can sign in as anyone on that engine:
//! never reuse it outside your machine.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::rand::{SecureRandom, SystemRandom};
use ring::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair};
use serde::Deserialize;
use serde_json::json;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("could not read the dev identity at {path}: {reason} (run scripts/bootstrap.sh)")]
    Missing { path: String, reason: String },

    #[error("the dev identity is invalid: {0}")]
    Invalid(String),

    #[error("could not sign the guest token")]
    Signing,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct IdentityFile {
    issuer: String,
    audience: String,
    private_jwk: PrivateJwk,
}

#[derive(Deserialize)]
struct PrivateJwk {
    kty: String,
    crv: String,
    x: String,
    y: String,
    d: String,
    kid: String,
}

pub struct Identity {
    issuer: String,
    audience: String,
    kid: String,
    key_pair: EcdsaKeyPair,
}

pub struct GuestToken {
    pub token: String,
    pub expires_at: u64,
}

impl Identity {
    pub fn load(path: &str) -> Result<Self, Error> {
        let contents = std::fs::read_to_string(path).map_err(|error| Error::Missing {
            path: path.to_owned(),
            reason: error.kind().to_string(),
        })?;

        Self::from_json(&contents)
    }

    pub fn from_json(contents: &str) -> Result<Self, Error> {
        let file: IdentityFile = serde_json::from_str(contents).map_err(|error| Error::Invalid(error.to_string()))?;
        let jwk = file.private_jwk;

        assert_local_issuer(&file.issuer)?;
        if jwk.kty != "EC" || jwk.crv != "P-256" || jwk.kid.is_empty() {
            return Err(Error::Invalid("not an EC P-256 key with a kid".into()));
        }

        let decode = |field: &str, value: &str| {
            URL_SAFE_NO_PAD
                .decode(value)
                .ok()
                .filter(|bytes| bytes.len() == 32)
                .ok_or_else(|| Error::Invalid(format!("`{field}` is not 32 bytes of base64url")))
        };
        let private_key = decode("d", &jwk.d)?;
        let mut public_key = vec![0x04];
        public_key.extend(decode("x", &jwk.x)?);
        public_key.extend(decode("y", &jwk.y)?);

        let key_pair = EcdsaKeyPair::from_private_key_and_public_key(
            &ECDSA_P256_SHA256_FIXED_SIGNING,
            &private_key,
            &public_key,
            &SystemRandom::new(),
        )
        .map_err(|error| Error::Invalid(error.to_string()))?;

        Ok(Self {
            issuer: file.issuer,
            audience: file.audience,
            kid: jwk.kid,
            key_pair,
        })
    }

    /// Signs `{iss, aud, sub, name, iat, nbf, exp}` with ES256 (JWS signature `r || s`).
    pub fn sign(&self, subject: &str, now: u64, ttl_secs: u64) -> Result<GuestToken, Error> {
        let expires_at = now + ttl_secs;
        let header = json!({ "alg": "ES256", "typ": "JWT", "kid": self.kid });
        let claims = json!({
            "iss": self.issuer,
            "aud": self.audience,
            "sub": subject,
            "name": "Guest",
            "iat": now,
            "nbf": now,
            "exp": expires_at,
        });
        let input = format!("{}.{}", encode_json(&header), encode_json(&claims));
        let signature = self
            .key_pair
            .sign(&SystemRandom::new(), input.as_bytes())
            .map_err(|_| Error::Signing)?;

        Ok(GuestToken {
            token: format!("{input}.{}", URL_SAFE_NO_PAD.encode(signature.as_ref())),
            expires_at,
        })
    }
}

/// A random `guest-<32 hex>` subject.
pub fn new_subject() -> Result<String, Error> {
    let mut bytes = [0u8; 16];
    SystemRandom::new().fill(&mut bytes).map_err(|_| Error::Signing)?;

    Ok(format!(
        "guest-{}",
        bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ))
}

fn encode_json(value: &serde_json::Value) -> String {
    URL_SAFE_NO_PAD.encode(value.to_string())
}

fn assert_local_issuer(issuer: &str) -> Result<(), Error> {
    let path = issuer.strip_prefix("http://localhost/").unwrap_or_default();

    if path.is_empty() || issuer.contains('|') {
        return Err(Error::Invalid(format!(
            "the issuer must be http://localhost/<path>, got {issuer}"
        )));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use ring::signature::KeyPair;

    use super::*;

    // A throwaway P-256 key used only by these tests.
    const TEST_IDENTITY: &str = r#"{
        "issuer": "http://localhost/vitral-dev-guest",
        "audience": "vitral-dev",
        "privateJwk": {
            "kty": "EC", "crv": "P-256", "kid": "test",
            "x": "oSHjlorFBCm1pITv8oP95H5mybTRmX1CBe3bo_G5Fd0",
            "y": "H4PUQzI8ZkDE0C6ves2lPGqzgh9-Rb7kkjmf32gH8Z4",
            "d": "9qyWDAp5x47PXkWHeKZb29rxrPF-7pyDpIHe3EV8p84"
        }
    }"#;

    fn decode_segment(segment: &str) -> serde_json::Value {
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(segment).unwrap()).unwrap()
    }

    #[test]
    fn signs_a_verifiable_es256_token() {
        let identity = Identity::from_json(TEST_IDENTITY).unwrap();
        let minted = identity.sign("guest-1", 1_000, 600).unwrap();
        let parts: Vec<&str> = minted.token.split('.').collect();

        assert_eq!(parts.len(), 3);
        assert_eq!(
            decode_segment(parts[0]),
            json!({ "alg": "ES256", "typ": "JWT", "kid": "test" })
        );
        let claims = decode_segment(parts[1]);
        assert_eq!(claims["iss"], "http://localhost/vitral-dev-guest");
        assert_eq!(claims["aud"], "vitral-dev");
        assert_eq!(claims["sub"], "guest-1");
        assert_eq!(claims["exp"], 1_600);
        assert_eq!(minted.expires_at, 1_600);

        let public_key = identity.key_pair.public_key().as_ref().to_vec();
        let signature = URL_SAFE_NO_PAD.decode(parts[2]).unwrap();
        ring::signature::UnparsedPublicKey::new(&ring::signature::ECDSA_P256_SHA256_FIXED, public_key)
            .verify(format!("{}.{}", parts[0], parts[1]).as_bytes(), &signature)
            .expect("the signature verifies with the public key");
    }

    #[test]
    fn refuses_an_issuer_that_is_not_local() {
        let remote = TEST_IDENTITY.replace("http://localhost/", "https://auth.example.com/");

        assert!(matches!(Identity::from_json(&remote), Err(Error::Invalid(_))));
        assert!(assert_local_issuer("http://localhost/").is_err());
        assert!(assert_local_issuer("http://localhost:8080/x").is_err());
    }

    #[test]
    fn makes_random_guest_subjects() {
        let a = new_subject().unwrap();

        assert!(a.starts_with("guest-") && a.len() == 38);
        assert_ne!(a, new_subject().unwrap());
    }
}
