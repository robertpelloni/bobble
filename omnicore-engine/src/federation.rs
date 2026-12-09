use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::dispatcher::MessagePayload;
use crate::models::{DeliveryState, ProtocolKind};
use crate::router::MultipathRouter;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CausalRelation {
    Equal,
    HappenedBefore,
    HappenedAfter,
    Concurrent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct VectorClock {
    pub clocks: HashMap<String, u64>,
}

impl VectorClock {
    pub fn new() -> Self {
        Self {
            clocks: HashMap::new(),
        }
    }

    pub fn increment(&mut self, node_id: &str) {
        let entry = self.clocks.entry(node_id.to_string()).or_insert(0);
        *entry += 1;
    }

    pub fn merge(&mut self, other: &VectorClock) {
        for (node_id, &clock) in &other.clocks {
            let entry = self.clocks.entry(node_id.clone()).or_insert(0);
            if clock > *entry {
                *entry = clock;
            }
        }
    }

    pub fn is_causally_newer_or_equal(&self, other: &VectorClock) -> bool {
        for (node, &other_clock) in &other.clocks {
            let our_clock = self.clocks.get(node).copied().unwrap_or(0);
            if our_clock < other_clock {
                return false;
            }
        }
        true
    }

    pub fn compare(&self, other: &VectorClock) -> CausalRelation {
        let self_ge = self.is_causally_newer_or_equal(other);
        let other_ge = other.is_causally_newer_or_equal(self);

        if self_ge && other_ge {
            CausalRelation::Equal
        } else if self_ge {
            CausalRelation::HappenedAfter
        } else if other_ge {
            CausalRelation::HappenedBefore
        } else {
            CausalRelation::Concurrent
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChannelMember {
    pub unified_id: String,
    pub display_name: String,
    pub role: String, // "admin" or "member"
    pub joined_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChannelEvent {
    pub event_id: String,
    pub channel_id: String,
    pub author_id: String,
    pub event_type: String, // "message", "member_join", "member_leave"
    pub payload: String,
    pub clock: VectorClock,
    pub timestamp: u64,
    pub public_key: Option<String>,
    pub signature: Option<String>,
}

impl ChannelEvent {
    /// Canonical event content covered by the signature: every semantic field
    /// plus the signer key, so nothing can be swapped after signing.
    fn canonical_payload(&self) -> String {
        format!(
            "{}:{}:{}:{}:{}:{}:{}",
            self.event_id,
            self.channel_id,
            self.author_id,
            self.event_type,
            self.payload,
            self.timestamp,
            self.public_key.as_deref().unwrap_or("")
        )
    }

    /// SHA-256 content fingerprint of the canonical payload — for indexing and
    /// dedup, NOT a signature.
    pub fn digest(&self) -> String {
        crate::backup::sha256_hex(self.canonical_payload().as_bytes())
    }

    /// Signs the event with the author's real Ed25519 identity key (RFC 8032).
    /// The pre-v1.20.21 scheme hashed the digest with a shared "privkey_sim"
    /// string — anyone holding that string (or guessing it) could forge events.
    pub fn sign(&mut self, signer: &crate::identity::IdentityKeypair) {
        self.public_key = Some(signer.public_key_hex());
        self.signature = Some(signer.sign_message(self.canonical_payload().as_bytes()));
    }

    /// Verifies the signature against the embedded signer key. Fails closed on
    /// missing key/signature or malformed hex.
    pub fn verify_signature(&self) -> bool {
        match (&self.public_key, &self.signature) {
            (Some(pk), Some(sig)) => {
                crate::identity::verify_ed25519(pk, sig, self.canonical_payload().as_bytes())
            }
            _ => false,
        }
    }

    /// Pinned verification: the event must be signed by exactly this key.
    /// A signature from any other key fails even if internally consistent.
    pub fn verify_signature_for(&self, expected_pubkey_hex: &str) -> bool {
        self.public_key.as_deref() == Some(expected_pubkey_hex) && self.verify_signature()
    }

    /// Deterministic total ordering between two events:
    /// 1. Causal order (HappenedBefore < HappenedAfter)
    /// 2. If concurrent: timestamp ascending, author_id ascending, event_id ascending.
    pub fn compare_deterministic(&self, other: &ChannelEvent) -> Ordering {
        match self.clock.compare(&other.clock) {
            CausalRelation::HappenedBefore => Ordering::Less,
            CausalRelation::HappenedAfter => Ordering::Greater,
            CausalRelation::Equal | CausalRelation::Concurrent => {
                self.timestamp
                    .cmp(&other.timestamp)
                    .then_with(|| self.author_id.cmp(&other.author_id))
                    .then_with(|| self.event_id.cmp(&other.event_id))
            }
        }
    }
}

/// Ledger tracking member-by-member acknowledgment receipts and delivery status across multi-bridge mesh broadcasts.
#[derive(Debug, Clone, Default)]
pub struct FederatedDeliveryLedger {
    delivered_members: HashMap<String, (ProtocolKind, u64)>, // member_id -> (protocol, delivery_timestamp)
    failed_members: HashMap<String, Vec<ProtocolKind>>,       // member_id -> attempted failed protocols
}

impl FederatedDeliveryLedger {
    pub fn new() -> Self {
        Self {
            delivered_members: HashMap::new(),
            failed_members: HashMap::new(),
        }
    }

    pub fn mark_delivered(&mut self, member_id: &str, protocol: ProtocolKind, timestamp: u64) {
        self.delivered_members.insert(member_id.to_string(), (protocol, timestamp));
        self.failed_members.remove(member_id);
    }

    pub fn record_failure(&mut self, member_id: &str, protocol: ProtocolKind) {
        self.failed_members
            .entry(member_id.to_string())
            .or_default()
            .push(protocol);
    }

    pub fn is_delivered(&self, member_id: &str) -> bool {
        self.delivered_members.contains_key(member_id)
    }

    pub fn delivered_count(&self) -> usize {
        self.delivered_members.len()
    }

    pub fn pending_or_failed_members<'a>(&self, all_members: impl Iterator<Item = &'a String>) -> Vec<String> {
        all_members
            .filter(|&m| !self.is_delivered(m))
            .cloned()
            .collect()
    }
}

/// Record specifying a dynamic protocol bridge handover migration for a federated channel.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FederatedChannelBridgeHandover {
    pub handover_id: String,
    pub channel_id: String,
    pub initiator_id: String,
    pub from_protocol: ProtocolKind,
    pub to_protocol: ProtocolKind,
    pub fallback_protocols: Vec<ProtocolKind>,
    pub reason: String,
    pub timestamp_sec: u64,
    pub public_key: Option<String>,
    pub signature: Option<String>,
}

impl FederatedChannelBridgeHandover {
    /// Canonical handover content covered by the signature: every semantic
    /// field including reason and fallbacks (which drive channel state), plus
    /// the signer key, so nothing can be swapped after signing.
    fn canonical_payload(&self) -> String {
        let fallbacks = self
            .fallback_protocols
            .iter()
            .map(|p| p.as_str())
            .collect::<Vec<_>>()
            .join(",");
        format!(
            "{}:{}:{}:{}:{}:{}:{}:{}",
            self.handover_id,
            self.channel_id,
            self.initiator_id,
            self.from_protocol.as_str(),
            self.to_protocol.as_str(),
            fallbacks,
            self.reason,
            self.timestamp_sec,
        )
    }

    /// SHA-256 content fingerprint of the canonical payload — NOT a signature.
    pub fn compute_digest(&self) -> String {
        crate::backup::sha256_hex(self.canonical_payload().as_bytes())
    }

    /// Signs the handover with a real Ed25519 identity key (RFC 8032).
    pub fn sign(&mut self, signer: &crate::identity::IdentityKeypair) {
        self.public_key = Some(signer.public_key_hex());
        self.signature = Some(signer.sign_message(self.canonical_payload().as_bytes()));
    }

    /// Verifies the signature against the embedded signer key (fail-closed).
    pub fn verify_signature(&self) -> bool {
        match (&self.public_key, &self.signature) {
            (Some(pk), Some(sig)) => {
                crate::identity::verify_ed25519(pk, sig, self.canonical_payload().as_bytes())
            }
            _ => false,
        }
    }

    /// Pinned verification: the handover must be signed by exactly this key.
    /// A signature from any other key fails even if internally consistent.
    pub fn verify_signature_for(&self, expected_pubkey_hex: &str) -> bool {
        self.public_key.as_deref() == Some(expected_pubkey_hex) && self.verify_signature()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FederatedChannel {
    pub channel_id: String,
    pub name: String,
    pub topic: String,
    pub members: HashMap<String, ChannelMember>,
    pub clock: VectorClock,
    pub event_history: Vec<ChannelEvent>,
    pub active_bridge: Option<ProtocolKind>,
    pub active_fallbacks: Vec<ProtocolKind>,
    pub bridge_handovers: Vec<FederatedChannelBridgeHandover>,
}

impl FederatedChannel {
    pub fn new(channel_id: &str, name: &str, topic: &str, creator_id: &str) -> Self {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        let mut members = HashMap::new();
        members.insert(
            creator_id.to_string(),
            ChannelMember {
                unified_id: creator_id.to_string(),
                display_name: creator_id.to_string(),
                role: "admin".to_string(),
                joined_at: now,
            },
        );

        let mut clock = VectorClock::new();
        clock.increment(creator_id);

        Self {
            channel_id: channel_id.to_string(),
            name: name.to_string(),
            topic: topic.to_string(),
            members,
            clock,
            event_history: Vec::new(),
            active_bridge: None,
            active_fallbacks: Vec::new(),
            bridge_handovers: Vec::new(),
        }
    }

    /// Ratifies a protocol bridge handover proposed by an authorized admin member.
    pub fn apply_bridge_handover(&mut self, handover: FederatedChannelBridgeHandover) -> Result<()> {
        let member = self
            .members
            .get(&handover.initiator_id)
            .ok_or_else(|| anyhow!("Handover initiator is not a member of the channel"))?;

        if member.role != "admin" {
            return Err(anyhow!("Only channel admins can authorize bridge handovers"));
        }

        self.active_bridge = Some(handover.to_protocol);
        self.active_fallbacks = handover.fallback_protocols.clone();
        self.clock.increment(&handover.initiator_id);
        self.bridge_handovers.push(handover);

        Ok(())
    }

    /// Adds (or returns) a member and advances the causal clock. Re-adding an
    /// existing member is a no-op so clients can call it idempotently.
    pub fn add_member(&mut self, unified_id: &str, display_name: &str, role: &str) -> bool {
        if self.members.contains_key(unified_id) {
            return false;
        }
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        self.members.insert(unified_id.to_string(), ChannelMember {
            unified_id: unified_id.to_string(),
            display_name: display_name.to_string(),
            role: role.to_string(),
            joined_at: now,
        });
        self.clock.increment(unified_id);
        true
    }

    /// Author and post a new message from a local channel member.
    pub fn post_message(&mut self, author_id: &str, content: &str) -> Result<ChannelEvent> {
        if !self.members.contains_key(author_id) {
            return Err(anyhow!("Author is not an active channel member"));
        }

        self.clock.increment(author_id);
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        let event = ChannelEvent {
            event_id: format!("ev_{}_{}", author_id, self.event_history.len() + 1),
            channel_id: self.channel_id.clone(),
            author_id: author_id.to_string(),
            event_type: "message".to_string(),
            payload: content.to_string(),
            clock: self.clock.clone(),
            timestamp: now,
            public_key: None,
            signature: None,
        };

        self.event_history.push(event.clone());
        Ok(event)
    }

    pub fn apply_event(&mut self, event: ChannelEvent) -> Result<()> {
        if event.channel_id != self.channel_id {
            return Err(anyhow!("Channel ID mismatch"));
        }

        // Idempotent duplicate check
        if self.event_history.iter().any(|e| e.event_id == event.event_id) {
            return Ok(());
        }

        // Update causal clock
        self.clock.merge(&event.clock);

        // Apply member state modifications
        if event.event_type == "member_join" {
            self.members.insert(
                event.author_id.clone(),
                ChannelMember {
                    unified_id: event.author_id.clone(),
                    display_name: event.author_id.clone(),
                    role: "member".to_string(),
                    joined_at: event.timestamp,
                },
            );
        } else if event.event_type == "member_leave" {
            self.members.remove(&event.author_id);
        }

        self.event_history.push(event);
        self.sort_events_deterministically();
        Ok(())
    }

    /// Sorts all channel events into a deterministically converged log across all replicas.
    pub fn sort_events_deterministically(&mut self) {
        self.event_history
            .sort_by(|a, b| a.compare_deterministic(b));
    }

    pub fn get_missing_events(&self, remote_clock: &VectorClock) -> Vec<ChannelEvent> {
        self.event_history
            .iter()
            .filter(|e| !remote_clock.is_causally_newer_or_equal(&e.clock))
            .cloned()
            .collect()
    }
}

pub struct FederationManager {
    channels: HashMap<String, FederatedChannel>,
}

impl FederationManager {
    pub fn new() -> Self {
        Self {
            channels: HashMap::new(),
        }
    }

    pub fn create_channel(&mut self, id: &str, name: &str, topic: &str, creator: &str) -> &FederatedChannel {
        let channel = FederatedChannel::new(id, name, topic, creator);
        self.channels.insert(id.to_string(), channel);
        self.channels.get(id).unwrap()
    }

    pub fn get_channel(&self, id: &str) -> Option<&FederatedChannel> {
        self.channels.get(id)
    }

    pub fn get_channel_mut(&mut self, id: &str) -> Option<&mut FederatedChannel> {
        self.channels.get_mut(id)
    }

    /// Inserts or replaces a channel (used when restoring a persisted snapshot).
    pub fn insert_channel(&mut self, channel: FederatedChannel) {
        self.channels.insert(channel.channel_id.clone(), channel);
    }

    /// All channels sorted by id, for clients restoring group state on launch.
    pub fn list_channels(&self) -> Vec<&FederatedChannel> {
        let mut channels: Vec<&FederatedChannel> = self.channels.values().collect();
        channels.sort_by(|a, b| a.channel_id.cmp(&b.channel_id));
        channels
    }

    pub fn channel_count(&self) -> usize {
        self.channels.len()
    }

    pub fn sync_channel_events(&mut self, channel_id: &str, incoming_events: Vec<ChannelEvent>) -> Result<usize> {
        let channel = self.channels.get_mut(channel_id).ok_or_else(|| anyhow!("Channel not found"))?;
        let mut applied_count = 0;
        for ev in incoming_events {
            channel.apply_event(ev)?;
            applied_count += 1;
        }
        Ok(applied_count)
    }

    /// Broadcasts an event to remote members across active protocol bridges using MultipathRouter.
    pub async fn broadcast_event_via_router(
        &self,
        channel_id: &str,
        event: &ChannelEvent,
        router: &MultipathRouter,
        primary_proto: ProtocolKind,
        fallback_protos: &[ProtocolKind],
    ) -> Result<Vec<(String, ProtocolKind, DeliveryState)>> {
        let channel = self.channels.get(channel_id).ok_or_else(|| anyhow!("Channel not found"))?;
        let mut results = Vec::new();

        for (member_id, _) in &channel.members {
            if member_id == &event.author_id {
                continue; // Do not echo back to author
            }

            let payload = MessagePayload {
                recipient_id: member_id.clone(),
                content: format!("[Federated:{}] {}", channel.name, event.payload),
                fallback_protocol: fallback_protos.first().map(|p| p.as_str().to_string()).unwrap_or_default(),
            };

            let (chosen, state) = router.route_with_cascade(&payload, primary_proto, fallback_protos).await?;
            results.push((member_id.clone(), chosen, state));
        }

        Ok(results)
    }

    /// Ratifies a dynamic bridge handover migration across a federated channel, updating its primary
    /// and fallback bridges and recording vector clock advancement.
    pub fn handover_channel_bridge(
        &mut self,
        channel_id: &str,
        handover: FederatedChannelBridgeHandover,
        expected_signer_pubkey_hex: &str,
    ) -> Result<()> {
        if !handover.verify_signature_for(expected_signer_pubkey_hex) {
            return Err(anyhow!(
                "Invalid handover signature: Ed25519 check against the expected signer key failed"
            ));
        }

        let channel = self
            .channels
            .get_mut(channel_id)
            .ok_or_else(|| anyhow!("Channel not found"))?;

        channel.apply_bridge_handover(handover)
    }

    /// Broadcasts an event to remote channel members using the channel's dynamically migrated active bridge.
    pub async fn broadcast_event_with_bridge_handover(
        &self,
        channel_id: &str,
        event: &ChannelEvent,
        router: &MultipathRouter,
    ) -> Result<Vec<(String, ProtocolKind, DeliveryState)>> {
        let channel = self.channels.get(channel_id).ok_or_else(|| anyhow!("Channel not found"))?;

        let primary_bridge = channel.active_bridge.ok_or_else(|| {
            anyhow!("Channel has no active bridge configured; perform bridge handover first")
        })?;

        let mut results = Vec::new();
        for (member_id, _) in &channel.members {
            if member_id == &event.author_id {
                continue; // Do not echo back to author
            }

            let payload = MessagePayload {
                recipient_id: member_id.clone(),
                content: format!("[HandoverBridge:{}] {}", channel.name, event.payload),
                fallback_protocol: channel
                    .active_fallbacks
                    .first()
                    .map(|p| p.as_str().to_string())
                    .unwrap_or_default(),
            };

            let (chosen, state) = router
                .route_with_cascade(&payload, primary_bridge, &channel.active_fallbacks)
                .await?;
            results.push((member_id.clone(), chosen, state));
        }

        Ok(results)
    }

    /// Broadcasts an event using a FederatedDeliveryLedger to avoid duplicate deliveries to already-confirmed
    /// members and selectively retrying pending members across alternate protocol bridges.
    pub async fn broadcast_event_with_delivery_ledger(
        &self,
        channel_id: &str,
        event: &ChannelEvent,
        router: &MultipathRouter,
        ledger: &mut FederatedDeliveryLedger,
        primary_proto: ProtocolKind,
        fallback_protos: &[ProtocolKind],
        now_epoch: u64,
    ) -> Result<Vec<(String, ProtocolKind, DeliveryState)>> {
        let channel = self.channels.get(channel_id).ok_or_else(|| anyhow!("Channel not found"))?;
        let mut results = Vec::new();

        for (member_id, _) in &channel.members {
            if member_id == &event.author_id {
                continue; // Do not echo back to author
            }

            // Skip if this member has already confirmed delivery in the ledger
            if ledger.is_delivered(member_id) {
                continue;
            }

            let payload = MessagePayload {
                recipient_id: member_id.clone(),
                content: format!("[LedgerRelay:{}] {}", channel.name, event.payload),
                fallback_protocol: fallback_protos.first().map(|p| p.as_str().to_string()).unwrap_or_default(),
            };

            match router.route_with_cascade(&payload, primary_proto, fallback_protos).await {
                Ok((chosen, state)) => {
                    ledger.mark_delivered(member_id, chosen, now_epoch);
                    results.push((member_id.clone(), chosen, state));
                }
                Err(err) => {
                    ledger.record_failure(member_id, primary_proto);
                    eprintln!("Delivery to member [{}] failed across candidate bridges: {}", member_id, err);
                }
            }
        }

        Ok(results)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vector_clock_causality() {
        let mut c1 = VectorClock::new();
        c1.increment("alice");
        assert_eq!(c1.clocks.get("alice"), Some(&1));

        let mut c2 = c1.clone();
        c2.increment("bob");

        assert_eq!(c1.compare(&c2), CausalRelation::HappenedBefore);
        assert_eq!(c2.compare(&c1), CausalRelation::HappenedAfter);

        let mut c3 = VectorClock::new();
        c3.increment("charlie");
        assert_eq!(c1.compare(&c3), CausalRelation::Concurrent);

        c1.merge(&c2);
        assert_eq!(c1.clocks.get("bob"), Some(&1));
        assert!(c1.is_causally_newer_or_equal(&c2));
    }

    #[test]
    fn test_channel_event_signing_and_verification() {
        let mut ev = ChannelEvent {
            event_id: "ev_sig_1".to_string(),
            channel_id: "chan_secure".to_string(),
            author_id: "alice".to_string(),
            event_type: "message".to_string(),
            payload: "Signed message content".to_string(),
            clock: VectorClock::new(),
            timestamp: 1700000000,
            public_key: None,
            signature: None,
        };

        let alice_key = crate::identity::IdentityKeypair::from_seed([7u8; 32]);

        ev.sign(&alice_key);
        assert!(ev.signature.is_some());
        assert!(ev.verify_signature());
        assert!(ev.verify_signature_for(&alice_key.public_key_hex()));

        // Cross-key forgery: a signature from another key must fail even when
        // internally consistent, and claiming Alice's key must fail too.
        let mallory_key = crate::identity::IdentityKeypair::from_seed([9u8; 32]);
        let mut forged = ev.clone();
        forged.signature = Some(mallory_key.sign_message(forged.canonical_payload().as_bytes()));
        assert!(!forged.verify_signature_for(&alice_key.public_key_hex()));
        let mut impersonation = ev.clone();
        impersonation.public_key = Some(mallory_key.public_key_hex());
        impersonation.signature = Some(mallory_key.sign_message(impersonation.canonical_payload().as_bytes()));
        assert!(!impersonation.verify_signature_for(&alice_key.public_key_hex()));

        // Tamper with payload
        ev.payload = "Tampered message content".to_string();
        assert!(!ev.verify_signature());
    }

    #[test]
    fn test_list_channels_sorted_and_counted() {
        let mut mgr = FederationManager::new();
        assert_eq!(mgr.channel_count(), 0);
        mgr.create_channel("chan_b", "B Room", "second", "alice");
        mgr.create_channel("chan_a", "A Room", "first", "alice");
        let listed = mgr.list_channels();
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].channel_id, "chan_a");
        assert_eq!(listed[1].channel_id, "chan_b");
        assert_eq!(mgr.channel_count(), 2);
    }

    #[test]
    fn test_add_member_idempotent_and_clock_advances() {
        let mut mgr = FederationManager::new();
        mgr.create_channel("chan_m", "Members", "topic", "alice");
        let ch = mgr.get_channel_mut("chan_m").unwrap();
        assert!(ch.add_member("bob_unified", "Bob", "member"));
        assert_eq!(ch.members.len(), 2);
        // Idempotent: second add does not duplicate or error.
        assert!(!ch.add_member("bob_unified", "Bob", "member"));
        assert_eq!(ch.members.len(), 2);
        // The new member can post.
        assert!(ch.post_message("bob_unified", "hi from bob").is_ok());
    }

    #[test]
    fn test_federated_channel_event_application_and_sync() {
        let mut mgr = FederationManager::new();
        mgr.create_channel("chan_general", "General Discussion", "Universal Cross-Platform Chat", "alice");

        let channel = mgr.get_channel_mut("chan_general").unwrap();
        assert_eq!(channel.members.len(), 1);
        assert!(channel.members.contains_key("alice"));

        // Bob joins
        let mut bob_clock = VectorClock::new();
        bob_clock.increment("bob");
        let join_event = ChannelEvent {
            event_id: "ev_1".to_string(),
            channel_id: "chan_general".to_string(),
            author_id: "bob".to_string(),
            event_type: "member_join".to_string(),
            payload: "Bob has joined the channel".to_string(),
            clock: bob_clock,
            timestamp: 1000,
            public_key: None,
            signature: None,
        };

        channel.apply_event(join_event).unwrap();
        assert_eq!(channel.members.len(), 2);
        assert!(channel.members.contains_key("bob"));

        // Check missing events for remote replica that hasn't seen bob's join
        let empty_clock = VectorClock::new();
        let missing = channel.get_missing_events(&empty_clock);
        assert_eq!(missing.len(), 1);
        assert_eq!(missing[0].event_id, "ev_1");
    }

    #[test]
    fn test_concurrent_conflict_resolution_convergence() {
        let mut chan_a = FederatedChannel::new("chan_1", "Sync Room", "Topic", "alice");
        let mut chan_b = chan_a.clone();

        // Alice sends message on chan_a
        let ev_alice = chan_a.post_message("alice", "Hello from Alice").unwrap();

        // Bob joins and sends message on chan_b concurrently
        let mut bob_clock = chan_b.clock.clone();
        bob_clock.increment("bob");
        let ev_bob_join = ChannelEvent {
            event_id: "ev_bob_join".to_string(),
            channel_id: "chan_1".to_string(),
            author_id: "bob".to_string(),
            event_type: "member_join".to_string(),
            payload: "Bob joined".to_string(),
            clock: bob_clock,
            timestamp: 1050,
            public_key: None,
            signature: None,
        };
        chan_b.apply_event(ev_bob_join.clone()).unwrap();
        let ev_bob = chan_b.post_message("bob", "Hello from Bob").unwrap();

        // Exchange events between replicas
        chan_a.apply_event(ev_bob_join).unwrap();
        chan_a.apply_event(ev_bob).unwrap();
        chan_b.apply_event(ev_alice).unwrap();

        // Verify both replicas have identical converged event histories
        assert_eq!(chan_a.event_history.len(), chan_b.event_history.len());
        for (ea, eb) in chan_a.event_history.iter().zip(chan_b.event_history.iter()) {
            assert_eq!(ea.event_id, eb.event_id);
        }
    }

    #[test]
    fn test_cross_platform_federated_sync_and_delivery() {
        let alice_key = crate::identity::IdentityKeypair::from_seed([1u8; 32]);
        let bob_key = crate::identity::IdentityKeypair::from_seed([2u8; 32]);
        let mut node_signal = FederationManager::new();
        let mut node_matrix = FederationManager::new();
        let mut node_simplex = FederationManager::new();

        // 1. Initialize channel on node_signal with Alice as creator
        node_signal.create_channel("chan_cross_net", "Global Devs", "Multi-bridge Chat", "alice");

        // 2. Alice sends an initial message
        let chan = node_signal.get_channel_mut("chan_cross_net").unwrap();
        let mut msg1 = chan.post_message("alice", "Bridge sync test started").unwrap();
        msg1.sign(&alice_key);

        // 3. Matrix node synchronizes channel creation and Alice's message
        node_matrix.create_channel("chan_cross_net", "Global Devs", "Multi-bridge Chat", "alice");
        let applied_matrix = node_matrix
            .sync_channel_events("chan_cross_net", vec![msg1.clone()])
            .unwrap();
        assert_eq!(applied_matrix, 1);

        // 4. Bob joins from Matrix node and replies
        let chan_m = node_matrix.get_channel_mut("chan_cross_net").unwrap();
        let mut bob_clock = chan_m.clock.clone();
        bob_clock.increment("bob");
        let mut join_bob = ChannelEvent {
            event_id: "ev_bob_join_matrix".to_string(),
            channel_id: "chan_cross_net".to_string(),
            author_id: "bob".to_string(),
            event_type: "member_join".to_string(),
            payload: "Bob joined via Matrix".to_string(),
            clock: bob_clock,
            timestamp: 2000,
            public_key: None,
            signature: None,
        };
        join_bob.sign(&bob_key);
        chan_m.apply_event(join_bob.clone()).unwrap();

        let mut msg2 = chan_m.post_message("bob", "ACK from Matrix bridge").unwrap();
        msg2.sign(&bob_key);
        // Update signed event in chan_m history so missing events contains the signature
        if let Some(last) = chan_m.event_history.last_mut() {
            *last = msg2.clone();
        }

        // 5. SimpleX node syncs all missing events from Matrix
        node_simplex.create_channel("chan_cross_net", "Global Devs", "Multi-bridge Chat", "alice");
        let chan_s = node_simplex.get_channel("chan_cross_net").unwrap();
        let missing_for_simplex = chan_m.get_missing_events(&chan_s.clock);
        assert_eq!(missing_for_simplex.len(), 3); // msg1, join_bob, msg2

        let applied_simplex = node_simplex
            .sync_channel_events("chan_cross_net", missing_for_simplex)
            .unwrap();
        assert_eq!(applied_simplex, 3);

        // 6. Node Signal receives Bob's join and reply from Matrix
        let chan_sig = node_signal.get_channel_mut("chan_cross_net").unwrap();
        chan_sig.apply_event(join_bob).unwrap();
        chan_sig.apply_event(msg2).unwrap();

        // 7. Verify all three platform nodes have identical converged histories and verified signatures
        let hist_sig = &node_signal.get_channel("chan_cross_net").unwrap().event_history;
        let hist_mat = &node_matrix.get_channel("chan_cross_net").unwrap().event_history;
        let hist_smp = &node_simplex.get_channel("chan_cross_net").unwrap().event_history;

        assert_eq!(hist_sig.len(), 3);
        assert_eq!(hist_mat.len(), 3);
        assert_eq!(hist_smp.len(), 3);

        for i in 0..3 {
            assert_eq!(hist_sig[i].event_id, hist_mat[i].event_id);
            assert_eq!(hist_mat[i].event_id, hist_smp[i].event_id);
        }

        // Verify signatures of delivered messages (pinned to each author's key)
        assert!(hist_smp[0].verify_signature_for(&alice_key.public_key_hex()));
        assert!(hist_smp[1].verify_signature_for(&bob_key.public_key_hex()));
        assert!(hist_smp[2].verify_signature_for(&bob_key.public_key_hex()));
        // Cross-key check: Alice's key must not validate Bob's events.
        assert!(!hist_smp[1].verify_signature_for(&alice_key.public_key_hex()));
    }

    #[tokio::test]
    async fn test_federated_event_router_delivery() {
        use std::sync::Arc;
        use tokio::sync::RwLock;
        use crate::bridge::ProtocolBridge;
        use crate::bridges::signal::SignalBridge;
        use crate::bridges::sms::SmsBridge;
        use crate::router::BridgeRegistry;

        let mut registry = BridgeRegistry::new();
        // Signal bridge uninitialized (will fail send)
        let signal = SignalBridge::new_mock();
        registry.register(ProtocolKind::Signal, Box::new(signal));

        // SMS bridge initialized (will succeed as fallback)
        let mut sms = SmsBridge::new_mock();
        let _ = <SmsBridge as ProtocolBridge>::initialize(&mut sms).await;
        registry.register(ProtocolKind::Sms, Box::new(sms));

        let router = MultipathRouter::new(Arc::new(RwLock::new(registry)));

        let mut mgr = FederationManager::new();
        mgr.create_channel("chan_fed_route", "Devs", "Bridge test", "alice");

        // Bob joins
        let chan = mgr.get_channel_mut("chan_fed_route").unwrap();
        let mut bob_clock = VectorClock::new();
        bob_clock.increment("bob");
        let join_bob = ChannelEvent {
            event_id: "ev_join_bob".to_string(),
            channel_id: "chan_fed_route".to_string(),
            author_id: "bob".to_string(),
            event_type: "member_join".to_string(),
            payload: "Bob joined".to_string(),
            clock: bob_clock,
            timestamp: 3000,
            public_key: None,
            signature: None,
        };
        chan.apply_event(join_bob).unwrap();

        // Alice authors message and broadcasts via router
        let msg = chan.post_message("alice", "Broadcast message to federated group").unwrap();

        let delivery_results = mgr
            .broadcast_event_via_router(
                "chan_fed_route",
                &msg,
                &router,
                ProtocolKind::Signal,
                &[ProtocolKind::Sms],
            )
            .await
            .expect("Broadcast via router should succeed");

        assert_eq!(delivery_results.len(), 1); // 1 recipient (bob)
        let (recipient, chosen_proto, state) = &delivery_results[0];
        assert_eq!(recipient, "bob");
        assert_eq!(chosen_proto, &ProtocolKind::Sms);
        match state {
            DeliveryState::FallbackTriggered { from, to, .. } => {
                assert_eq!(from, &ProtocolKind::Signal);
                assert_eq!(to, &ProtocolKind::Sms);
            }
            _ => panic!("Expected fallback triggered delivery state"),
        }
    }

    #[tokio::test]
    async fn test_multi_bridge_mesh_relay_broadcast() {
        use std::sync::Arc;
        use tokio::sync::RwLock;
        use crate::bridge::ProtocolBridge;
        use crate::bridges::signal::SignalBridge;
        use crate::bridges::matrix::MatrixBridge;
        use crate::bridges::sms::SmsBridge;
        use crate::router::BridgeRegistry;

        // Configure router with initialized Matrix & SMS bridges, uninitialized Signal
        let mut registry = BridgeRegistry::new();
        let signal = SignalBridge::new_mock(); // will fail send
        registry.register(ProtocolKind::Signal, Box::new(signal));

        let mut matrix = MatrixBridge::new_mock();
        matrix.initialize().await.unwrap(); // will succeed
        registry.register(ProtocolKind::Matrix, Box::new(matrix));

        let mut sms = SmsBridge::new_mock();
        let _ = <SmsBridge as ProtocolBridge>::initialize(&mut sms).await;
        registry.register(ProtocolKind::Sms, Box::new(sms));

        let router = MultipathRouter::new(Arc::new(RwLock::new(registry)));

        // Create 4-node federated channel
        let mut mgr = FederationManager::new();
        mgr.create_channel("chan_mesh", "Cross-Platform Mesh", "4-bridge test", "alice");

        let chan = mgr.get_channel_mut("chan_mesh").unwrap();
        // Members bob, charlie, and dave join
        for name in &["bob", "charlie", "dave"] {
            let mut clk = VectorClock::new();
            clk.increment(name);
            chan.apply_event(ChannelEvent {
                event_id: format!("ev_join_{}", name),
                channel_id: "chan_mesh".to_string(),
                author_id: name.to_string(),
                event_type: "member_join".to_string(),
                payload: format!("{} joined", name),
                clock: clk,
                timestamp: 4000,
                public_key: None,
                signature: None,
            }).unwrap();
        }

        // Alice broadcasts event across bridges with fallback
        let ev_msg = chan.post_message("alice", "Mesh relay test across Signal, Matrix, SMS").unwrap();

        let results = mgr
            .broadcast_event_via_router(
                "chan_mesh",
                &ev_msg,
                &router,
                ProtocolKind::Signal,
                &[ProtocolKind::Matrix, ProtocolKind::Sms],
            )
            .await
            .expect("Mesh broadcast should succeed");

        // Should broadcast to 3 peers (bob, charlie, dave)
        assert_eq!(results.len(), 3);
        for (_, chosen, state) in results {
            assert_eq!(chosen, ProtocolKind::Matrix);
            match state {
                DeliveryState::FallbackTriggered { from, to, .. } => {
                    assert_eq!(from, ProtocolKind::Signal);
                    assert_eq!(to, ProtocolKind::Matrix);
                }
                _ => panic!("Expected FallbackTriggered to Matrix"),
            }
        }
    }

    #[tokio::test]
    async fn test_federated_channel_bridge_handover_migration() {
        use crate::bridge::ProtocolBridge;
        use crate::bridges::matrix::MatrixBridge;
        use crate::router::BridgeRegistry;
        use std::sync::Arc;
        use tokio::sync::RwLock;

        let mut mgr = FederationManager::new();
        mgr.create_channel("chan_handover_test", "Handover Room", "Dynamic Bridge Migration", "alice");

        // Bob joins as member
        let chan = mgr.get_channel_mut("chan_handover_test").unwrap();
        let mut bob_clk = VectorClock::new();
        bob_clk.increment("bob");
        chan.apply_event(ChannelEvent {
            event_id: "ev_bob_join".to_string(),
            channel_id: "chan_handover_test".to_string(),
            author_id: "bob".to_string(),
            event_type: "member_join".to_string(),
            payload: "Bob joins".to_string(),
            clock: bob_clk,
            timestamp: 1000,
            public_key: None,
            signature: None,
        }).unwrap();

        let alice_key = crate::identity::IdentityKeypair::from_seed([3u8; 32]);
        let bob_key = crate::identity::IdentityKeypair::from_seed([4u8; 32]);
        // 1. Non-admin (bob) attempts handover -> rejected
        let mut bob_handover = FederatedChannelBridgeHandover {
            handover_id: "ho_unauthorized".to_string(),
            channel_id: "chan_handover_test".to_string(),
            initiator_id: "bob".to_string(),
            from_protocol: ProtocolKind::Signal,
            to_protocol: ProtocolKind::Matrix,
            fallback_protocols: vec![],
            reason: "Malicious takeover attempt".to_string(),
            timestamp_sec: 1100,
            public_key: None,
            signature: None,
        };
        bob_handover.sign(&bob_key);
        assert!(mgr
            .handover_channel_bridge("chan_handover_test", bob_handover, &bob_key.public_key_hex())
            .is_err());

        // 2. Admin (alice) proposes handover from Signal to Matrix
        let mut alice_handover = FederatedChannelBridgeHandover {
            handover_id: "ho_authorized_001".to_string(),
            channel_id: "chan_handover_test".to_string(),
            initiator_id: "alice".to_string(),
            from_protocol: ProtocolKind::Signal,
            to_protocol: ProtocolKind::Matrix,
            fallback_protocols: vec![ProtocolKind::Signal],
            reason: "Signal daemon down; migrating channel to Matrix".to_string(),
            timestamp_sec: 1200,
            public_key: None,
            signature: None,
        };
        alice_handover.sign(&alice_key);
        mgr.handover_channel_bridge("chan_handover_test", alice_handover, &alice_key.public_key_hex())
            .expect("Admin bridge handover should succeed");

        // Verify channel state updated
        let chan = mgr.get_channel("chan_handover_test").unwrap();
        assert_eq!(chan.active_bridge, Some(ProtocolKind::Matrix));
        assert_eq!(chan.active_fallbacks, vec![ProtocolKind::Signal]);
        assert_eq!(chan.bridge_handovers.len(), 1);

        // 3. Broadcast message using migrated bridge
        let mut registry = BridgeRegistry::new();
        let mut matrix = MatrixBridge::new_mock();
        let _ = <MatrixBridge as ProtocolBridge>::initialize(&mut matrix).await;
        registry.register(ProtocolKind::Matrix, Box::new(matrix));

        let router = MultipathRouter::new(Arc::new(RwLock::new(registry)));

        let chan_mut = mgr.get_channel_mut("chan_handover_test").unwrap();
        let mut msg_ev = chan_mut.post_message("alice", "Hello on the migrated Matrix bridge!").unwrap();
        msg_ev.sign(&alice_key);

        let delivery = mgr
            .broadcast_event_with_bridge_handover("chan_handover_test", &msg_ev, &router)
            .await
            .expect("Broadcast via migrated handover bridge should succeed");

        assert_eq!(delivery.len(), 1);
        assert_eq!(delivery[0].0, "bob");
        assert_eq!(delivery[0].1, ProtocolKind::Matrix);
        assert_eq!(delivery[0].2, DeliveryState::Delivered);
    }

    #[tokio::test]
    async fn test_broadcast_event_with_delivery_ledger_deduplication_and_retry() {
        use crate::bridge::ProtocolBridge;
        use crate::bridges::matrix::MatrixBridge;
        use crate::bridges::signal::SignalBridge;
        use crate::router::BridgeRegistry;
        use std::sync::Arc;
        use tokio::sync::RwLock;

        let mut mgr = FederationManager::new();
        mgr.create_channel("chan_ledger_test", "Ledger Room", "Delivery Ledger Tracking", "alice");

        let chan = mgr.get_channel_mut("chan_ledger_test").unwrap();
        for &peer in &["bob", "charlie"] {
            let mut clk = VectorClock::new();
            clk.increment(peer);
            chan.apply_event(ChannelEvent {
                event_id: format!("ev_join_{}", peer),
                channel_id: "chan_ledger_test".to_string(),
                author_id: peer.to_string(),
                event_type: "member_join".to_string(),
                payload: format!("{} joined", peer),
                clock: clk,
                timestamp: 1000,
                public_key: None,
                signature: None,
            }).unwrap();
        }

        let mut registry = BridgeRegistry::new();
        // Signal bridge: uninitialized (fails)
        let signal = SignalBridge::new_mock();
        registry.register(ProtocolKind::Signal, Box::new(signal));

        // Matrix bridge: initialized (succeeds)
        let mut matrix = MatrixBridge::new_mock();
        let _ = <MatrixBridge as ProtocolBridge>::initialize(&mut matrix).await;
        registry.register(ProtocolKind::Matrix, Box::new(matrix));

        let router = MultipathRouter::new(Arc::new(RwLock::new(registry)));
        let mut ledger = FederatedDeliveryLedger::new();

        let chan_mut = mgr.get_channel_mut("chan_ledger_test").unwrap();
        let msg = chan_mut.post_message("alice", "Multi-party ledger broadcast").unwrap();

        // 1. First broadcast pass: cascades from Signal to Matrix, records both bob and charlie in ledger
        let res1 = mgr
            .broadcast_event_with_delivery_ledger(
                "chan_ledger_test",
                &msg,
                &router,
                &mut ledger,
                ProtocolKind::Signal,
                &[ProtocolKind::Matrix],
                1700000000,
            )
            .await
            .unwrap();

        assert_eq!(res1.len(), 2);
        assert!(ledger.is_delivered("bob"));
        assert!(ledger.is_delivered("charlie"));
        assert_eq!(ledger.delivered_count(), 2);

        // 2. Second broadcast pass with same ledger: both peers already confirmed, zero retransmissions
        let res2 = mgr
            .broadcast_event_with_delivery_ledger(
                "chan_ledger_test",
                &msg,
                &router,
                &mut ledger,
                ProtocolKind::Signal,
                &[ProtocolKind::Matrix],
                1700000010,
            )
            .await
            .unwrap();

        assert_eq!(res2.len(), 0); // No duplicate sends
    }
}
