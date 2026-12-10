//! Decentralized Key Ratchets & Pre-Key Bundles
//!
//! Implements forward secrecy key ratchets, asymmetric pre-key bundles (X3DH-inspired),
//! and message chain stepping across decentralized asynchronous message transports.
//!
//! Cryptography (v1.20.22+): chain stepping is HMAC-SHA256 one-way derivation
//! (K_send/K_recv = HMAC(chain, label), chain advances by HMAC of its own
//! output) and the root split is HKDF-SHA256. The pre-v1.20.22 scheme used
//! wrapping_mul/add byte arithmetic — deterministic and invertible, so it was
//! theater, not a KDF; it is documented here rather than hidden.

use anyhow::{anyhow, Result};
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};
use serde::{Deserialize, Serialize};
use crate::db::Database;

/// One HMAC-SHA256 step. Kept tiny and local because every use here is a
/// domain-separated single-block derivation — no general-purpose KDF shape.
fn hmac_sha256(key: &[u8], label: &[u8]) -> Vec<u8> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key)
        .expect("HMAC accepts keys of any length");
    mac.update(label);
    mac.finalize().into_bytes().to_vec()
}

/// SHA-256 helper for pre-key fingerprints (not a KDF — just a stable id).
fn sha256(data: &[u8]) -> Vec<u8> {
    Sha256::digest(data).to_vec()
}

/// Pre-Key Bundle published by contacts for asynchronous forward-secure handshakes.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PreKeyBundle {
    pub identity_key: String,
    pub signed_prekey: String,
    pub signature: String,
    pub one_time_prekeys: Vec<String>,
}

impl PreKeyBundle {
    pub fn new(
        identity_key: &str,
        signed_prekey: &str,
        signature: &str,
        one_time_prekeys: Vec<String>,
    ) -> Self {
        Self {
            identity_key: identity_key.to_string(),
            signed_prekey: signed_prekey.to_string(),
            signature: signature.to_string(),
            one_time_prekeys,
        }
    }

    /// Consumes a single-use pre-key from the published bundle.
    pub fn consume_one_time_key(&mut self) -> Option<String> {
        self.one_time_prekeys.pop()
    }

    /// Generates a pre-key bundle with N one-time ephemeral pre-keys.
    ///
    /// Key material is real: 32 bytes from the OS CSPRNG per key (getrandom,
    /// fail-closed — never a deterministic stand-in), the signed pre-key is
    /// signed with the publisher's real Ed25519 identity key so peers can
    /// verify it offline, and `verify_signature` checks that binding.
    pub fn generate_ephemeral_bundle(signer: &crate::identity::IdentityKeypair, count: usize) -> Self {
        fn random_key_hex() -> String {
            let mut bytes = [0u8; 32];
            getrandom::getrandom(&mut bytes)
                .expect("OS entropy unavailable — cannot generate pre-key material");
            hex::encode(bytes)
        }

        // The signed pre-key is fresh random material each generation; the
        // signature binds it to the identity key so a peer holding the bundle
        // can prove it came from the claimed identity's device.
        let signed_prekey = random_key_hex();
        let signature = signer.sign_message(signed_prekey.as_bytes());

        Self {
            identity_key: signer.public_key_hex(),
            signed_prekey,
            signature,
            one_time_prekeys: (0..count).map(|_| random_key_hex()).collect(),
        }
    }

    /// Verifies the signed-pre-key signature against the bundle's identity key.
    /// Fail-closed: malformed hex or a missing signature means unverified.
    pub fn verify_signature(&self) -> bool {
        crate::identity::verify_ed25519(
            &self.identity_key,
            &self.signature,
            self.signed_prekey.as_bytes(),
        )
    }
}

/// Double ratchet session state maintaining forward secrecy and break-in recovery.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RatchetSession {
    pub session_id: String,
    pub peer_id: String,
    pub root_key: Vec<u8>,
    pub send_chain_key: Vec<u8>,
    pub recv_chain_key: Vec<u8>,
    pub message_counter: u32,
}

impl RatchetSession {
    /// Derives the initial chain keys from the handshake shared secret via
    /// HKDF-SHA256 (domain-separated send/recv labels) — replaces appending
    /// 0x01/0x02 to the secret, which derived nothing.
    pub fn new(session_id: &str, peer_id: &str, shared_secret: &[u8]) -> Self {
        let hk = hkdf::Hkdf::<Sha256>::new(None, shared_secret);
        let mut initial_send = vec![0u8; 32];
        let mut initial_recv = vec![0u8; 32];
        hk.expand(b"omnicore/ratchet/send-chain", &mut initial_send)
            .expect("32-byte expand is within HKDF output limits");
        hk.expand(b"omnicore/ratchet/recv-chain", &mut initial_recv)
            .expect("32-byte expand is within HKDF output limits");

        Self {
            session_id: session_id.to_string(),
            peer_id: peer_id.to_string(),
            root_key: shared_secret.to_vec(),
            send_chain_key: initial_send,
            recv_chain_key: initial_recv,
            message_counter: 0,
        }
    }

    /// Advances the send chain and outputs the per-message symmetric key:
    /// msg_key = HMAC(chain, "msg" || counter), chain' = HMAC(chain, "next").
    /// HMAC-SHA256 is one-way, so a compromised message key reveals neither
    /// earlier keys (forward secrecy) nor later chain states.
    pub fn step_send(&mut self) -> (u32, Vec<u8>) {
        let counter = self.message_counter;
        self.message_counter += 1;

        let mut label = b"omnicore/ratchet/msg".to_vec();
        label.extend_from_slice(&counter.to_be_bytes());
        let msg_key = hmac_sha256(&self.send_chain_key, &label);
        self.send_chain_key = hmac_sha256(&self.send_chain_key, b"omnicore/ratchet/next");

        (counter, msg_key)
    }

