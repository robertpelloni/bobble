use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};
use crate::models::ProtocolKind;

/// An Ed25519 identity keypair (RFC 8032).
///
/// Why real crypto: the v1.20.x card "signature" was an unkeyed toy hash —
/// anyone who saw a card could mint a valid-looking one for any name. The
/// card is now self-certifying: `fingerprint.public_key_hex` IS the Ed25519
/// public key, and the signature proves possession of the matching seed.
/// The embedder persists the 32-byte seed (SQLCipher key_store) so the
/// fingerprint is stable across restarts — a fingerprint that changes on
/// every launch would be useless for out-of-band verification.
#[derive(Clone)]
pub struct IdentityKeypair {
    seed: [u8; 32],
}

impl IdentityKeypair {
    /// Deterministic keypair from a raw seed (used by persistence: load the
    /// stored seed and re-derive the same identity every boot).
    pub fn from_seed(seed: [u8; 32]) -> Self {
        Self { seed }
    }

    /// Fresh keypair from the OS CSPRNG (getrandom — fails closed rather
    /// than degrading to time-based entropy).
    pub fn generate() -> Result<Self> {
        let mut seed = [0u8; 32];
        getrandom::getrandom(&mut seed)
            .map_err(|e| anyhow!("OS entropy unavailable for identity key generation: {}", e))?;
        Ok(Self { seed })
    }

    /// The raw seed, for persistence in the key_store.
    pub fn seed_bytes(&self) -> [u8; 32] {
        self.seed
    }

    fn signing_key(&self) -> ed25519_dalek::SigningKey {
        ed25519_dalek::SigningKey::from_bytes(&self.seed)
    }

    /// Real public key hex — this becomes the identity fingerprint.
    pub fn public_key_hex(&self) -> String {
        hex_encode_bytes(&self.signing_key().verifying_key().to_bytes())
    }

    /// Signs an arbitrary message with the identity seed (used for the card
    /// signature over the canonical payload string).
    pub fn sign_message(&self, message: &[u8]) -> String {
        use ed25519_dalek::Signer;
        let sig = self.signing_key().sign(message);
        hex_encode_bytes(&sig.to_bytes())
    }

