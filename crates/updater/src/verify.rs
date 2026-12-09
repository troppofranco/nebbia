// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Minisign (Ed25519) verification of a downloaded package.
//!
//! The public key is built into the updater (`keys/nebbia-release.pub`).
//! Besides the signature over the file, the signed trusted comment must be
//! exactly `nebbia <version> <file name>`: an attacker who controls the
//! download cannot serve an older, validly signed package under a newer
//! release (rollback), because the comment would not match.

use anyhow::{Context, Result, bail};
use minisign_verify::{PublicKey, Signature};

const RELEASE_KEY: &str = include_str!("../../../keys/nebbia-release.pub");

/// The trusted comment a release signature must carry.
pub fn trusted_comment(version: &str, package_name: &str) -> String {
    format!("nebbia {version} {package_name}")
}

pub fn release_key() -> Result<PublicKey> {
    parse_key(RELEASE_KEY)
}

fn parse_key(text: &str) -> Result<PublicKey> {
    PublicKey::decode(text.trim()).map_err(|_| {
        anyhow::anyhow!(
            "this updater has no valid release key (keys/nebbia-release.pub): \
             it was built without one, so it cannot verify updates"
        )
    })
}

/// Checks `data` against `signature` (a .minisig file) and the expected
/// trusted comment. Prehashed (BLAKE2b) signatures only, as minisign makes
/// by default; legacy signatures are refused.
pub fn verify(key: &PublicKey, data: &[u8], signature: &str, expected_comment: &str) -> Result<()> {
    let signature = Signature::decode(signature).context("the signature file is malformed")?;
    key.verify(data, &signature, false)
        .map_err(|e| anyhow::anyhow!("bad signature: {e}"))?;
    let comment = signature.trusted_comment();
    if comment != expected_comment {
        bail!("signed for {comment:?}, expected {expected_comment:?}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    struct Signer {
        pk_text: String,
        kp: minisign::KeyPair,
    }

    impl Signer {
        fn new() -> Self {
            let kp = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
            let pk_text = kp.pk.to_box().unwrap().to_string();
            Self { pk_text, kp }
        }

        fn sign(&self, data: &[u8], comment: &str) -> String {
            minisign::sign(
                Some(&self.kp.pk),
                &self.kp.sk,
                Cursor::new(data),
                Some(comment),
                None,
            )
            .unwrap()
            .to_string()
        }
    }

    #[test]
    fn accepts_a_good_signature() {
        let s = Signer::new();
        let key = parse_key(&s.pk_text).unwrap();
        let sig = s.sign(b"package", "nebbia 161.0.1-2 p.tar.xz");
        verify(&key, b"package", &sig, "nebbia 161.0.1-2 p.tar.xz").unwrap();
    }

    #[test]
    fn rejects_tampering_replay_and_other_keys() {
        let s = Signer::new();
        let key = parse_key(&s.pk_text).unwrap();
        let sig = s.sign(b"package", "nebbia 161.0.1-1 p.tar.xz");
        assert!(verify(&key, b"packagE", &sig, "nebbia 161.0.1-1 p.tar.xz").is_err());
        assert!(verify(&key, b"package", &sig, "nebbia 161.0.1-2 p.tar.xz").is_err());
        let other = Signer::new();
        let other_sig = other.sign(b"package", "nebbia 161.0.1-1 p.tar.xz");
        assert!(verify(&key, b"package", &other_sig, "nebbia 161.0.1-1 p.tar.xz").is_err());
        assert!(verify(&key, b"package", "garbage", "x").is_err());
    }

    #[test]
    fn placeholder_key_is_refused() {
        assert!(parse_key("untrusted comment: placeholder\nNOT-A-KEY").is_err());
    }
}