    /// Derives the receiving symmetric key for a message at a given counter
    /// (same derivation as step_send on the recv chain — chains are distinct
    /// HKDF outputs so send/receive keys can never collide).
    pub fn step_recv(&mut self, counter: u32) -> Vec<u8> {
        let mut label = b"omnicore/ratchet/msg".to_vec();
        label.extend_from_slice(&counter.to_be_bytes());
        let msg_key = hmac_sha256(&self.recv_chain_key, &label);
        self.recv_chain_key = hmac_sha256(&self.recv_chain_key, b"omnicore/ratchet/next");

        msg_key
    }

    /// Serializes session state into encrypted key_store byte payload.
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        serde_json::to_vec(self)
            .map_err(|e| anyhow!("Failed to serialize RatchetSession: {}", e))
    }

    /// Deserializes session state from encrypted key_store byte payload.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        serde_json::from_slice(bytes)
            .map_err(|e| anyhow!("Failed to deserialize RatchetSession: {}", e))
    }

    /// Persists the active ratchet session state into SQLCipher key_store.
    pub fn persist_to_db(&self, db: &Database, protocol: &str) -> Result<()> {
        let key_data = self.to_bytes()?;
        db.save_key_material(protocol, &self.peer_id, "double_ratchet_session", &key_data)?;
        Ok(())
    }

    /// Loads a persisted ratchet session state from SQLCipher key_store.
    pub fn load_from_db(db: &Database, protocol: &str, peer_id: &str) -> Result<Option<Self>> {
        if let Some(key_data) = db.get_key_material(protocol, peer_id, "double_ratchet_session")? {
            let session = Self::from_bytes(&key_data)?;
            Ok(Some(session))
        } else {
            Ok(None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_prekey_bundle_consumption() {
        let mut bundle = PreKeyBundle::new(
            "id_alice_key",
            "spk_alice_1",
            "sig_alice_valid",
            vec!["opk_1".to_string(), "opk_2".to_string()],
        );

        assert_eq!(bundle.consume_one_time_key(), Some("opk_2".to_string()));
        assert_eq!(bundle.consume_one_time_key(), Some("opk_1".to_string()));
        assert_eq!(bundle.consume_one_time_key(), None);
    }

    #[test]
    fn test_ratchet_session_bidirectional_stepping() {
        let secret = b"super_secret_shared_key_vector";
        let mut session = RatchetSession::new("sess_test_1", "peer_bob", secret);

        let (idx1, key1) = session.step_send();
        assert_eq!(idx1, 0);

        let (idx2, key2) = session.step_send();
        assert_eq!(idx2, 1);
        assert_ne!(key1, key2);

        let recv_key0 = session.step_recv(0);
        assert!(!recv_key0.is_empty());
    }

    #[test]
    fn test_ephemeral_bundle_generation() {
        let signer = crate::identity::IdentityKeypair::from_seed([5u8; 32]);
        let mut bundle = PreKeyBundle::generate_ephemeral_bundle(&signer, 5);
        // Real material now: identity key is the signer's Ed25519 public key and
        // the signed pre-key carries a verifiable Ed25519 signature.
        assert_eq!(bundle.identity_key, signer.public_key_hex());
        assert!(bundle.verify_signature());
        assert_eq!(bundle.one_time_prekeys.len(), 5);
        // Every one-time pre-key is real 32-byte entropy, distinct and not a
        // deterministic label like the pre-v1.20.22 "opk_bob_N" strings.
        assert!(bundle.one_time_prekeys.iter().all(|k| k.len() == 64));
        let unique: std::collections::HashSet<_> = bundle.one_time_prekeys.iter().collect();
        assert_eq!(unique.len(), 5);

        let consumed = bundle.consume_one_time_key();
        assert!(consumed.is_some());
        assert_eq!(bundle.one_time_prekeys.len(), 4);
    }

    #[test]
    fn test_bundle_signature_binds_identity_key() {
        let signer = crate::identity::IdentityKeypair::from_seed([6u8; 32]);
        let mut bundle = PreKeyBundle::generate_ephemeral_bundle(&signer, 1);
        assert!(bundle.verify_signature());

        // Swap in another identity's key: the signed pre-key no longer verifies.
        let other = crate::identity::IdentityKeypair::from_seed([7u8; 32]);
        bundle.identity_key = other.public_key_hex();
        assert!(!bundle.verify_signature());
    }

    #[test]
    fn test_ratchet_session_db_persistence() {
        let db_path = ":memory:";
        let db = Database::init(db_path, "test_ratchet_passphrase").unwrap();
        let secret = b"shared_key_persistence_vector";
        let mut session = RatchetSession::new("sess_persisted_1", "peer_carol", secret);
        session.step_send();
        session.step_send();
        assert_eq!(session.message_counter, 2);

        // Persist to SQLCipher key_store
        session.persist_to_db(&db, "Signal").unwrap();

        // Load back from SQLCipher key_store
        let loaded = RatchetSession::load_from_db(&db, "Signal", "peer_carol")
            .unwrap()
            .expect("Session should be loaded from db");

        assert_eq!(loaded.session_id, "sess_persisted_1");
        assert_eq!(loaded.peer_id, "peer_carol");
        assert_eq!(loaded.message_counter, 2);
        assert_eq!(loaded.root_key, secret);
    }
}