    /// Signs an arbitrary challenge for the interactive peer handshake.
    pub fn sign_challenge(&self, challenge: &[u8], public_key_hex: &str) -> String {
        use ed25519_dalek::Signer;
        let mut payload = challenge.to_vec();
        payload.extend_from_slice(public_key_hex.as_bytes());
        let sig = self.signing_key().sign(&payload);
        hex_encode_bytes(&sig.to_bytes())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct IdentityFingerprint {
    pub algorithm: String, // e.g. "ed25519"
    pub public_key_hex: String,
    pub formatted_fingerprint: String,
}

impl IdentityFingerprint {
    pub fn new(public_key_hex: &str) -> Self {
        // Formats fingerprint in groups of 4 characters: XXXX-XXXX-...
        let formatted = public_key_hex
            .chars()
            .collect::<Vec<char>>()
            .chunks(4)
            .map(|chunk| chunk.iter().collect::<String>())
            .collect::<Vec<String>>()
            .join("-");

        Self {
            algorithm: "ed25519".to_string(),
            public_key_hex: public_key_hex.to_string(),
            formatted_fingerprint: formatted,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IdentityCard {
    pub version: u32,
    pub unified_id: String,
    pub display_name: String,
    pub fingerprint: IdentityFingerprint,
    pub platform_mappings: HashMap<String, String>, // protocol -> platform_account_id
    pub signature_hex: String,
    pub issued_at: u64,
}

impl IdentityCard {
    /// Builds and signs a card with a real Ed25519 keypair. The signature
    /// covers the display name too: without it, anyone could re-label a
    /// captured card with a victim's name and pass verification.
    pub fn new(
        unified_id: &str,
        display_name: &str,
        keypair: &IdentityKeypair,
        mappings: HashMap<ProtocolKind, String>,
    ) -> Self {
        let issued_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        let mut str_mappings = HashMap::new();
        for (k, v) in mappings {
            str_mappings.insert(k.as_str().to_string(), v);
        }

        let public_key_hex = keypair.public_key_hex();
        let fingerprint = IdentityFingerprint::new(&public_key_hex);

        let signature_payload = format!("{}:{}:{}:{}", unified_id, display_name, public_key_hex, issued_at);
        let signature_hex = keypair.sign_message(signature_payload.as_bytes());

        Self {
            version: 1,
            unified_id: unified_id.to_string(),
            display_name: display_name.to_string(),
            fingerprint,
            platform_mappings: str_mappings,
            signature_hex,
            issued_at,
        }
    }

    pub fn export_json(&self) -> Result<String> {
        serde_json::to_string_pretty(self)
            .map_err(|e| anyhow!("Failed to export identity card JSON: {}", e))
    }

    pub fn import_json(json_str: &str) -> Result<Self> {
        serde_json::from_str(json_str)
            .map_err(|e| anyhow!("Failed to parse identity card JSON: {}", e))
    }

    /// Verifies the card signature against the embedded Ed25519 public key.
    /// Self-certifying: a valid signature proves the issuer holds the seed
    /// matching `fingerprint.public_key_hex`; tampering with any signed field
    /// (name, id, key, timestamp) invalidates it.
    pub fn verify_signature(&self) -> bool {
        let expected_payload = format!("{}:{}:{}:{}", self.unified_id, self.display_name, self.fingerprint.public_key_hex, self.issued_at);
        verify_ed25519(&self.fingerprint.public_key_hex, &self.signature_hex, expected_payload.as_bytes())
    }

    /// Encodes a compact QR payload string for mobile peer scanning.
    pub fn to_qr_payload(&self) -> Result<String> {
        let json = serde_json::to_string(self)
            .map_err(|e| anyhow!("Failed to serialize identity card: {}", e))?;
        let encoded = hex_encode_bytes(json.as_bytes());
        Ok(format!("omnicore://identity?data={}", encoded))
    }

    /// Reconstructs an IdentityCard from a scanned QR payload string.
    pub fn from_qr_payload(uri: &str) -> Result<Self> {
        let prefix = "omnicore://identity?data=";
        if !uri.starts_with(prefix) {
            return Err(anyhow!("Invalid QR identity URI scheme"));
        }
        let hex_data = &uri[prefix.len()..];
        let bytes = hex_decode_bytes(hex_data)?;
        let json = String::from_utf8(bytes)
            .map_err(|e| anyhow!("Corrupted identity card JSON encoding: {}", e))?;
        let card: Self = serde_json::from_str(&json)
            .map_err(|e| anyhow!("Failed to deserialize identity card from QR: {}", e))?;
        if !card.verify_signature() {
            return Err(anyhow!("QR identity card failed cryptographic verification"));
        }
        Ok(card)
    }

    /// Validates an interactive mutual challenge response from a scanned peer.
    /// The peer signs `challenge || our public key` with THEIR identity seed;
    /// verification runs against the card's embedded key, so a replayed or
    /// forged signature fails.
    pub fn verify_peer_handshake(&self, challenge: &[u8], signature_hex: &str) -> bool {
        let mut payload = challenge.to_vec();
        payload.extend_from_slice(self.fingerprint.public_key_hex.as_bytes());
        verify_ed25519(&self.fingerprint.public_key_hex, signature_hex, &payload)
    }
}

/// Ed25519 verify over raw bytes with hex-encoded key/signature. Hex parse
/// errors and bad key lengths return false — verification must fail closed,
/// never error its way past a check. Public so router receipts and federation
/// events verify through the exact same primitive as identity cards.
pub fn verify_ed25519(public_key_hex: &str, signature_hex: &str, message: &[u8]) -> bool {
    use ed25519_dalek::{Signature, Verifier, VerifyingKey};
    let pk_bytes = match hex_decode_bytes(public_key_hex) {
        Ok(b) => b,
        Err(_) => return false,
    };
    let pk_arr: [u8; 32] = match pk_bytes.try_into() {
        Ok(a) => a,
        Err(_) => return false,
    };
    let verifying = match VerifyingKey::from_bytes(&pk_arr) {
        Ok(v) => v,
        Err(_) => return false,
    };
    let sig_bytes = match hex_decode_bytes(signature_hex) {
        Ok(b) => b,
        Err(_) => return false,
    };
    let signature = match Signature::from_slice(&sig_bytes) {
        Ok(s) => s,
        Err(_) => return false,
    };
    verifying.verify(message, &signature).is_ok()
}

fn hex_encode_bytes(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

fn hex_decode_bytes(hex_str: &str) -> Result<Vec<u8>> {
    if hex_str.len() % 2 != 0 {
        return Err(anyhow!("Odd length hex string"));
    }
    (0..hex_str.len())
        .step_by(2)
        .map(|i| {
            u8::from_str_radix(&hex_str[i..i + 2], 16)
                .map_err(|e| anyhow!("Invalid hex byte: {}", e))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_identity_card_export_and_verify() {
        let mut mappings = HashMap::new();
        mappings.insert(ProtocolKind::Signal, "+15550199".to_string());
        mappings.insert(ProtocolKind::Matrix, "@alice:matrix.org".to_string());

        let keypair = IdentityKeypair::from_seed([7u8; 32]);
        let card = IdentityCard::new("alice_unified", "Alice Montgomery", &keypair, mappings);

        assert!(card.verify_signature());
        assert!(card.fingerprint.formatted_fingerprint.contains("-"));
        // The fingerprint IS the real Ed25519 public key, not a demo string.
        assert_eq!(card.fingerprint.public_key_hex, keypair.public_key_hex());
        assert_eq!(card.fingerprint.public_key_hex.len(), 64);

        // JSON Export & Import
        let json = card.export_json().unwrap();
        let imported = IdentityCard::import_json(&json).unwrap();

        assert_eq!(card.unified_id, imported.unified_id);
        assert_eq!(card.display_name, imported.display_name);
        assert!(imported.verify_signature());
    }

    #[test]
    fn test_identity_card_qr_payload_roundtrip() {
        let mut mappings = HashMap::new();
        mappings.insert(ProtocolKind::Signal, "+15550300".to_string());
        mappings.insert(ProtocolKind::Simplex, "simplex_contact_abc".to_string());

        let keypair = IdentityKeypair::from_seed([9u8; 32]);
        let card = IdentityCard::new("bob_unified", "Bob Smith", &keypair, mappings);

        let qr_uri = card.to_qr_payload().unwrap();
        assert!(qr_uri.starts_with("omnicore://identity?data="));

        let decoded = IdentityCard::from_qr_payload(&qr_uri).unwrap();
        assert_eq!(decoded.unified_id, "bob_unified");
        assert_eq!(decoded.display_name, "Bob Smith");
        assert!(decoded.verify_signature());
    }

    #[test]
    fn test_identity_card_display_name_is_signed() {
        let keypair = IdentityKeypair::from_seed([11u8; 32]);
        let card = IdentityCard::new("alice_unified", "Alice Montgomery", &keypair, HashMap::new());
        assert!(card.verify_signature());
        let mut forged = card.clone();
        forged.display_name = "Mallory Forged".to_string();
        assert!(!forged.verify_signature(), "re-labeling a captured card must fail verification");
    }

    #[test]
    fn test_identity_card_cannot_be_forged_without_the_seed() {
        // The old toy signature was an unkeyed hash: anyone who saw a card
        // could mint a valid one for any name. With real Ed25519, a signature
        // made with a DIFFERENT seed must not verify against the claimed key.
        let victim = IdentityKeypair::from_seed([1u8; 32]);
        let attacker = IdentityKeypair::from_seed([2u8; 32]);
        let mut forged = IdentityCard::new("local_user", "Local User", &victim, HashMap::new());
        // Attacker re-signs the payload with their own key but keeps the
        // victim's public key embedded in the card.
        let payload = format!("{}:{}:{}:{}", forged.unified_id, forged.display_name, forged.fingerprint.public_key_hex, forged.issued_at);
        forged.signature_hex = attacker.sign_message(payload.as_bytes());
        assert!(!forged.verify_signature(), "signature from the wrong key must fail");
        assert!(IdentityCard::new("local_user", "Local User", &victim, HashMap::new()).verify_signature());
    }

    #[test]
    fn test_identity_card_peer_handshake_verification() {
        let keypair = IdentityKeypair::from_seed([13u8; 32]);
        let card = IdentityCard::new("alice_auth", "Alice Montgomery", &keypair, HashMap::new());

        let challenge = b"random_mutual_session_nonce_1234";
        let valid_sig = keypair.sign_challenge(challenge, &card.fingerprint.public_key_hex);

        assert!(card.verify_peer_handshake(challenge, &valid_sig));
        assert!(!card.verify_peer_handshake(challenge, "invalid_signature"));
        // A signature over a DIFFERENT challenge must not transfer.
        let other = keypair.sign_challenge(b"some_other_nonce", &card.fingerprint.public_key_hex);
        assert!(!card.verify_peer_handshake(challenge, &other));
    }
}
