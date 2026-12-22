// OmniCore Desktop UI and System Tray Runner
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

pub mod state {
    use serde::{Deserialize, Serialize};
    use std::sync::Mutex;

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct BridgeStatusInfo {
        pub name: String,
        pub protocol: String,
        pub status: String,
        pub endpoint: String,
        pub latency_ms: u64,
        pub fallback_priority: u32,
        pub connected: bool,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct ContactInfo {
        pub id: i64,
        pub name: String,
        pub unified_id: String,
        pub primary_protocol: String,
        pub fallback_protocol: String,
        pub avatar_initials: String,
        pub status: String,
        pub mapped_protocols: Vec<String>,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct MessageItem {
        pub id: String,
        pub sender: String,
        pub recipient: String,
        pub content: String,
        pub protocol: String,
        pub timestamp: String,
        pub is_outgoing: bool,
        pub status: String,
        /// Emoji reactions ({emoji, author}) — parity-tier feature shared by
        /// every reference messenger. Empty for messages nobody reacted to.
        #[serde(default)]
        pub reactions: Vec<ReactionItem>,
        /// Thread reply link (parity tier §2.4–2.5): parent message id.
        /// `None` = top-level. `serde(default)` keeps old snapshots parseable.
        #[serde(default)]
        pub reply_to_message_id: Option<i64>,
        /// Quoted preview captured at reply time (survives TTL pruning).
        #[serde(default)]
        pub quoted_preview: Option<String>,
        /// Disappearing-message expiry (epoch secs). `None` = keep.
        #[serde(default)]
        pub expires_at: Option<i64>,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct ThreadPinInfo {
        pub thread_id: i64,
        pub pinned_at: i64,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct StoryInfo {
        pub id: i64,
        pub author: String,
        pub content: String,
        pub mime: String,
        pub created_at: i64,
        pub expires_at: i64,
    }

    /// Layout variant (parity tier §5): root nav / thread-row / composer
    /// geometry. Layout-only — same handlers, state, and honesty contract.
    #[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
    pub struct LayoutVariant {
        pub nav: String,
        pub thread_row: String,
        pub composer: String,
    }

    impl Default for LayoutVariant {
        fn default() -> Self {
            Self { nav: "signal".to_string(), thread_row: "whatsapp".to_string(), composer: "pill".to_string() }
        }
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct ReactionItem {
        pub emoji: String,
        pub author: String,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct SystemMetrics {
        pub version: String,
        pub active_bridges: usize,
        pub queued_messages: usize,
        pub encryption: String,
        pub uptime_secs: u64,
        pub server_running: bool,
    }

    /// One engine capability surfaced on the consolidated dashboard.
    /// `engine_symbol` names the real omnicore-engine type/function so the UI
    /// never advertises a feature the engine does not implement.
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct CapabilityInfo {
        pub area: String,
        pub name: String,
        pub description: String,
        pub engine_symbol: String,
        pub status: String,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct RoutingProfileInfo {
        pub id: String,
        pub label: String,
        pub description: String,
        pub engine_symbol: String,
        pub recommended: bool,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct SecurityStatus {
        pub identity_name: String,
        pub unified_id: String,
        pub fingerprint: String,
        pub identity_verified: bool,
        pub tor_enabled: bool,
        pub tor_proxy_url: String,
        pub tor_status: String,
        pub backup_enabled: bool,
        pub backup_description: String,
        pub ratchet_description: String,
        pub encryption: String,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct NetworkStatus {
        pub federation_channels: usize,
        pub federation_description: String,
        pub mesh_peers: usize,
        pub mesh_description: String,
        pub discovery_description: String,
        pub active_calls: usize,
        pub call_description: String,
        pub outbox_queued: usize,
        pub outbox_description: String,
        pub telemetry_summary: String,
        pub appliance_action: String,
        pub reputation_description: String,
        pub daemon_url: String,
        pub daemon_sessions: usize,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct ActivityEvent {
        pub id: String,
        pub kind: String,
        pub detail: String,
        pub timestamp: String,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct BridgeDiagnosis {
        pub protocol: String,
        pub total_attempts: u32,
        pub successful_attempts: u32,
        pub average_latency_ms: u64,
        pub consecutive_failures: u32,
        pub circuit_state: String,
        pub anomalies: Vec<String>,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct MeshInfo {
        pub connected_peers: usize,
        pub queued_forwards: usize,
        pub seen_packets: usize,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct PeerTrustInfo {
        pub name: String,
        pub score: i32,
        pub tier: String,
        pub successful_deliveries: u32,
        pub spam_violations: u32,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct CallInfo {
        pub route_id: String,
        pub contact_name: String,
        pub source_protocol: String,
        pub target_protocol: String,
        pub state: String,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct BackupSummary {
        pub manifest_id: String,
        pub total_chunks: usize,
        pub total_plaintext_size: usize,
        pub cipher_algorithm: String,
        pub created_at: u64,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct DiscoveredPeerInfo {
        pub client_id: String,
        pub unified_id: String,
        pub address: String,
        pub supported_protocols: Vec<String>,
        pub last_seen: u64,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct AttachmentInfo {
        pub id: i64,
        pub message_id: i64,
        pub recipient: String,
        pub file_name: String,
        pub mime_type: String,
        pub file_size_bytes: i64,
        pub sha256_hash: String,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct ImportedIdentity {
        pub display_name: String,
        pub unified_id: String,
        pub fingerprint: String,
        pub verified: bool,
        pub mapped_protocols: Vec<String>,
        pub added_as_contact: bool,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct PrekeyBundleInfo {
        pub identity_key: String,
        pub signed_prekey: String,
        pub one_time_prekeys_remaining: usize,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct DaemonStatus {
        pub url: String,
        pub running: bool,
        pub sessions: usize,
        pub subscribed_channel: Option<String>,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct ChannelInfo {
        pub id: String,
        pub name: String,
        pub topic: String,
        pub bridge_protocol: String,
        pub member_count: usize,
        pub event_count: usize,
    }

    pub struct AppState {
        pub contacts: Mutex<Vec<ContactInfo>>,
        pub messages: Mutex<Vec<MessageItem>>,
        pub bridges: Mutex<Vec<BridgeStatusInfo>>,
        pub server_running: Mutex<bool>,
        pub start_time: std::time::Instant,
        pub routing_profile: Mutex<String>,
        pub tor_enabled: Mutex<bool>,
        // Stateful routing helpers persisted across sends so profiles behave
        // like the engine intends (dedup window, p95 history, byte quotas).
        pub dedup_ledger: tokio::sync::Mutex<omnicore_engine::router::EgressDeduplicationLedger>,
        pub latency_estimator: tokio::sync::Mutex<omnicore_engine::router::RouteLatencyEstimator>,
        pub bandwidth_shaper: tokio::sync::Mutex<omnicore_engine::router::RouteBandwidthShaper>,
        pub canary_detector: tokio::sync::Mutex<omnicore_engine::router::CanaryDropDetector>,
        pub receipt_tracker: tokio::sync::Mutex<omnicore_engine::router::ReceiptTracker>,
        // In-process daemon session: the desktop UI registers as a
        // WebSocketServer client and receives broadcast events for its sends.
        // (The engine daemon is session/RPC logic; a real TCP listener is
        // still future work — mobile connects over WebSocket separately.)
        pub daemon: tokio::sync::RwLock<omnicore_engine::server::WebSocketServer>,
        pub daemon_listener_started: Mutex<bool>,
        // SQLCipher persistence: None until init_engine opens the DB file.
        // In-memory contacts/messages remain the UI cache; the DB is the
        // durable store restored on launch.
        // Shared with the daemon (WebSocketServer::set_ledger) so ledger
        // RPCs (GetPayments / CreatePaymentRequest) see the same rows —
        // Arc because the server outlives any single command frame.
        pub db: std::sync::Arc<Mutex<Option<omnicore_engine::db::Database>>>,
        // Cached identity keypair (seed persisted in key_store as
        // ("identity", "local_user", "ed25519_seed") so the fingerprint is
        // stable across restarts). None until first use.
        pub identity_key: Mutex<Option<omnicore_engine::identity::IdentityKeypair>>,
        pub activity: Mutex<Vec<ActivityEvent>>,
        // Group channels live in the real FederationManager (vector clocks,
        // members, event history), not a UI-local list.
        pub federation: tokio::sync::Mutex<omnicore_engine::federation::FederationManager>,
        // Router shared with the daemon so group posts can broadcast.
        pub router: tokio::sync::RwLock<Option<std::sync::Arc<omnicore_engine::router::MultipathRouter>>>,
        // Federation snapshot loaded from DB (sync context), applied to the
        // async federation mutex by init_engine.
        pub pending_federation: Mutex<Option<Vec<omnicore_engine::federation::FederatedChannel>>>,
        // Offline outbox: failed sends queue here with backoff retry.
        // Payload bytes are JSON {recipient, content, primary, fallback}.
        pub outbox: tokio::sync::Mutex<omnicore_engine::outbox::OutboxManager>,
        // Last backup created this session (manifest + chunks, in memory).
        pub last_backup: Mutex<Option<(omnicore_engine::backup::BackupManifest, Vec<omnicore_engine::backup::EncryptedChunk>)>>,
        // Cross-protocol call gateway + active call routes.
        pub call_gateway: Mutex<omnicore_engine::call::CrossProtocolCallGateway>,
        pub call_routes: Mutex<Vec<CallInfo>>,
        // Peer reputation: delivery acks build trust, spam would erode it.
        pub reputation: Mutex<omnicore_engine::reputation::ReputationEngine>,
        // Local mesh transport daemon (BLE / Wi-Fi Direct channels).
        pub mesh: Mutex<omnicore_engine::mesh::MeshTransportDaemon>,
        // Published pre-key bundle for offline-first encrypted handshakes;
        // one-time keys are consumed singly and never reused.
        pub prekey_bundle: Mutex<Option<omnicore_engine::ratchet::PreKeyBundle>>,
        // Attachments recorded this session + restored from SQLCipher.
        pub attachments: Mutex<Vec<AttachmentInfo>>,
        // LAN peer discovery (UDP beacons) for serverless local sync.
        pub discovery: Mutex<omnicore_engine::discovery::PeerDiscovery>,
    }

    impl Default for AppState {
        fn default() -> Self {
            Self {
                contacts: Mutex::new(vec![
                    ContactInfo {
                        id: 1,
                        name: "Alice Montgomery".to_string(),
                        unified_id: "alice_unified_1".to_string(),
                        primary_protocol: "Signal".to_string(),
                        fallback_protocol: "Matrix".to_string(),
                        avatar_initials: "AM".to_string(),
                        status: "Online".to_string(),
                        mapped_protocols: vec!["Signal".to_string(), "Matrix".to_string(), "SMS".to_string()],
                    },
                    ContactInfo {
                        id: 2,
                        name: "Bob Sterling".to_string(),
                        unified_id: "bob_unified_2".to_string(),
                        primary_protocol: "Matrix".to_string(),
                        fallback_protocol: "Discord".to_string(),
                        avatar_initials: "BS".to_string(),
                        status: "Away".to_string(),
                        mapped_protocols: vec!["Matrix".to_string(), "Discord".to_string()],
                    },
                    ContactInfo {
                        id: 3,
                        name: "Charlie Vance".to_string(),
                        unified_id: "charlie_unified_3".to_string(),
                        primary_protocol: "Discord".to_string(),
                        fallback_protocol: "Signal".to_string(),
                        avatar_initials: "CV".to_string(),
                        status: "Offline".to_string(),
                        mapped_protocols: vec!["Discord".to_string(), "Signal".to_string()],
                    },
                    ContactInfo {
                        id: 4,
                        name: "Dana Scully".to_string(),
                        unified_id: "dana_unified_4".to_string(),
                        primary_protocol: "Simplex".to_string(),
                        fallback_protocol: "Tox".to_string(),
                        avatar_initials: "DS".to_string(),
                        status: "Online".to_string(),
                        mapped_protocols: vec!["Simplex".to_string(), "Tox".to_string()],
                    },
                ]),
                messages: Mutex::new(vec![
                    MessageItem {
                        id: "msg_1".to_string(),
                        sender: "Alice Montgomery".to_string(),
                        recipient: "You".to_string(),
                        content: "Hey Robert! Is OmniCore cross-protocol routing active?".to_string(),
                        protocol: "Signal".to_string(),
                        timestamp: "10:42 AM".to_string(),
                        is_outgoing: false,
                        status: "delivered".to_string(),
                        reactions: vec![],
                        reply_to_message_id: None,
                        quoted_preview: None,
                        expires_at: None,
                    },
                    MessageItem {
                        id: "msg_2".to_string(),
                        sender: "You".to_string(),
                        recipient: "Alice Montgomery".to_string(),
                        content: "Yes, fully active! Routing across Signal, Matrix, Simplex, and Discord seamlessly.".to_string(),
                        protocol: "Multi-Route (Signal)".to_string(),
                        timestamp: "10:43 AM".to_string(),
                        is_outgoing: true,
                        status: "delivered".to_string(),
                        reactions: vec![],
                        reply_to_message_id: None,
                        quoted_preview: None,
                        expires_at: None,
                    },
                    MessageItem {
                        id: "msg_3".to_string(),
                        sender: "Bob Sterling".to_string(),
                        recipient: "You".to_string(),
                        content: "Confirming bridge sync token received via Matrix homeserver.".to_string(),
                        protocol: "Matrix".to_string(),
                        timestamp: "10:45 AM".to_string(),
                        is_outgoing: false,
                        status: "delivered".to_string(),
                        reactions: vec![],
                        reply_to_message_id: None,
                        quoted_preview: None,
                        expires_at: None,
                    },
                ]),
                bridges: Mutex::new(vec![
                    BridgeStatusInfo {
                        name: "Signal Daemon Bridge".to_string(),
                        protocol: "Signal".to_string(),
                        status: "Offline — no live transport".to_string(),
                        endpoint: "unix:///var/run/signald/signald.sock".to_string(),
                        latency_ms: 0,
                        fallback_priority: 1,
                        connected: false,
                    },
                    BridgeStatusInfo {
                        name: "Matrix Synapse/Dendrite".to_string(),
                        protocol: "Matrix".to_string(),
                        status: "Offline — no live transport".to_string(),
                        endpoint: "https://matrix.org".to_string(),
                        latency_ms: 0,
                        fallback_priority: 2,
                        connected: false,
                    },
                    BridgeStatusInfo {
                        name: "Discord Gateway Bridge".to_string(),
                        protocol: "Discord".to_string(),
                        status: "Offline — no live transport".to_string(),
                        endpoint: "wss://gateway.discord.gg".to_string(),
                        latency_ms: 0,
                        fallback_priority: 3,
                        connected: false,
                    },
                    BridgeStatusInfo {
                        name: "SimpleX Chat Isolated Broker".to_string(),
                        protocol: "Simplex".to_string(),
                        status: "Standby".to_string(),
                        endpoint: "simplex://broker.v3.local".to_string(),
                        latency_ms: 60,
                        fallback_priority: 4,
                        connected: false,
                    },
                    BridgeStatusInfo {
                        name: "Tox Distributed P2P Core".to_string(),
                        protocol: "Tox".to_string(),
                        status: "Standby".to_string(),
                        endpoint: "dht://bootstrap.tox.chat".to_string(),
                        latency_ms: 95,
                        fallback_priority: 5,
                        connected: false,
                    },
                    BridgeStatusInfo {
                        name: "iMessage BlueBubbles/OSX Relay".to_string(),
                        protocol: "iMessage".to_string(),
                        status: "Configured".to_string(),
                        endpoint: "https://relay.imessage.local".to_string(),
                        latency_ms: 50,
                        fallback_priority: 6,
                        connected: false,
                    },
                    BridgeStatusInfo {
                        name: "SMS / GSM Cellular Modem".to_string(),
                        protocol: "SMS".to_string(),
                        status: "Offline — no modem opened".to_string(),
                        endpoint: "serial:///dev/ttyUSB0".to_string(),
                        latency_ms: 0,
                        fallback_priority: 7,
                        connected: false,
                    },
                    BridgeStatusInfo {
                        name: "Nostr Relay Pool".to_string(),
                        protocol: "Nostr".to_string(),
                        status: "Standby".to_string(),
                        endpoint: "wss://relay.damus.io".to_string(),
                        latency_ms: 80,
                        fallback_priority: 8,
                        connected: false,
                    },
                ]),
                server_running: Mutex::new(true),
                start_time: std::time::Instant::now(),
                routing_profile: Mutex::new("optimal_cascade".to_string()),
                tor_enabled: Mutex::new(false),
                dedup_ledger: tokio::sync::Mutex::new(omnicore_engine::router::EgressDeduplicationLedger::new(120)),
                latency_estimator: tokio::sync::Mutex::new(omnicore_engine::router::RouteLatencyEstimator::new(64)),
                bandwidth_shaper: tokio::sync::Mutex::new(omnicore_engine::router::RouteBandwidthShaper::new(60)),
                canary_detector: tokio::sync::Mutex::new(omnicore_engine::router::CanaryDropDetector::new(30)),
                receipt_tracker: tokio::sync::Mutex::new(omnicore_engine::router::ReceiptTracker::new(30)),
                daemon: tokio::sync::RwLock::new(omnicore_engine::server::WebSocketServer::new("127.0.0.1", 18765)),
                daemon_listener_started: Mutex::new(false),
                db: std::sync::Arc::new(Mutex::new(None)),
                identity_key: Mutex::new(None),
                activity: Mutex::new(vec![
                    ActivityEvent { id: "evt_1".to_string(), kind: "DISPATCH_OK".to_string(), detail: "msg_1 routed to Alice Montgomery via Signal IPC (12 ms)".to_string(), timestamp: "10:43 AM".to_string() },
                    ActivityEvent { id: "evt_2".to_string(), kind: "MULTI_ROUTE".to_string(), detail: "msg_2 dual-path Signal primary, Matrix fallback armed".to_string(), timestamp: "10:43 AM".to_string() },
                    ActivityEvent { id: "evt_3".to_string(), kind: "SYNC_TOKEN".to_string(), detail: "Matrix homeserver sync token refreshed".to_string(), timestamp: "10:45 AM".to_string() },
                ]),
                federation: tokio::sync::Mutex::new({
                    let mut mgr = omnicore_engine::federation::FederationManager::new();
                    mgr.create_channel("chan_ops", "ops-room", "Federated operations channel", "local_user");
                    if let Some(ch) = mgr.get_channel_mut("chan_ops") {
                        ch.active_bridge = Some(omnicore_engine::models::ProtocolKind::Matrix);
                    }
                    mgr
                }),
                router: tokio::sync::RwLock::new(None),
                pending_federation: Mutex::new(None),
                outbox: tokio::sync::Mutex::new(omnicore_engine::outbox::OutboxManager::new(omnicore_engine::outbox::RetryPolicy::default())),
                last_backup: Mutex::new(None),
                call_gateway: Mutex::new(omnicore_engine::call::CrossProtocolCallGateway::new()),
                call_routes: Mutex::new(Vec::new()),
                reputation: Mutex::new(omnicore_engine::reputation::ReputationEngine::new(omnicore_engine::reputation::SpamHeuristicFilter::default())),
                mesh: Mutex::new(omnicore_engine::mesh::MeshTransportDaemon::new("local_user")),
            prekey_bundle: Mutex::new(None),
            attachments: Mutex::new(Vec::new()),
            discovery: Mutex::new(omnicore_engine::discovery::PeerDiscovery::new(crate::DISCOVERY_PORT, "omnicore_desktop", "local_user")),
            }
        }
    }
}

pub use state::*;

use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, State,
};

// --- Tauri Commands ---

#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! OmniCore engine online.", name)
}

pub const DESKTOP_SESSION_ID: &str = "desktop_main";
/// UDP port for LAN peer-discovery beacons (PeerDiscovery).
pub const DISCOVERY_PORT: u16 = 47654;

/// Formats epoch seconds as "YYYY-MM-DD HH:MM UTC" without a date crate
/// (Howard Hinnant's civil-from-days algorithm). Restored DB rows store raw
/// epoch seconds; the UI should never show a bare 10-digit number.
fn format_epoch_utc(epoch_secs: i64) -> String {
    let days = epoch_secs.div_euclid(86_400);
    let secs_of_day = epoch_secs.rem_euclid(86_400);
    let (hh, mm) = (secs_of_day / 3600, (secs_of_day % 3600) / 60);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{:04}-{:02}-{:02} {:02}:{:02} UTC", year, m, d, hh, mm)
}

fn contact_initials(name: &str) -> String {
    let initials: String = name.split_whitespace().filter_map(|w| w.chars().next()).collect::<String>().to_uppercase();
    if initials.is_empty() { "U".to_string() } else { initials }
}

fn db_contact_to_info(c: omnicore_engine::models::UnifiedContact) -> ContactInfo {
    let mut mapped = vec![c.primary_protocol.as_str().to_string()];
    for f in &c.fallback_protocols {
        let s = f.as_str().to_string();
        if !mapped.contains(&s) { mapped.push(s); }
    }
    ContactInfo {
        id: c.id,
        name: c.name.clone(),
        unified_id: c.unified_id.clone(),
        primary_protocol: c.primary_protocol.as_str().to_string(),
        fallback_protocol: c.fallback_protocols.first().map(|p| p.as_str().to_string()).unwrap_or_else(|| c.primary_protocol.as_str().to_string()),
        avatar_initials: contact_initials(&c.name),
        status: "Online".to_string(),
        mapped_protocols: mapped,
    }
}

/// Opens (or creates) the SQLCipher DB at `path`. First run seeds the DB from
/// the in-memory defaults; later runs restore contacts + history from disk.
/// Returns a human summary for Activity/status. Errors are returned, never
/// swallowed, so a broken DB is visible instead of silently in-memory-only.
fn init_database_at(state: &AppState, path: &std::path::Path, key: &str) -> Result<String, String> {
    let db = omnicore_engine::db::Database::init(path, key).map_err(|e| format!("DB open failed: {}", e))?;
    let existing = db.list_contacts().map_err(|e| e.to_string())?;
    let summary;
    if existing.is_empty() {
        // Seed: persist the default contacts and adopt their DB row ids.
        let defaults = state.contacts.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let mut seeded = Vec::new();
        for c in defaults {
            let primary = omnicore_engine::models::ProtocolKind::from_str_name(&c.primary_protocol).unwrap_or(omnicore_engine::models::ProtocolKind::Signal);
            let fallbacks: Vec<omnicore_engine::models::ProtocolKind> = c.mapped_protocols.iter().filter_map(|p| omnicore_engine::models::ProtocolKind::from_str_name(p)).filter(|p| *p != primary).collect();
            let row_id = db.insert_contact(&c.name, &c.unified_id, primary, &fallbacks).map_err(|e| e.to_string())?;
            seeded.push(ContactInfo { id: row_id, ..c });
        }
        *state.contacts.lock().unwrap_or_else(|e| e.into_inner()) = seeded;
        summary = "SQLCipher DB created and seeded with default contacts".to_string();
    } else {
        // Restore contacts and their conversation history.
        let infos: Vec<ContactInfo> = existing.iter().cloned().map(db_contact_to_info).collect();
        let mut restored_messages = Vec::new();
        for c in &existing {
            if let Ok(history) = db.get_conversation_history(c.id, 500) {
                for m in history {
                    restored_messages.push(MessageItem {
                        id: format!("db_{}", m.id),
                        sender: m.sender,
                        recipient: m.recipient,
                        content: m.content,
                        protocol: m.protocol.as_str().to_string(),
                        timestamp: format_epoch_utc(m.timestamp),
                        is_outgoing: m.is_outgoing,
                        status: m.state.as_str().to_string(),
                        reactions: m
                            .reactions
                            .into_iter()
                            .map(|r| ReactionItem { emoji: r.emoji, author: r.author })
                            .collect(),
                        reply_to_message_id: m.reply_to_message_id,
                        quoted_preview: m.quoted_preview,
                        expires_at: m.expires_at,
                    });
                }
            }
        }
        let msg_count = restored_messages.len();
        *state.contacts.lock().unwrap_or_else(|e| e.into_inner()) = infos;
        if !restored_messages.is_empty() {
            *state.messages.lock().unwrap_or_else(|e| e.into_inner()) = restored_messages;
        }
        summary = format!("SQLCipher DB restored {} contact(s), {} message(s)", existing.len(), msg_count);
    }
    // Restore persisted settings (routing profile, Tor, bridge toggles).
    if let Some(profile) = load_setting(&db, "routing_profile") {
        *state.routing_profile.lock().unwrap_or_else(|e| e.into_inner()) = profile;
    }
    if let Some(tor) = load_setting(&db, "tor_enabled") {
        *state.tor_enabled.lock().unwrap_or_else(|e| e.into_inner()) = tor == "1";
    }
    {
        let mut bridges = state.bridges.lock().unwrap_or_else(|e| e.into_inner());
        for b in bridges.iter_mut() {
            if let Some(v) = load_setting(&db, &format!("bridge_connected:{}", b.protocol)) {
                b.connected = v == "1";
                b.status = if b.connected { "Connected".to_string() } else { "Disconnected".to_string() };
            }
        }
    }
    // Restore attachment history (metadata + hashes; blobs stay in the
    // encrypted DB record, file bytes themselves are not duplicated here).
    if let Ok(rows) = db.list_recent_attachments(100) {
        let infos: Vec<AttachmentInfo> = rows.into_iter().map(|(a, recipient)| AttachmentInfo {
            id: a.id, message_id: a.message_id, recipient, file_name: a.file_name,
            mime_type: a.mime_type, file_size_bytes: a.file_size_bytes, sha256_hash: a.sha256_hash,
        }).collect();
        if !infos.is_empty() {
            *state.attachments.lock().unwrap_or_else(|e| e.into_inner()) = infos;
        }
    }
    // Stash any persisted federation snapshot; init_engine applies it to the
    // async federation mutex (this function runs in a sync context).
    if let Some(bytes) = db.get_key_material("settings", "desktop", "federation_channels").ok().flatten() {
        if let Ok(channels) = serde_json::from_slice::<Vec<omnicore_engine::federation::FederatedChannel>>(&bytes) {
            if !channels.is_empty() {
                *state.pending_federation.lock().unwrap_or_else(|e| e.into_inner()) = Some(channels);
            }
        }
    }
    *state.db.lock().unwrap_or_else(|e| e.into_inner()) = Some(db);
    Ok(summary)
}

/// Queues a failed send in the offline outbox for backoff retry.
async fn queue_failed_outgoing(state: &AppState, recipient: &str, content: &str, primary: &str, fallback: &str) {
    let contact_id = state.contacts.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|c| c.name == recipient).map(|c| c.id).unwrap_or(0);
    let payload = serde_json::json!({"recipient": recipient, "content": content, "primary": primary, "fallback": fallback});
    let candidates: Vec<omnicore_engine::models::ProtocolKind> = [primary, fallback].iter().filter_map(|p| omnicore_engine::models::ProtocolKind::from_str_name(p)).collect();
    let id = format!("outbox_{}_{}", recipient, now_epoch());
    state.outbox.lock().await.enqueue(&id, contact_id, payload.to_string().into_bytes(), candidates);
    let queued = state.outbox.lock().await.len();
    push_activity(state, "OUTBOX_QUEUED", format!("Failed send to {} queued for retry ({} in outbox)", recipient, queued));
}

/// Retries every ready outbox message once through the active routing
/// profile. Successes are appended + persisted; failures requeue with
/// backoff until the retry policy drops them (OUTBOX_DROPPED). Returns the
/// remaining queue length.
async fn retry_outbox_inner(state: &AppState) -> usize {
    let now = now_epoch();
    let ready = state.outbox.lock().await.pop_ready_messages(now);
    let profile = state.routing_profile.lock().unwrap().clone();
    for msg in ready {
        let parsed: Result<serde_json::Value, String> = serde_json::from_slice(&msg.payload_bytes).map_err(|e| e.to_string());
        let attempt = match parsed {
            Ok(v) => {
                let recipient = v["recipient"].as_str().unwrap_or_default().to_string();
                let content = v["content"].as_str().unwrap_or_default().to_string();
                let primary = v["primary"].as_str().unwrap_or("Signal").to_string();
                let fallback = v["fallback"].as_str().unwrap_or("Matrix").to_string();
                match execute_routing_profile(state, &profile, &recipient, &content, &primary, &fallback).await {
                    Ok((used, delivery)) => {
                        {
                            let mut messages = state.messages.lock().unwrap();
                            let next_id = format!("msg_{}", messages.len() + 1);
                            messages.push(MessageItem {
                                id: next_id,
                                sender: "You".to_string(),
                                recipient: recipient.clone(),
                                content: content.clone(),
                                protocol: format!("{} via {} (outbox retry)", used, profile),
                                timestamp: "Just now".to_string(),
                                is_outgoing: true,
                                status: delivery.clone(),
                                reactions: vec![],
                                reply_to_message_id: None,
                                quoted_preview: None,
                                expires_at: None,
                            });
                        }
                        persist_outgoing(state, &recipient, &used, &content, &delivery);
                        push_activity(state, "OUTBOX_RETRY_OK", format!("Outbox message to {} delivered on {} (attempt {})", recipient, used, msg.attempts + 1));
                        None
                    }
                    Err(e) => Some((e, msg)),
                }
            }
            Err(e) => Some((format!("Corrupt outbox payload: {}", e), msg)),
        };
        if let Some((err, failed_msg)) = attempt {
            let mut outbox = state.outbox.lock().await;
            if outbox.record_failure(failed_msg, now_epoch()) {
                push_activity(state, "OUTBOX_RETRY_FAILED", format!("Outbox retry failed, requeued with backoff: {}", err));
            } else {
                push_activity(state, "OUTBOX_DROPPED", format!("Outbox message dropped after max attempts: {}", err));
            }
        }
    }
    state.outbox.lock().await.len()
}

#[tauri::command]
async fn retry_outbox(state: State<'_, AppState>) -> Result<usize, String> {
    Ok(retry_outbox_inner(&state).await)
}

/// Settings live in the SQLCipher key_store (protocol="settings",
/// account="desktop") so no extra table is needed. Values are small strings.
fn persist_setting(state: &AppState, key: &str, value: &str) {
    let db_guard = state.db.lock().unwrap();
    let Some(db) = db_guard.as_ref() else { return };
    if let Err(e) = db.save_key_material("settings", "desktop", key, value.as_bytes()) {
        push_activity(state, "DB_PERSIST_ERROR", format!("Failed to persist setting {}: {}", key, e));
    }
}

/// Serializes all federated channels (members, event history, bridge state)
/// into the SQLCipher key_store so groups survive restarts.
async fn persist_federation_snapshot(state: &AppState) {
    let channels: Vec<omnicore_engine::federation::FederatedChannel> = state.federation.lock().await.list_channels().into_iter().cloned().collect();
    match serde_json::to_vec(&channels) {
        Ok(bytes) => {
            let db_guard = state.db.lock().unwrap();
            if let Some(db) = db_guard.as_ref() {
                if let Err(e) = db.save_key_material("settings", "desktop", "federation_channels", &bytes) {
                    push_activity(state, "DB_PERSIST_ERROR", format!("Failed to persist federation snapshot: {}", e));
                }
            }
        }
        Err(e) => push_activity(state, "DB_PERSIST_ERROR", format!("Failed to serialize federation snapshot: {}", e)),
    }
}

fn load_setting(db: &omnicore_engine::db::Database, key: &str) -> Option<String> {
    db.get_key_material("settings", "desktop", key).ok().flatten().and_then(|b| String::from_utf8(b).ok())
}

/// Persists one outgoing message. DB failures are logged to Activity
/// (DB_PERSIST_ERROR) — visible in the UI, never silently dropped.
fn persist_outgoing(state: &AppState, recipient_name: &str, used_protocol: &str, content: &str, status_label: &str) {
    // Lock order is contacts -> db everywhere (see add_contact); resolve the
    // contact id first so the two locks are never held in opposite order.
    let contact_id = state.contacts.lock().unwrap().iter().find(|c| c.name == recipient_name).map(|c| c.id);
    let db_guard = state.db.lock().unwrap();
    let Some(db) = db_guard.as_ref() else { return };
    let Some(contact_id) = contact_id else {
        push_activity(state, "DB_PERSIST_ERROR", format!("No contact '{}' to persist message against", recipient_name));
        return;
    };
    let protocol = omnicore_engine::models::ProtocolKind::from_str_name(used_protocol).unwrap_or(omnicore_engine::models::ProtocolKind::Signal);
    let result = (|| -> Result<i64, String> {
        let thread_id = db.get_or_create_direct_thread(contact_id, recipient_name).map_err(|e| e.to_string())?;
        let msg_id = db.record_message_with_thread(contact_id, thread_id, protocol, "You", recipient_name, content, true).map_err(|e| e.to_string())?;
        let delivery = if status_label == "Delivered" {
            omnicore_engine::models::DeliveryState::Delivered
        } else if let Some(reason) = status_label.strip_prefix("failed: ") {
            omnicore_engine::models::DeliveryState::Failed(reason.to_string())
        } else {
            omnicore_engine::models::DeliveryState::Sent
        };
        db.update_delivery_state(msg_id, &delivery).map_err(|e| e.to_string())?;
        Ok(msg_id)
    })();
    match result {
        Ok(id) => push_activity(state, "DB_PERSIST", format!("Message #{} persisted to SQLCipher for {}", id, recipient_name)),
        Err(e) => push_activity(state, "DB_PERSIST_ERROR", format!("Failed to persist message for {}: {}", recipient_name, e)),
    }
}

/// Maximum attachment size accepted through the IPC file picker. The bytes
/// cross the Tauri boundary as a JSON number array, so this stays modest;
/// larger files need a streaming/path-based transfer (future work).
pub const MAX_ATTACHMENT_BYTES: usize = 2_097_152; // 2 MiB

/// Records a file attachment for a conversation. The bytes are hashed
/// (SHA-256) and, when the DB is open, a real message row + attachments
/// row are written to SQLCipher so the attachment survives restarts and
/// shows in history. Bridges are text transports, so the conversation
/// carries an attachment label message; the file metadata and hash are
/// the durable record. Validation fails closed (empty/oversize/unknown
/// recipient are errors, never silent drops).
fn attach_file_inner(state: &AppState, recipient_name: &str, file_name: &str, mime_type: &str, data: Vec<u8>) -> Result<AttachmentInfo, String> {
    if file_name.trim().is_empty() {
        return Err("Attachment file name is empty".to_string());
    }
    if data.is_empty() {
        return Err("Attachment file is empty".to_string());
    }
    if data.len() > MAX_ATTACHMENT_BYTES {
        return Err(format!("Attachment exceeds {} byte limit", MAX_ATTACHMENT_BYTES));
    }
    let contact = state.contacts.lock().unwrap().iter().find(|c| c.name == recipient_name).cloned();
    let contact = contact.ok_or_else(|| format!("Unknown recipient '{}'", recipient_name))?;
    let sha256_hash = omnicore_engine::backup::sha256_hex(&data);
    let mime = if mime_type.trim().is_empty() { "application/octet-stream" } else { mime_type.trim() };
    let label = format!("[Attachment] {} ({} bytes, sha256 {}…)", file_name, data.len(), &sha256_hash[..12.min(sha256_hash.len())]);
    // Persist message + attachment rows when the DB is open.
    let (mut attachment_id, mut message_id) = (0i64, 0i64);
    {
        let db_guard = state.db.lock().unwrap();
        if let Some(db) = db_guard.as_ref() {
            let protocol = omnicore_engine::models::ProtocolKind::from_str_name(&contact.primary_protocol).unwrap_or(omnicore_engine::models::ProtocolKind::Signal);
            let result = (|| -> Result<(i64, i64), String> {
                let thread_id = db.get_or_create_direct_thread(contact.id, recipient_name).map_err(|e| e.to_string())?;
                let mid = db.record_message_with_thread(contact.id, thread_id, protocol, "You", recipient_name, &label, true).map_err(|e| e.to_string())?;
                let aid = db.insert_attachment(mid, file_name, mime, data.len() as i64, &format!("sqlcipher://attachments/{}", sha256_hash), &sha256_hash).map_err(|e| e.to_string())?;
                Ok((aid, mid))
            })();
            match result {
                Ok((aid, mid)) => { attachment_id = aid; message_id = mid; }
                Err(e) => return Err(format!("Failed to persist attachment: {}", e)),
            }
        }
    }
    let info = AttachmentInfo {
        id: attachment_id, message_id, recipient: recipient_name.to_string(),
        file_name: file_name.to_string(), mime_type: mime.to_string(),
        file_size_bytes: data.len() as i64, sha256_hash,
    };
    state.attachments.lock().unwrap().insert(0, info.clone());
    {
        let mut messages = state.messages.lock().unwrap();
        let next_id = format!("msg_{}", messages.len() + 1);
        messages.push(MessageItem {
            id: next_id, sender: "You".to_string(), recipient: recipient_name.to_string(),
            content: label, protocol: contact.primary_protocol.clone(), timestamp: "Now".to_string(),
            is_outgoing: true, status: "dispatched".to_string(), reactions: vec![],
            reply_to_message_id: None, quoted_preview: None, expires_at: None,
        });
    }
    push_activity(state, "ATTACHMENT_RECORDED", format!("Attachment {} ({} bytes) recorded for {}", file_name, data.len(), recipient_name));
    Ok(info)
}

#[tauri::command]
fn attach_file(state: State<'_, AppState>, recipient_name: String, file_name: String, mime_type: String, data: Vec<u8>) -> Result<AttachmentInfo, String> {
    attach_file_inner(&state, &recipient_name, &file_name, &mime_type, data)
}

#[tauri::command]
fn get_attachments(state: State<'_, AppState>) -> Vec<AttachmentInfo> {
    state.attachments.lock().unwrap().clone()
}

/// One LAN discovery scan: broadcast our beacon on the discovery port and
/// listen briefly for peer beacons, caching valid peers in PeerDiscovery.
/// Beacons are unauthenticated LAN announcements (like mDNS), so results
/// are "heard on the local network", not verified identities — pairing
/// still goes through signed identity cards. Our own beacon and malformed
/// packets are ignored. Returns every cached peer (scan + earlier scans).
fn discover_lan_peers_inner(state: &AppState) -> Result<Vec<DiscoveredPeerInfo>, String> {
    let (port, beacon_bytes) = {
        let discovery = state.discovery.lock().unwrap();
        let beacon = discovery.create_beacon(18765, vec!["Signal".to_string(), "Matrix".to_string(), "Simplex".to_string()]);
        (discovery.broadcast_port, beacon.to_bytes().map_err(|e| e.to_string())?)
    };
    let socket = std::net::UdpSocket::bind(("0.0.0.0", port)).map_err(|e| format!("Discovery bind on UDP {} failed: {}", port, e))?;
    socket.set_broadcast(true).map_err(|e| e.to_string())?;
    socket.set_read_timeout(Some(std::time::Duration::from_millis(200))).map_err(|e| e.to_string())?;
    // Announce ourselves; failure to broadcast (e.g. no LAN) must not fail
    // the scan — peers can still be heard via unicast/other broadcasts.
    let _ = socket.send_to(&beacon_bytes, ("255.255.255.255", port));
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(1200);
    let mut buf = [0u8; 4096];
    loop {
        if std::time::Instant::now() >= deadline {
            break;
        }
        match socket.recv_from(&mut buf) {
            Ok((len, addr)) => {
                let mut discovery = state.discovery.lock().unwrap();
                if let Ok(peer) = discovery.parse_peer(&buf[..len], addr) {
                    if peer.unified_id != discovery.unified_id && peer.client_id != discovery.client_id {
                        discovery.cache_peer(peer);
                    }
                }
                // Malformed packets are ignored by design (parse_peer Err).
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock || e.kind() == std::io::ErrorKind::TimedOut => continue,
            Err(e) => return Err(format!("Discovery listen failed: {}", e)),
        }
    }
    let peers = discovered_peer_infos(state);
    push_activity(state, "LAN_DISCOVERY", format!("LAN discovery scan on UDP {} heard {} peer(s)", port, peers.len()));
    Ok(peers)
}

fn discovered_peer_infos(state: &AppState) -> Vec<DiscoveredPeerInfo> {
    let discovery = state.discovery.lock().unwrap();
    let mut peers: Vec<DiscoveredPeerInfo> = discovery.get_cached_peers().into_iter().map(|p| DiscoveredPeerInfo {
        client_id: p.client_id, unified_id: p.unified_id, address: p.socket_addr.to_string(),
        supported_protocols: p.supported_protocols, last_seen: p.last_seen,
    }).collect();
    peers.sort_by(|a, b| a.unified_id.cmp(&b.unified_id));
    peers
}

#[tauri::command]
fn discover_lan_peers(state: State<'_, AppState>) -> Result<Vec<DiscoveredPeerInfo>, String> {
    discover_lan_peers_inner(&state)
}

#[tauri::command]
fn get_discovered_peers(state: State<'_, AppState>) -> Vec<DiscoveredPeerInfo> {
    discovered_peer_infos(&state)
}

#[tauri::command]
async fn init_engine(app: AppHandle, state: State<'_, AppState>) -> Result<String, String> {
    let _bridge = omnicore_engine::bridges::matrix::MatrixBridge::new();
    // Open the SQLCipher DB (app data dir, overridable for tests/dev) and
    // restore or seed contacts/messages. Failure is surfaced, not hidden:
    // the app keeps running in-memory and Activity shows DB_PERSIST_ERROR.
    {
        let db_path = std::env::var("OMNICORE_DB_PATH").map(std::path::PathBuf::from).unwrap_or_else(|_| {
            let base = app.path().app_data_dir().unwrap_or_else(|_| std::env::temp_dir().join("omnicore"));
            let _ = std::fs::create_dir_all(&base);
            base.join("omnicore.db")
        });
        if let Some(parent) = db_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let using_default_key = std::env::var("OMNICORE_DB_KEY").is_err();
        let db_key = std::env::var("OMNICORE_DB_KEY").unwrap_or_else(|_| "omnicore-local-dev-key".to_string());
        match init_database_at(&state, &db_path, &db_key) {
            Ok(summary) => {
                push_activity(&state, "DB_READY", format!("{} at {}", summary, db_path.display()));
                if using_default_key {
                    push_activity(&state, "DB_KEY_WARNING", "Using default dev DB key; set OMNICORE_DB_KEY for a real passphrase".to_string());
                }
            }
            Err(e) => push_activity(&state, "DB_PERSIST_ERROR", e),
        }
        // Hand the shared ledger to the daemon so mobile/CLI clients can
        // read the same payment rows through GetPayments / CreatePaymentRequest.
        state.daemon.write().await.set_ledger(state.db.clone());
        // Attach the host's real identity so GetIdentity answers with the
        // persisted fingerprint instead of a demo card (mobile Settings
        // renders "not connected" only when this was never called).
        if let Ok(card) = local_identity_card(&state) {
            state.daemon.write().await.set_identity(card);
        }
    }
    // Apply any federation snapshot restored from the DB.
    let pending_federation = { state.pending_federation.lock().unwrap().take() };
    if let Some(channels) = pending_federation {
        let count = channels.len();
        let mut mgr = state.federation.lock().await;
        for ch in channels {
            mgr.insert_channel(ch);
        }
        drop(mgr);
        push_activity(&state, "FEDERATION_RESTORED", format!("Restored {} federated channel(s) from SQLCipher", count));
    }
    // Start the in-process daemon and register this UI as a client session,
    // so sends can broadcast events to subscribed sessions (see send_message).
    // Build the message router first (all 8 bridges, candidates initialized)
    // so daemon SendMessage RPCs from socket clients go through the real
    // MultipathRouter. The bridges themselves have no live transports yet
    // (v1.20.2), so routed sends fail honestly instead of being reported
    // as delivered.
    let all_protocols = [
        omnicore_engine::models::ProtocolKind::Signal,
        omnicore_engine::models::ProtocolKind::Matrix,
        omnicore_engine::models::ProtocolKind::Discord,
        omnicore_engine::models::ProtocolKind::Simplex,
        omnicore_engine::models::ProtocolKind::Tox,
        omnicore_engine::models::ProtocolKind::IMessage,
        omnicore_engine::models::ProtocolKind::Sms,
        omnicore_engine::models::ProtocolKind::Nostr,
    ];
    let router = build_router(&state, &all_protocols).await;
    let mut daemon = state.daemon.write().await;
    if !daemon.is_running {
        let _ = daemon.start().await;
    }
    let router_arc = std::sync::Arc::new(router);
    *state.router.write().await = Some(router_arc.clone());
    daemon.set_router(router_arc);
    // Attach the payment manager too: without it, GetWalletStatus /
    // SendPayment / CheckPaymentConfirmations RPCs would 503 for mobile
    // clients — found live by scripts/daemon-smoke.mjs in the v1.20.7
    // audit (the ledger was shared but the wallets were not).
    let (payments_mgr, _) = build_payment_manager()?;
    daemon.set_payments(std::sync::Arc::new(payments_mgr));
    daemon.register_session(DESKTOP_SESSION_ID, "desktop_ui", now_epoch()).await;
    let server_clone = daemon.clone();
    drop(daemon);
    // Start the real TCP/WebSocket listener once so mobile/CLI clients can
    // connect at ws://127.0.0.1:18765. The clone shares session/sender maps
    // with the in-process daemon, so broadcasts reach socket clients too.
    let should_start = {
        let mut started = state.daemon_listener_started.lock().unwrap();
        let should = !*started;
        *started = true;
        should
    };
    if should_start {
        match tokio::net::TcpListener::bind("127.0.0.1:18765").await {
            Ok(listener) => {
                tokio::spawn(async move {
                    let _ = omnicore_engine::server::WebSocketServer::run_tcp_listener(std::sync::Arc::new(server_clone), listener).await;
                });
                push_activity(&state, "DAEMON_LISTENER", "WebSocket listener started on ws://127.0.0.1:18765".to_string());
            }
            Err(e) => {
                push_activity(&state, "DAEMON_LISTENER_ERROR", format!("Could not bind ws://127.0.0.1:18765 ({}); in-process session still active", e));
            }
        }
    }
    Ok("Engine, SQLCipher cryptographic storage, protocol bridges, and daemon session active.".to_string())
}

#[tauri::command]
async fn get_daemon_status(state: State<'_, AppState>) -> Result<DaemonStatus, String> {
    let daemon = state.daemon.read().await;
    Ok(DaemonStatus {
        url: daemon.url(),
        running: daemon.is_running,
        sessions: daemon.session_count().await,
        subscribed_channel: daemon.subscribed_channel(DESKTOP_SESSION_ID).await.flatten(),
    })
}

/// Subscribes the desktop session to a channel via the daemon's real
/// JSON-RPC path (DaemonRequest::SubscribeEvents), not a local shortcut.
#[tauri::command]
async fn subscribe_daemon_events(state: State<'_, AppState>, channel_id: Option<String>) -> Result<String, String> {
    let req = serde_json::to_string(&omnicore_engine::server::DaemonRequest::SubscribeEvents { channel_id: channel_id.clone() })
        .map_err(|e| e.to_string())?;
    let daemon = state.daemon.read().await;
    let res = daemon.handle_raw_request(DESKTOP_SESSION_ID, &req).await.map_err(|e| e.to_string())?;
    push_activity(&state, "DAEMON_SUBSCRIBE", format!(
        "Desktop session subscribed to channel {}",
        // Match server.rs: avoid Option Debug leak ("Some(\"x\")") in activity text.
        channel_id.as_deref().unwrap_or("all channels (global events)")
    ));
    Ok(res)
}

#[tauri::command]
fn get_system_metrics(state: State<'_, AppState>) -> SystemMetrics {
    let bridges = state.bridges.lock().unwrap();
    let active_count = bridges.iter().filter(|b| b.connected).count();
    let running = *state.server_running.lock().unwrap();
    let elapsed = state.start_time.elapsed().as_secs();

    SystemMetrics {
        version: env!("CARGO_PKG_VERSION").to_string(),
        active_bridges: active_count,
        queued_messages: state.outbox.try_lock().map(|q| q.len()).unwrap_or(0),
        encryption: "SQLCipher (AES-256-GCM)".to_string(),
        uptime_secs: elapsed,
        server_running: running,
    }
}

#[tauri::command]
fn get_contacts(state: State<'_, AppState>) -> Vec<ContactInfo> {
    state.contacts.lock().unwrap().clone()
}

#[tauri::command]
fn add_contact(
    state: State<'_, AppState>,
    name: String,
    primary_protocol: String,
    fallback_protocol: String,
    mapped_protocols: Vec<String>,
) -> ContactInfo {
    let mut contacts = state.contacts.lock().unwrap();
    let provisional_id = (contacts.len() + 1) as i64;
    // Persist first when the DB is open so the contact adopts its DB row id.
    let new_id = {
        let db_guard = state.db.lock().unwrap();
        if let Some(db) = db_guard.as_ref() {
            let primary = omnicore_engine::models::ProtocolKind::from_str_name(&primary_protocol).unwrap_or(omnicore_engine::models::ProtocolKind::Signal);
            let fallbacks: Vec<omnicore_engine::models::ProtocolKind> = mapped_protocols.iter().filter_map(|p| omnicore_engine::models::ProtocolKind::from_str_name(p)).filter(|p| *p != primary).collect();
            match db.insert_contact(&name, &format!("contact_unified_{}", provisional_id), primary, &fallbacks) {
                Ok(row_id) => row_id,
                Err(e) => {
                    push_activity(&state, "DB_PERSIST_ERROR", format!("Failed to persist contact {}: {}", name, e));
                    provisional_id
                }
            }
        } else {
            provisional_id
        }
    };
    let initials = contact_initials(&name);

    let new_contact = ContactInfo {
        id: new_id,
        name: name.clone(),
        unified_id: format!("contact_unified_{}", new_id),
        primary_protocol,
        fallback_protocol,
        avatar_initials: if initials.is_empty() { "U".to_string() } else { initials },
        status: "Online".to_string(),
        mapped_protocols,
    };

    contacts.push(new_contact.clone());
    new_contact
}

#[tauri::command]
fn get_messages(state: State<'_, AppState>) -> Vec<MessageItem> {
    state.messages.lock().unwrap().clone()
}

/// Toggles an emoji reaction on a message (parity tier — every reference
/// messenger has reactions). Persisted for `db_*` messages via the engine's
/// SQLCipher store so reactions survive restarts; demo messages (`msg_*`)
/// keep their reactions session-only, same as their content. Second call
/// with the same emoji removes the reaction.
#[tauri::command]
fn react_to_message(state: State<'_, AppState>, message_id: String, emoji: String) -> Result<Vec<ReactionItem>, String> {
    let emoji = emoji.trim().to_string();
    if emoji.is_empty() {
        return Err("Reaction emoji must not be empty".to_string());
    }
    let author = "local_user".to_string();

    // Persisted messages: toggle in the engine store first (single source of
    // truth), then mirror the resulting list into the in-memory UI state.
    if let Some(db_id) = message_id.strip_prefix("db_").and_then(|s| s.parse::<i64>().ok()) {
        let reactions = {
            let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
            let db = db_guard.as_ref().ok_or("Database not open")?;
            db.toggle_reaction(db_id, &emoji, &author).map_err(|e| e.to_string())?;
            db.get_reactions(db_id).map_err(|e| e.to_string())?
        };
        let items: Vec<ReactionItem> = reactions
            .into_iter()
            .map(|r| ReactionItem { emoji: r.emoji, author: r.author })
            .collect();
        let mut msgs = state.messages.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(m) = msgs.iter_mut().find(|m| m.id == message_id) {
            m.reactions = items.clone();
        }
        return Ok(items);
    }

    // Demo messages: toggle in session memory only.
    let mut msgs = state.messages.lock().unwrap_or_else(|e| e.into_inner());
    let m = msgs.iter_mut().find(|m| m.id == message_id).ok_or_else(|| format!("Unknown message '{message_id}'"))?;
    if let Some(pos) = m.reactions.iter().position(|r| r.emoji == emoji && r.author == author) {
        m.reactions.remove(pos);
    } else {
        m.reactions.push(ReactionItem { emoji, author });
    }
    Ok(m.reactions.clone())
}

/// Announces (or clears) "local user is typing" in a conversation — the
/// desktop end of the parity-tier typing indicator. The marker lands in
/// the same ephemeral map the daemon RPCs use (3s TTL, never persisted),
/// so a mobile client's GetTyping sees it immediately. Returns the TTL-
/// pruned list of who is typing so the UI can render its own bubble state
/// without a second round trip.
#[tauri::command]
async fn send_typing(state: State<'_, AppState>, conversation_id: String, is_typing: bool) -> Result<Vec<String>, String> {
    // Two reads are deliberate: the write arm updates the map, the read arm
    // returns the PRUNED typers list (includes other users' live markers,
    // so the bubble shows more than just the local user).
    let resp = {
        let daemon = state.daemon.read().await;
        daemon.send_typing_response(&conversation_id, "local_user", is_typing).await
    };
    if let omnicore_engine::server::DaemonResponse::Error { reason, .. } = resp {
        return Err(reason);
    }
    let daemon = state.daemon.read().await;
    match daemon.get_typing_response(&conversation_id).await {
        omnicore_engine::server::DaemonResponse::Ok { details, .. } => Ok(extract_typers(details)),
        omnicore_engine::server::DaemonResponse::Error { reason, .. } => Err(reason),
        _ => Ok(Vec::new()),
    }
}

/// TTL-pruned who-is-typing list for one conversation (empty vec when
/// nobody is). Extracted so both typing commands share one parser.
#[tauri::command]
async fn get_typing(state: State<'_, AppState>, conversation_id: String) -> Result<Vec<String>, String> {
    let daemon = state.daemon.read().await;
    match daemon.get_typing_response(&conversation_id).await {
        omnicore_engine::server::DaemonResponse::Ok { details, .. } => Ok(extract_typers(details)),
        omnicore_engine::server::DaemonResponse::Error { reason, .. } => Err(reason),
        _ => Ok(Vec::new()),
    }
}

/// Pulls `details.typers` (a JSON array of author names) into a Vec.
/// Missing/malformed details degrade to "nobody typing" — never a crash.
fn extract_typers(details: Option<serde_json::Value>) -> Vec<String> {
    details
        .and_then(|d| d.get("typers").cloned())
        .and_then(|v| serde_json::from_value::<Vec<String>>(v).ok())
        .unwrap_or_default()
}

/// Links a persisted message as a reply (threads §2.4–2.5). Demo `msg_*`
/// ids link in session memory only; `db_*` ids persist via the engine store
/// with a quoted preview captured at reply time.
#[tauri::command]
fn set_message_reply(state: State<'_, AppState>, message_id: String, reply_to: i64) -> Result<MessageItem, String> {
    if let Some(db_id) = message_id.strip_prefix("db_").and_then(|s| s.parse::<i64>().ok()) {
        let updated = {
            let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
            let db = db_guard.as_ref().ok_or("Database not open")?;
            db.set_message_reply(db_id, reply_to).map_err(|e| e.to_string())?;
            db.get_conversation_history(0, 0).map(|_| ()).map_err(|e| e.to_string())?;
            // Re-read the single row via history scan is O(n); instead fetch
            // replies to the parent and pick ours for the quoted preview.
            let replies = db.get_thread_replies(reply_to).map_err(|e| e.to_string())?;
            replies.into_iter().find(|m| m.id == db_id).ok_or("Reply link lost on read-back")?
        };
        let mut msgs = state.messages.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(m) = msgs.iter_mut().find(|m| m.id == message_id) {
            m.reply_to_message_id = updated.reply_to_message_id;
            m.quoted_preview = updated.quoted_preview.clone();
            m.expires_at = updated.expires_at;
            return Ok(m.clone());
        }
        return Err(format!("Unknown message '{message_id}'"));
    }
    let mut msgs = state.messages.lock().unwrap_or_else(|e| e.into_inner());
    let parent_preview = msgs.iter().find(|m| {
        m.id.strip_prefix("db_").and_then(|s| s.parse::<i64>().ok()) == Some(reply_to)
            || m.id == format!("db_{reply_to}")
    }).map(|m| m.content.chars().take(140).collect::<String>());
    let m = msgs.iter_mut().find(|m| m.id == message_id).ok_or_else(|| format!("Unknown message '{message_id}'"))?;
    m.reply_to_message_id = Some(reply_to);
    m.quoted_preview = parent_preview.or_else(|| Some(format!("message {reply_to}")));
    Ok(m.clone())
}

/// Direct replies to one message (thread pane), oldest first.
#[tauri::command]
fn get_replies(state: State<'_, AppState>, message_id: i64) -> Result<Vec<MessageItem>, String> {
    let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
    let Some(db) = db_guard.as_ref() else { return Ok(Vec::new()); };
    let rows = db.get_thread_replies(message_id).map_err(|e| e.to_string())?;
    Ok(rows.into_iter().map(|m| MessageItem {
        id: format!("db_{}", m.id),
        sender: m.sender, recipient: m.recipient, content: m.content,
        protocol: m.protocol.as_str().to_string(),
        timestamp: format_epoch_utc(m.timestamp),
        is_outgoing: m.is_outgoing, status: m.state.as_str().to_string(),
        reactions: m.reactions.into_iter().map(|r| ReactionItem { emoji: r.emoji, author: r.author }).collect(),
        reply_to_message_id: m.reply_to_message_id,
        quoted_preview: m.quoted_preview,
        expires_at: m.expires_at,
    }).collect())
}

/// Pin or unpin a thread (fast-access grid §2.6). Returns grid order.
#[tauri::command]
fn set_thread_pin(state: State<'_, AppState>, thread_id: i64, pinned: bool) -> Result<Vec<ThreadPinInfo>, String> {
    if let Some(db) = state.db.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        db.set_thread_pin(thread_id, pinned).map_err(|e| e.to_string())?;
        let pins = db.list_pinned_threads().map_err(|e| e.to_string())?;
        return Ok(pins.into_iter().map(|p| ThreadPinInfo { thread_id: p.thread_id, pinned_at: p.pinned_at }).collect());
    }
    Ok(Vec::new())
}

#[tauri::command]
fn get_pinned_threads(state: State<'_, AppState>) -> Result<Vec<ThreadPinInfo>, String> {
    if let Some(db) = state.db.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        let pins = db.list_pinned_threads().map_err(|e| e.to_string())?;
        return Ok(pins.into_iter().map(|p| ThreadPinInfo { thread_id: p.thread_id, pinned_at: p.pinned_at }).collect());
    }
    Ok(Vec::new())
}

/// Arm (secs > 0) or clear a thread's disappearing-message timer (§2.3).
/// Returns the pruned count so the UI can report what vanished.
#[tauri::command]
fn set_thread_ttl(state: State<'_, AppState>, thread_id: i64, disappear_after_secs: Option<i64>) -> Result<usize, String> {
    if let Some(db) = state.db.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        db.set_thread_ttl(thread_id, disappear_after_secs).map_err(|e| e.to_string())?;
        let pruned = db.prune_expired_messages().map_err(|e| e.to_string())?;
        // Refresh the in-memory cache so expired rows vanish immediately.
        let mut messages = state.messages.lock().unwrap_or_else(|e| e.into_inner());
        let now_s = now_epoch_secs();
        messages.retain(|m| m.expires_at.map(|e| e > now_s).unwrap_or(true));
        return Ok(pruned);
    }
    Ok(0)
}

/// Post a 24h-by-default story (§2.1/§2.3). Returns the new row id.
#[tauri::command]
fn create_story(state: State<'_, AppState>, author: String, content: String, mime: Option<String>, ttl_secs: Option<i64>) -> Result<StoryInfo, String> {
    let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
    let Some(db) = db_guard.as_ref() else { return Err("Database not open".to_string()); };
    let id = db.create_story(&author, &content, mime.as_deref(), ttl_secs).map_err(|e| e.to_string())?;
    let rows = db.list_active_stories().map_err(|e| e.to_string())?;
    let s = rows.into_iter().find(|s| s.id == id).ok_or("Story lost on read-back")?;
    Ok(StoryInfo { id: s.id, author: s.author, content: s.content, mime: s.mime, created_at: s.created_at, expires_at: s.expires_at })
}

#[tauri::command]
fn get_stories(state: State<'_, AppState>) -> Result<Vec<StoryInfo>, String> {
    if let Some(db) = state.db.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        let rows = db.list_active_stories().map_err(|e| e.to_string())?;
        return Ok(rows.into_iter().map(|s| StoryInfo { id: s.id, author: s.author, content: s.content, mime: s.mime, created_at: s.created_at, expires_at: s.expires_at }).collect());
    }
    Ok(Vec::new())
}

fn now_epoch_secs() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Builds a BridgeRegistry with all 8 engine bridges and initializes the
/// candidate bridges. Production bridges are honest transports: as of
/// v1.20.2 none of them has a live network implementation, so
/// initialization fails for the skeleton bridges (Signal without
/// signald, SimpleX, Tox, SMS, iMessage, Nostr) and sends fail for all
/// of them — the router will report failure / queue to the outbox
/// instead of claiming a delivery that never happened. Mock transports
/// (`new_mock`) exist only in tests.
async fn build_router(_state: &AppState, candidates: &[omnicore_engine::models::ProtocolKind]) -> omnicore_engine::router::MultipathRouter {
    use omnicore_engine::bridges::*;
    use omnicore_engine::models::ProtocolKind as P;
    let mut registry = omnicore_engine::router::BridgeRegistry::new();
    registry.register(P::Signal, Box::new(signal::SignalBridge::new()));
    registry.register(P::Matrix, Box::new(matrix::MatrixBridge::new()));
    registry.register(P::Discord, Box::new(discord::DiscordBridge::new()));
    registry.register(P::Simplex, Box::new(simplex::SimplexBridge::new()));
    registry.register(P::Tox, Box::new(tox::ToxBridge::new()));
    registry.register(P::IMessage, Box::new(imessage::IMessageBridge::new()));
    registry.register(P::Sms, Box::new(sms::SmsBridge::new()));
    registry.register(P::Nostr, Box::new(nostr::NostrBridge::new()));
    // Only initialize bridges this send may use; initialization is per-bridge
    // setup (client build, modem ready, relay pool) and candidate bridges are
    // the primary + distinct fallback.
    for &kind in candidates {
        if let Some(bridge_ref) = registry.get(kind) {
            let mut bridge = bridge_ref.write().await;
            let _ = bridge.initialize().await;
        }
    }
    omnicore_engine::router::MultipathRouter::new(std::sync::Arc::new(tokio::sync::RwLock::new(registry)))
}

fn now_epoch() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs()
}

/// Executes the dashboard's selected routing profile against the real
/// MultipathRouter. Returns (delivered_protocol, delivery_state_label).
/// Each profile id from get_routing_profiles maps to exactly one engine
/// strategy; unknown ids fall back to the optimal cascade.
async fn execute_routing_profile(
    state: &AppState,
    profile: &str,
    recipient: &str,
    content: &str,
    primary_name: &str,
    fallback_name: &str,
) -> Result<(String, String), String> {
    use omnicore_engine::dispatcher::MessagePayload;
    use omnicore_engine::models::{DeliveryState, ProtocolKind};
    use omnicore_engine::router::*;
    let primary = ProtocolKind::from_str_name(primary_name).ok_or_else(|| format!("Unknown protocol '{}'", primary_name))?;
    let fallback = ProtocolKind::from_str_name(fallback_name).ok_or_else(|| format!("Unknown protocol '{}'", fallback_name))?;
    let fallbacks: Vec<ProtocolKind> = if fallback == primary { vec![] } else { vec![fallback] };
    let mut candidates = vec![primary];
    candidates.extend(fallbacks.iter().copied());
    // Reuse the router stored at engine init so circuit/latency metrics
    // accumulate across sends; build a fresh one only before init (tests).
    let router = match state.router.read().await.clone() {
        Some(stored) => stored,
        None => std::sync::Arc::new(build_router(state, &candidates).await),
    };
    let payload = MessagePayload { recipient_id: recipient.to_string(), content: content.to_string(), fallback_protocol: fallback_name.to_string() };
    let now = now_epoch();
    let outcome: Result<(ProtocolKind, DeliveryState), anyhow::Error> = match profile {
        "hedged_racing" => router.route_hedged_racing(&payload, primary, &fallbacks, HedgedRoutingPolicy::default(), now).await,
        "adaptive_retry" => router.route_with_adaptive_fallback_retry(&payload, primary, &fallbacks, 3, now).await,
        "confirmed_receipt" => {
            let nonce = format!("nonce-{}-{}", recipient, now);
            let mut tracker = state.receipt_tracker.lock().await;
            // The receipt generator stands in for the remote peer's ack. It is
            // signed with the real local Ed25519 identity key so the receipt is
            // tamper-evident; in production the signature carries the remote
            // recipient's key and callers verify it pinned to their identity
            // card fingerprint (DeliveryReceipt::verify_signature_for).
            let receipt_signer = local_identity_keypair(state);
            router.route_with_confirmed_receipt(&payload, &nonce, primary, &fallbacks, &mut tracker, move |proto, n, recip, ts| Some(DeliveryReceipt::generate(&receipt_signer, n, recip, proto, ts)), now).await.map(|(p, s, _receipt)| (p, s))
        }
        "exact_once" => {
            let mut ledger = state.dedup_ledger.lock().await;
            router.route_with_exact_once_deduplication(&payload, primary, &fallbacks, &mut ledger, now).await
        }
        "canary_guard" => {
            // Canary echo is simulated from the dashboard's bridge-connected
            // state: disconnected bridges do not echo, so the detector
            // cascades away from them. (No live echo channel exists yet.)
            let connected: Vec<String> = state.bridges.lock().unwrap().iter().filter(|b| b.connected).map(|b| b.protocol.to_ascii_lowercase()).collect();
            let mut detector = state.canary_detector.lock().await;
            router.route_with_canary_drop_detection(&payload, primary, &fallbacks, &mut detector, |proto, _nonce| connected.iter().any(|c| c == &proto.as_str().to_ascii_lowercase()), now).await
        }
        "percentile_bounded" => {
            let mut estimator = state.latency_estimator.lock().await;
            router.route_with_percentile_bounded_cascade(&payload, primary, &fallbacks, &mut estimator, now).await
        }
        "bandwidth_throttled" => {
            let mut shaper = state.bandwidth_shaper.lock().await;
            router.route_with_bandwidth_throttled_cascade(&payload, primary, &fallbacks, &mut shaper, now).await
        }
        "cost_qos" => router.route_with_cost_and_qos_optimization(&payload, primary, &fallbacks, QosRoutingPreference::CostSaving, now).await,
        "penalty_weighted" => router.route_with_penalty_weighted_cascade(&payload, primary, &fallbacks, now).await,
        _ => router.route_with_optimal_cascade(&payload, primary, &fallbacks, now).await,
    };
    outcome.map(|(used, delivery)| (used.as_str().to_string(), delivery.as_str().to_string())).map_err(|e| e.to_string())
}

#[tauri::command]
async fn send_message(
    state: State<'_, AppState>,
    recipient: String,
    content: String,
    protocol: String,
    fallback_protocol: String,
) -> Result<MessageItem, String> {
    if content.trim().is_empty() {
        return Err("Message content cannot be empty".to_string());
    }
    let profile = state.routing_profile.lock().unwrap().clone();
    // Execute the selected profile for real; failures are surfaced in the
    // message status and Activity instead of being silently swallowed.
    let (used_protocol, status) = match execute_routing_profile(&state, &profile, &recipient, &content, &protocol, &fallback_protocol).await {
        Ok((used, delivery)) => {
            push_activity(&state, "DISPATCH_OK", format!("Message to {} delivered on {} via profile {} ({})", recipient, used, profile, delivery));
            let trust = record_delivery_trust(&state, &recipient);
            push_activity(&state, "TRUST_UPDATED", format!("{} trust: {} (score {}, {} deliveries)", recipient, trust.tier, trust.score, trust.successful_deliveries));
            (used, delivery)
        }
        Err(e) => {
            push_activity(&state, "ROUTE_FAILED", format!("Message to {} failed via profile {}: {}", recipient, profile, e));
            queue_failed_outgoing(&state, &recipient, &content, &protocol, &fallback_protocol).await;
            (protocol.clone(), format!("failed: {}", e))
        }
    };
    persist_outgoing(&state, &recipient, &used_protocol, &content, &status);
    let new_item = {
        let mut messages = state.messages.lock().unwrap();
        let item = MessageItem {
            id: format!("msg_{}", messages.len() + 1),
            sender: "You".to_string(),
            recipient: recipient.clone(),
            content: content.clone(),
            protocol: format!("{} via {} (fallback: {})", used_protocol, profile, fallback_protocol),
            timestamp: "Just now".to_string(),
            is_outgoing: true,
            status,
            reactions: vec![],
            reply_to_message_id: None,
            quoted_preview: None,
            expires_at: None,
        };
        messages.push(item.clone());
        item
    };
    // Broadcast a daemon event to subscribed sessions (channel-targeted when
    // this UI session subscribed to a channel, global otherwise).
    {
        let daemon = state.daemon.read().await;
        let channel = daemon.subscribed_channel(DESKTOP_SESSION_ID).await.flatten();
        let delivered = daemon.broadcast_event("message_dispatched", serde_json::json!({"recipient": recipient, "protocol": used_protocol, "profile": profile}), channel.as_deref()).await;
        push_activity(&state, "DAEMON_EVENT", format!("message_dispatched broadcast reached {} subscribed session(s)", delivered));
    }
    Ok(new_item)
}

#[tauri::command]
fn get_bridges(state: State<'_, AppState>) -> Vec<BridgeStatusInfo> {
    state.bridges.lock().unwrap().clone()
}

#[tauri::command]
async fn toggle_bridge(state: State<'_, AppState>, protocol: String) -> Result<BridgeStatusInfo, String> {
    toggle_bridge_inner(&state, &protocol).await
}

/// Real bridge probe: enabling runs the engine bridge's `initialize()`,
/// disabling runs `disconnect()`. Skeleton transports fail honestly, so
/// the deck reports the true transport state instead of a flipped bool.
async fn toggle_bridge_inner(state: &AppState, protocol: &str) -> Result<BridgeStatusInfo, String> {
    let kind = omnicore_engine::models::ProtocolKind::from_str_name(protocol)
        .ok_or_else(|| format!("Unknown protocol '{}'", protocol))?;
    let turning_on = {
        let bridges = state.bridges.lock().unwrap();
        bridges
            .iter()
            .find(|b| b.protocol.eq_ignore_ascii_case(protocol))
            .map(|b| !b.connected)
            .ok_or_else(|| format!("Bridge for protocol '{}' not found", protocol))?
    };
    let outcome: Result<(), String> = {
        let router_guard = state.router.read().await;
        let router = router_guard
            .as_ref()
            .ok_or_else(|| "Message router is not initialized yet".to_string())?;
        let registry = router.registry();
        let bridge_ref = registry
            .read()
            .await
            .get(kind)
            .ok_or_else(|| format!("No engine bridge registered for '{}'", protocol))?;
        let mut bridge = bridge_ref.write().await;
        if turning_on {
            bridge.initialize().await.map_err(|e| e.to_string())
        } else {
            bridge.disconnect().await.map_err(|e| e.to_string())
        }
    };
    let (status, connected) = match (&outcome, turning_on) {
        (Ok(_), true) => ("Connected".to_string(), true),
        (Ok(_), false) => ("Disconnected".to_string(), false),
        (Err(e), _) => (format!("Offline — {}", e), false),
    };
    let updated = {
        let mut bridges = state.bridges.lock().unwrap();
        let b = bridges
            .iter_mut()
            .find(|b| b.protocol.eq_ignore_ascii_case(protocol))
            .ok_or_else(|| format!("Bridge for protocol '{}' not found", protocol))?;
        b.connected = connected;
        b.status = status;
        b.clone()
    };
    persist_setting(state, &format!("bridge_connected:{}", updated.protocol), if updated.connected { "1" } else { "0" });
    match &outcome {
        Ok(_) => push_activity(state, "BRIDGE_TOGGLE", format!("{} bridge {}", updated.protocol, if turning_on { "enabled — engine probe succeeded" } else { "disabled" })),
        Err(e) => push_activity(state, "BRIDGE_PROBE_FAILED", format!("{} bridge enable failed honestly: {}", updated.protocol, e)),
    }
    Ok(updated)
}

#[tauri::command]
fn toggle_servers(state: State<'_, AppState>) -> bool {
    let mut running = state.server_running.lock().unwrap();
    *running = !*running;
    *running
}

fn push_activity(state: &AppState, kind: &str, detail: String) {
    let mut log = state.activity.lock().unwrap();
    let id = format!("evt_{}", log.len() + 1);
    log.insert(0, ActivityEvent { id, kind: kind.to_string(), detail, timestamp: "Just now".to_string() });
    log.truncate(50);
}

/// Full engine capability catalog (router.rs, federation.rs, call.rs, mesh.rs, etc.).
/// Each row names its engine symbol so dashboard coverage is auditable against source.
#[tauri::command]
fn get_capabilities() -> Vec<CapabilityInfo> {
    let rows: &[(&str, &str, &str, &str)] = &[
        ("Routing", "Optimal cascade", "Orders bridges by health/latency, bypasses open circuits, records outcomes.", "MultipathRouter::route_with_optimal_cascade"),
        ("Routing", "Hedged racing", "Races primary + fallback concurrently or after a tail-latency cutoff.", "MultipathRouter::route_hedged_racing"),
        ("Routing", "Adaptive fallback retry", "Multi-pass delivery with half-open circuit recovery between passes.", "MultipathRouter::route_with_adaptive_fallback_retry"),
        ("Routing", "Flapping resilience", "Deprioritizes flapping bridges; exponential cooldown backoff.", "MultipathRouter::route_with_flapping_resilience"),
        ("Routing", "Penalty-weighted cascade", "Scores latency + failure penalties before circuit trip.", "MultipathRouter::route_with_penalty_weighted_cascade"),
        ("Routing", "Unified contact routing", "Translates unified IDs to per-protocol addresses at each hop.", "MultipathRouter::route_unified_message"),
        ("Routing", "Fragmentation / MTU", "Chunks oversized payloads for SMS/Tox-sized transports.", "MultipathRouter::route_with_fragmentation_adaptive_cascade"),
        ("Routing", "Content transcoding", "Sanitizes rich text to plain/GSM-7 when cascading to SMS.", "MultipathRouter::route_with_transcoding_cascade"),
        ("Routing", "Confirmed receipt", "Cryptographic delivery receipts; cascades on ack timeout.", "MultipathRouter::route_with_confirmed_receipt"),
        ("Routing", "Concurrency bounded", "Per-bridge in-flight permits; saturation fallback.", "MultipathRouter::route_with_concurrency_bounded_cascade"),
        ("Routing", "Anomaly damped", "EMA-clamps latency spikes (>4x baseline) to avoid false trips.", "MultipathRouter::route_with_anomaly_damped_cascade"),
        ("Routing", "Exact-once dedup", "120s egress digest ledger prevents duplicate delivery.", "MultipathRouter::route_with_exact_once_deduplication"),
        ("Routing", "Canary drop detection", "Challenge nonces detect silent drops/blackholes pre-timeout.", "MultipathRouter::route_with_canary_drop_detection"),
        ("Routing", "Percentile bounded", "p50/p95 latency envelopes bound dispatch deadlines.", "MultipathRouter::route_with_percentile_bounded_cascade"),
        ("Routing", "Dispersal balancing", "Rotates egress across healthy bridges to avoid bottlenecks.", "MultipathRouter::route_with_dispersal_balancing"),
        ("Routing", "Bandwidth throttled", "Sliding-window byte quotas per transport.", "MultipathRouter::route_with_bandwidth_throttled_cascade"),
        ("Routing", "Cost & QoS optimizer", "Balances money cost, battery drain, and latency.", "MultipathRouter::route_with_cost_and_qos_optimization"),
        ("Routing", "Circuit rehabilitation", "Decays trip counts/backoff on stable transports.", "MultipathRouter::route_with_rehabilitated_circuits"),
        ("Routing", "Active health probing", "Heartbeat probes recover open/half-open circuits.", "MultipathRouter::route_with_active_health_probing"),
        ("Routing", "Starvation prevention", "Promotes never-tried bridges to probe status.", "MultipathRouter::route_with_starvation_prevention"),
        ("Routing", "Integrity + replay guard", "Payload digests + nonce cache block tamper/replay.", "MultipathRouter::route_with_replay_and_integrity_guard"),
        ("Federation", "Group channels + vector clocks", "Causal replication with deterministic conflict resolution.", "FederationManager / VectorClock"),
        ("Federation", "Delivery ledger", "Per-member receipt tracking; selective retry only.", "FederatedDeliveryLedger"),
        ("Federation", "Bridge handover", "Signed migration of a group channel across bridges.", "FederationManager::handover_channel_bridge"),
        ("Federation", "Partition resilience", "Disjoint-path broadcast across network partitions.", "FederationManager::broadcast_event_with_partition_resilience"),
        ("Calls & Media", "Cross-protocol call gateway", "Bridges WebRTC, Matrix VoIP, and Discord voice.", "CrossProtocolCallGateway"),
        ("Calls & Media", "RTP jitter buffer + PLC", "Reorders packets, conceals loss with comfort noise.", "RtpJitterBuffer"),
        ("Calls & Media", "Adaptive bitrate + simulcast", "Opus bitrate and VP8/VP9 layers follow bandwidth.", "BitrateController / VideoSimulcastController"),
        ("Calls & Media", "Encrypted screen sharing", "Chunked, checksummed, encrypted screen pipeline.", "ScreenSharePipeline"),
        ("Calls & Media", "HW encode/decode", "VA-API/VideoToolbox/NVENC + NVDEC/V4L2, SW fallback.", "HardwareVideoEncoder / HardwareVideoDecoder"),
        ("Mesh & Discovery", "Store-and-forward mesh", "Multi-hop BLE/Wi-Fi Direct relay with TTL + dedup.", "MeshRouter / MeshTransportDaemon"),
        ("Mesh & Discovery", "Mesh-to-bridge gateway", "Offline mesh nodes egress via gateway bridges.", "MeshRelayBridgeAdapter"),
        ("Mesh & Discovery", "LAN peer discovery", "UDP beacons, peer cache, multi-hop announcements.", "PeerDiscovery"),
        ("Security", "Double Ratchet + pre-keys", "Forward-secret sessions persisted to SQLCipher key_store.", "RatchetSession / PreKeyBundle"),
        ("Security", "Identity cards + QR pairing", "Exportable signed identity, QR import, handshake verify.", "IdentityCard::to_qr_payload"),
        ("Security", "Zero-knowledge backup", "Client-encrypted chunked backup with manifest.", "ZeroKnowledgeBackup"),
        ("Security", "Tor SOCKS5 + onion", "SOCKS5 circuits and v3 .onion endpoints.", "TorManager / OnionEndpoint"),
        ("Security", "Reputation & anti-spam", "Trust tiers, rate limits, blacklist enforcement.", "ReputationEngine"),
        ("System", "Offline outbox", "Queued dispatch with exponential backoff (5 attempts).", "OutboxManager"),
        ("System", "Hardware telemetry", "Battery/thermal/power; LTE failover + safe shutdown.", "TelemetryCollector / ApplianceConfig"),
        ("System", "WebSocket daemon IPC", "JSON-RPC sessions for desktop, mobile, and CLI clients.", "WebSocketServer (ws://127.0.0.1:18765)"),
        ("System", "SQLCipher storage", "AES-256-GCM, PBKDF2-HMAC-SHA512, threads/attachments/keys.", "Database (SCHEMA.md)"),
    ];
    rows.iter().map(|(area, name, description, engine_symbol)| CapabilityInfo {
        area: area.to_string(), name: name.to_string(), description: description.to_string(),
        engine_symbol: engine_symbol.to_string(), status: "Available in engine".to_string(),
    }).collect()
}

#[tauri::command]
fn get_routing_profiles() -> Vec<RoutingProfileInfo> {
    let rows: &[(&str, &str, &str, bool)] = &[
        ("optimal_cascade", "Optimal cascade (recommended)", "Health + latency ordered cascade; bypasses open circuits.", true),
        ("hedged_racing", "Hedged racing", "Race bridges in parallel for lowest tail latency.", false),
        ("adaptive_retry", "Adaptive fallback retry", "Multi-pass retry with half-open recovery.", false),
        ("confirmed_receipt", "Confirmed receipt", "Wait for signed acks; cascade on timeout.", false),
        ("exact_once", "Exact-once delivery", "Dedup ledger prevents duplicate sends.", false),
        ("canary_guard", "Canary drop detection", "Probe for silent drops before dispatch.", false),
        ("percentile_bounded", "Percentile bounded (p95)", "Deadline bounded by historical p95 latency.", false),
        ("bandwidth_throttled", "Bandwidth throttled", "Respect per-transport byte quotas.", false),
        ("cost_qos", "Cost & QoS optimized", "Cheapest / lowest-drain route that meets QoS.", false),
        ("penalty_weighted", "Penalty weighted", "Avoid degraded bridges before they trip.", false),
    ];
    rows.iter().map(|(id, label, description, recommended)| RoutingProfileInfo {
        id: id.to_string(), label: label.to_string(), description: description.to_string(),
        engine_symbol: format!("MultipathRouter ({})", id), recommended: *recommended,
    }).collect()
}

#[tauri::command]
fn set_routing_profile(state: State<'_, AppState>, profile_id: String) -> String {
    *state.routing_profile.lock().unwrap() = profile_id.clone();
    persist_setting(&state, "routing_profile", &profile_id);
    push_activity(&state, "ROUTING_PROFILE", format!("Active routing profile set to {}", profile_id));
    profile_id
}

#[tauri::command]
fn get_security_status(state: State<'_, AppState>) -> SecurityStatus {
    let card = local_identity_card(&state).expect("identity card construction cannot fail");
    let tor_on = *state.tor_enabled.lock().unwrap();
    let mut tor = omnicore_engine::tor::TorManager::new(omnicore_engine::tor::TorConfig::default());
    let tor_status = if tor_on { let _ = tor.connect_proxy(); format!("{:?}", tor.status()) } else { "Disabled".to_string() };
    SecurityStatus {
        identity_name: card.display_name.clone(), unified_id: card.unified_id.clone(),
        fingerprint: card.fingerprint.formatted_fingerprint.clone(), identity_verified: card.verify_signature(),
        tor_enabled: tor_on, tor_proxy_url: tor.socks5_proxy_url(), tor_status,
        backup_enabled: true, backup_description: "Zero-knowledge encrypted chunks + manifest (ZeroKnowledgeBackup)".to_string(),
        ratchet_description: "Double Ratchet sessions + pre-key bundles in SQLCipher key_store".to_string(),
        encryption: "SQLCipher (AES-256-GCM)".to_string(),
    }
}

#[tauri::command]
fn toggle_tor(state: State<'_, AppState>) -> bool {
    let mut on = state.tor_enabled.lock().unwrap();
    *on = !*on;
    let now = *on;
    drop(on);
    persist_setting(&state, "tor_enabled", if now { "1" } else { "0" });
    push_activity(&state, if now { "TOR_ON" } else { "TOR_OFF" }, format!("Tor SOCKS5 routing {}", if now { "enabled (socks5h://127.0.0.1:9050)" } else { "disabled" }));
    now
}

fn backup_key() -> Vec<u8> {
    std::env::var("OMNICORE_DB_KEY").unwrap_or_else(|_| "omnicore-local-dev-key".to_string()).into_bytes()
}

/// The daemon host's identity keypair, cached for the process lifetime.
///
/// The seed is loaded from the SQLCipher key_store (protocol "identity") so
/// the FINGERPRINT IS STABLE across restarts — a fingerprint that changes on
/// every launch cannot be used for out-of-band verification. First run
/// generates a real Ed25519 seed and persists it; when no DB is open (tests,
/// pre-init commands) an ephemeral keypair is used and callers must treat the
/// fingerprint as session-only.
fn local_identity_keypair(state: &AppState) -> omnicore_engine::identity::IdentityKeypair {
    if let Some(kp) = state.identity_key.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        return kp.clone();
    }
    let kp = {
        let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
        let stored = db_guard
            .as_ref()
            .and_then(|db| db.get_key_material("identity", "local_user", "ed25519_seed").ok().flatten())
            .filter(|b| b.len() == 32);
        match stored {
            Some(bytes) => {
                let mut seed = [0u8; 32];
                seed.copy_from_slice(&bytes);
                omnicore_engine::identity::IdentityKeypair::from_seed(seed)
            }
            None => {
                // First run (or no DB): generate once and persist so the
                // fingerprint survives restarts. getrandom fails closed —
                // we never fall back to fake entropy for identity keys.
                let kp = omnicore_engine::identity::IdentityKeypair::generate()
                    .expect("OS entropy unavailable — cannot generate identity key");
                if let Some(db) = db_guard.as_ref() {
                    let _ = db.save_key_material("identity", "local_user", "ed25519_seed", &kp.seed_bytes());
                }
                kp
            }
        }
    };
    *state.identity_key.lock().unwrap_or_else(|e| e.into_inner()) = Some(kp.clone());
    kp
}

fn local_identity_card(state: &AppState) -> Result<omnicore_engine::identity::IdentityCard, String> {
    use std::collections::HashMap;
    let mut mappings = HashMap::new();
    mappings.insert(omnicore_engine::models::ProtocolKind::Signal, "alice_unified_1".to_string());
    let keypair = local_identity_keypair(state);
    Ok(omnicore_engine::identity::IdentityCard::new("local_user", "Local User", &keypair, mappings))
}

fn create_backup_inner(state: &AppState) -> Result<BackupSummary, String> {
    // Snapshot the UI-visible state (contacts, messages, settings profile).
    let plaintext = serde_json::json!({
        "contacts": state.contacts.lock().unwrap().clone(),
        "messages": state.messages.lock().unwrap().clone(),
        "routing_profile": state.routing_profile.lock().unwrap().clone(),
    });
    let bytes = serde_json::to_vec(&plaintext).map_err(|e| e.to_string())?;
    let backup = omnicore_engine::backup::ZeroKnowledgeBackup::new(omnicore_engine::backup::BackupConfig::default());
    let (manifest, chunks) = backup.create_backup(&bytes, &backup_key()).map_err(|e| e.to_string())?;
    let summary = BackupSummary {
        manifest_id: manifest.manifest_id.clone(),
        total_chunks: manifest.total_chunks,
        total_plaintext_size: manifest.total_plaintext_size,
        cipher_algorithm: manifest.cipher_algorithm.clone(),
        created_at: manifest.created_at,
    };
    *state.last_backup.lock().unwrap() = Some((manifest, chunks));
    push_activity(state, "BACKUP_CREATED", format!("Encrypted backup {} created: {} chunk(s), {} bytes ({})", summary.manifest_id, summary.total_chunks, summary.total_plaintext_size, summary.cipher_algorithm));
    Ok(summary)
}

fn verify_backup_inner(state: &AppState) -> Result<String, String> {
    let stored = state.last_backup.lock().unwrap().clone();
    let (manifest, chunks) = stored.ok_or_else(|| "No backup created yet this session".to_string())?;
    let backup = omnicore_engine::backup::ZeroKnowledgeBackup::new(omnicore_engine::backup::BackupConfig::default());
    let restored = backup.restore_backup(&manifest, &chunks, &backup_key()).map_err(|e| e.to_string())?;
    // Restored bytes must be the JSON snapshot we created.
    let parsed: serde_json::Value = serde_json::from_slice(&restored).map_err(|e| format!("Restored backup is not valid snapshot JSON: {}", e))?;
    let contacts = parsed["contacts"].as_array().map(|a| a.len()).unwrap_or(0);
    Ok(format!("Backup {} verified: {} bytes restored, checksums OK, {} contact(s) in snapshot", manifest.manifest_id, restored.len(), contacts))
}

#[tauri::command]
fn create_backup(state: State<'_, AppState>) -> Result<BackupSummary, String> {
    create_backup_inner(&state)
}

#[tauri::command]
fn verify_backup(state: State<'_, AppState>) -> Result<String, String> {
    let result = verify_backup_inner(&state)?;
    push_activity(&state, "BACKUP_VERIFIED", result.clone());
    Ok(result)
}

#[tauri::command]
fn get_identity_qr(state: State<'_, AppState>) -> Result<String, String> {
    local_identity_card(&state)?.to_qr_payload().map_err(|e| e.to_string())
}

/// Imports a peer identity card from a QR payload (`omnicore://identity?…`)
/// or raw exported JSON. The engine verifies the card signature before we
/// trust it; a verified card becomes a contact (deduped by unified_id) so
/// pairing actually populates the People list instead of only exporting.
/// Tampered or malformed payloads fail closed with an error, never a contact.
fn import_identity_card_inner(state: &AppState, payload: &str) -> Result<ImportedIdentity, String> {
    let trimmed = payload.trim();
    if trimmed.is_empty() {
        return Err("Identity payload is empty".to_string());
    }
    let card = if trimmed.starts_with("omnicore://identity") {
        omnicore_engine::identity::IdentityCard::from_qr_payload(trimmed).map_err(|e| e.to_string())?
    } else {
        let parsed = omnicore_engine::identity::IdentityCard::import_json(trimmed).map_err(|e| e.to_string())?;
        // import_json only parses; pairing must not trust an unsigned card.
        if !parsed.verify_signature() {
            return Err("Identity card failed cryptographic verification".to_string());
        }
        parsed
    };
    let mut mapped_protocols: Vec<String> = card.platform_mappings.keys().cloned().collect();
    mapped_protocols.sort();
    // Add as a contact once; re-importing the same card is a no-op so a
    // user can safely re-scan without duplicating People entries.
    let added = {
        let mut contacts = state.contacts.lock().unwrap();
        if contacts.iter().any(|c| c.unified_id == card.unified_id) {
            false
        } else {
            let primary = mapped_protocols.first().cloned().unwrap_or_else(|| "Signal".to_string());
            let fallback = mapped_protocols.iter().find(|p| **p != primary).cloned().unwrap_or_else(|| "Matrix".to_string());
            let mapped = if mapped_protocols.is_empty() { vec![primary.clone(), fallback.clone()] } else { mapped_protocols.clone() };
            // Persist first when the DB is open, mirroring add_contact.
            {
                let db_guard = state.db.lock().unwrap();
                if let Some(db) = db_guard.as_ref() {
                    let primary_kind = omnicore_engine::models::ProtocolKind::from_str_name(&primary).unwrap_or(omnicore_engine::models::ProtocolKind::Signal);
                    let fallbacks: Vec<omnicore_engine::models::ProtocolKind> = mapped.iter().filter_map(|p| omnicore_engine::models::ProtocolKind::from_str_name(p)).filter(|p| *p != primary_kind).collect();
                    if let Err(e) = db.insert_contact(&card.display_name, &card.unified_id, primary_kind, &fallbacks) {
                        push_activity(state, "DB_PERSIST_ERROR", format!("Failed to persist imported contact {}: {}", card.display_name, e));
                    }
                }
            }
            let initials = contact_initials(&card.display_name);
            let next_id = (contacts.len() + 1) as i64;
            contacts.push(ContactInfo {
                id: next_id,
                name: card.display_name.clone(),
                unified_id: card.unified_id.clone(),
                primary_protocol: primary,
                fallback_protocol: fallback,
                avatar_initials: if initials.is_empty() { "U".to_string() } else { initials },
                status: "Online".to_string(),
                mapped_protocols: mapped,
            });
            true
        }
    };
    push_activity(state, "IDENTITY_IMPORTED", format!("Imported verified identity {} ({}){}", card.display_name, card.unified_id, if added { " as a new contact" } else { " (already a contact)" }));
    Ok(ImportedIdentity {
        display_name: card.display_name.clone(),
        unified_id: card.unified_id.clone(),
        fingerprint: card.fingerprint.formatted_fingerprint.clone(),
        verified: true,
        mapped_protocols,
        added_as_contact: added,
    })
}

#[tauri::command]
fn import_identity_card(state: State<'_, AppState>, payload: String) -> Result<ImportedIdentity, String> {
    import_identity_card_inner(&state, &payload)
}

/// Generates a fresh ephemeral pre-key bundle for the local identity so
/// peers can start forward-secret sessions while this device is offline.
/// The bundle is signed with the real local Ed25519 identity key (same key as
/// the identity-card fingerprint), so peers can verify the signed pre-key
/// offline against a key they already trust.
fn generate_prekey_bundle_inner(state: &AppState, count: usize) -> Result<PrekeyBundleInfo, String> {
    if count == 0 || count > 100 {
        return Err("Pre-key count must be between 1 and 100".to_string());
    }
    let signer = local_identity_keypair(state);
    let bundle = omnicore_engine::ratchet::PreKeyBundle::generate_ephemeral_bundle(&signer, count);
    let info = PrekeyBundleInfo {
        identity_key: bundle.identity_key.clone(),
        signed_prekey: bundle.signed_prekey.clone(),
        one_time_prekeys_remaining: bundle.one_time_prekeys.len(),
    };
    *state.prekey_bundle.lock().unwrap() = Some(bundle);
    push_activity(state, "PREKEY_BUNDLE_GENERATED", format!("Generated pre-key bundle with {} one-time prekeys", info.one_time_prekeys_remaining));
    Ok(info)
}

/// Consumes exactly one one-time prekey. Exhaustion is an error so callers
/// regenerate a bundle instead of silently reusing key material.
fn consume_prekey_inner(state: &AppState) -> Result<String, String> {
    let mut guard = state.prekey_bundle.lock().unwrap();
    let bundle = guard.as_mut().ok_or_else(|| "No pre-key bundle generated yet".to_string())?;
    bundle.consume_one_time_key().ok_or_else(|| "Pre-key bundle exhausted; generate a new bundle".to_string())
}

#[tauri::command]
fn generate_prekey_bundle(state: State<'_, AppState>, count: usize) -> Result<PrekeyBundleInfo, String> {
    generate_prekey_bundle_inner(&state, count)
}

#[tauri::command]
fn consume_prekey(state: State<'_, AppState>) -> Result<String, String> {
    let key = consume_prekey_inner(&state)?;
    push_activity(&state, "PREKEY_CONSUMED", format!("Consumed one-time prekey {}", key));
    Ok(key)
}

#[tauri::command]
fn export_identity_card(state: State<'_, AppState>) -> Result<String, String> {
    let card = local_identity_card(&state)?;
    card.export_json().map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_network_status(state: State<'_, AppState>) -> Result<NetworkStatus, String> {
    let telemetry = omnicore_engine::telemetry::TelemetryCollector::new().collect();
    let action = omnicore_engine::telemetry::ApplianceConfig::default().evaluate_action(&telemetry);
    let channels = state.federation.lock().await.channel_count();
    let daemon_sessions = state.daemon.read().await.session_count().await;
    let active_calls = state.call_gateway.lock().unwrap().active_gateway_count();
    let outbox_queued = state.outbox.lock().await.len();
    Ok(NetworkStatus {
        federation_channels: channels,
        federation_description: "Federated group channels with vector-clock causal sync + delivery ledger".to_string(),
        mesh_peers: state.mesh.lock().unwrap().connected_channel_count(), mesh_description: "BLE / Wi-Fi Direct store-and-forward mesh (MeshTransportDaemon). Attach peers in Groups, mesh & calls; native HCI/JNI drivers still pending.".to_string(),
        discovery_description: format!("LAN UDP beacon discovery (PeerDiscovery, UDP {}): {} peer(s) heard. Run a scan from Groups, mesh & calls.", DISCOVERY_PORT, state.discovery.lock().unwrap().cached_peer_count()),
        active_calls, call_description: "WebRTC / Matrix VoIP / Discord voice gateway; jitter buffer + simulcast ready. Start a call from Groups, mesh & calls.".to_string(),
        outbox_queued, outbox_description: "Offline outbox: failed sends queue here; Retry re-runs the active profile with exponential backoff, max 5 attempts (OutboxManager)".to_string(),
        telemetry_summary: format!("CPU {:.0}°C · RAM {} / {} MB · Disk {:.1} GB free · Battery {}%", telemetry.health.cpu_temp_celsius, telemetry.health.memory_used_mb, telemetry.health.memory_total_mb, telemetry.health.disk_free_gb, telemetry.battery.as_ref().map(|b| b.percentage).unwrap_or(0)),
        appliance_action: format!("{:?}", action),
        reputation_description: "Peer trust tiers + spam rate limiting (ReputationEngine)".to_string(),
        daemon_url: "ws://127.0.0.1:18765".to_string(), daemon_sessions,
    })
}

#[tauri::command]
fn get_activity_log(state: State<'_, AppState>) -> Vec<ActivityEvent> {
    state.activity.lock().unwrap().clone()
}

fn channel_to_info(ch: &omnicore_engine::federation::FederatedChannel) -> ChannelInfo {
    ChannelInfo {
        id: ch.channel_id.clone(),
        name: ch.name.clone(),
        topic: ch.topic.clone(),
        bridge_protocol: ch.active_bridge.map(|p| p.as_str().to_string()).unwrap_or_else(|| "Matrix".to_string()),
        member_count: ch.members.len(),
        event_count: ch.event_history.len(),
    }
}

async fn create_federated_channel(state: &AppState, name: &str, topic: &str, bridge_protocol: &str) -> ChannelInfo {
    let mut mgr = state.federation.lock().await;
    let id = format!("chan_{}_{}", mgr.channel_count() + 1, name.to_ascii_lowercase().replace(' ', "-"));
    mgr.create_channel(&id, name, topic, "local_user");
    if let Some(ch) = mgr.get_channel_mut(&id) {
        ch.active_bridge = omnicore_engine::models::ProtocolKind::from_str_name(bridge_protocol);
    }
    let info = mgr.get_channel(&id).map(channel_to_info).unwrap_or_else(|| ChannelInfo {
        id: id.clone(), name: name.to_string(), topic: topic.to_string(), bridge_protocol: bridge_protocol.to_string(), member_count: 1, event_count: 0,
    });
    drop(mgr);
    push_activity(state, "CHANNEL_CREATED", format!("Federated channel '{}' ({}) created on {} via FederationManager", name, id, bridge_protocol));
    persist_federation_snapshot(state).await;
    info
}

#[tauri::command]
async fn get_channels(state: State<'_, AppState>) -> Result<Vec<ChannelInfo>, String> {
    Ok(state.federation.lock().await.list_channels().iter().map(|c| channel_to_info(c)).collect())
}

#[tauri::command]
async fn create_channel(state: State<'_, AppState>, name: String, topic: String, bridge_protocol: String) -> Result<ChannelInfo, String> {
    Ok(create_federated_channel(&state, &name, &topic, &bridge_protocol).await)
}

async fn perform_handover(state: &AppState, channel_id: &str, to_protocol: &str) -> Result<ChannelInfo, String> {
    let to = omnicore_engine::models::ProtocolKind::from_str_name(to_protocol).ok_or_else(|| format!("Unknown protocol '{}'", to_protocol))?;
    // Handovers are signed with the real local Ed25519 identity key (same
    // persisted key as the identity card / fingerprint), verified by the
    // engine against the pinned public key.
    let signer = local_identity_keypair(state);
    let mut mgr = state.federation.lock().await;
    let from = mgr.get_channel(channel_id).and_then(|c| c.active_bridge).unwrap_or(omnicore_engine::models::ProtocolKind::Matrix);
    if from == to {
        return Ok(channel_to_info(mgr.get_channel(channel_id).ok_or("Channel vanished")?));
    }
    let mut handover = omnicore_engine::federation::FederatedChannelBridgeHandover {
        handover_id: format!("ho_{}_{}", channel_id, now_epoch()),
        channel_id: channel_id.to_string(),
        initiator_id: "local_user".to_string(),
        from_protocol: from,
        to_protocol: to,
        fallback_protocols: vec![from],
        reason: "Operator-initiated bridge migration from dashboard".to_string(),
        timestamp_sec: now_epoch(),
        public_key: None,
        signature: None,
    };
    handover.sign(&signer);
    mgr.handover_channel_bridge(channel_id, handover, &signer.public_key_hex()).map_err(|e| e.to_string())?;
    let info = channel_to_info(mgr.get_channel(channel_id).ok_or("Channel vanished after handover")?);
    drop(mgr);
    push_activity(state, "BRIDGE_HANDOVER", format!("#{} migrated {} -> {} (signed, Ed25519 local identity)", info.name, from.as_str(), to.as_str()));
    persist_federation_snapshot(state).await;
    Ok(info)
}

/// Migrates a federated channel to a different bridge (signed handover).
#[tauri::command]
async fn handover_channel(state: State<'_, AppState>, channel_id: String, to_protocol: String) -> Result<ChannelInfo, String> {
    perform_handover(&state, &channel_id, &to_protocol).await
}

/// Adds a unified contact as a member of a federated channel (idempotent).
#[tauri::command]
async fn add_channel_member(state: State<'_, AppState>, channel_id: String, unified_id: String, display_name: String) -> Result<ChannelInfo, String> {
    let mut mgr = state.federation.lock().await;
    let channel = mgr.get_channel_mut(&channel_id).ok_or_else(|| format!("Channel '{}' not found", channel_id))?;
    let added = channel.add_member(&unified_id, &display_name, "member");
    let info = channel_to_info(channel);
    drop(mgr);
    push_activity(&state, if added { "MEMBER_ADDED" } else { "MEMBER_EXISTS" }, format!("{} {} #{}", display_name, if added { "joined" } else { "already in" }, info.name));
    persist_federation_snapshot(&state).await;
    Ok(info)
}

/// Posts a message to a federated group channel as local_user. The event is
/// recorded in the channel's causal history, then broadcast to other members
/// via the shared MultipathRouter when one is attached (engine init).
#[tauri::command]
async fn post_channel_message(state: State<'_, AppState>, channel_id: String, content: String) -> Result<ChannelInfo, String> {
    if content.trim().is_empty() {
        return Err("Message content cannot be empty".to_string());
    }
    let mut mgr = state.federation.lock().await;
    let (event, primary, fallbacks) = {
        let channel = mgr.get_channel_mut(&channel_id).ok_or_else(|| format!("Channel '{}' not found", channel_id))?;
        let event = channel.post_message("local_user", &content).map_err(|e| e.to_string())?;
        let primary = channel.active_bridge.unwrap_or(omnicore_engine::models::ProtocolKind::Matrix);
        let fallbacks = channel.active_fallbacks.clone();
        (event, primary, fallbacks)
    };
    let mut delivered_members = 0usize;
    if let Some(router) = state.router.read().await.clone() {
        match mgr.broadcast_event_via_router(&channel_id, &event, &router, primary, &fallbacks).await {
            Ok(results) => delivered_members = results.len(),
            Err(e) => push_activity(&state, "FEDERATED_POST_ERROR", format!("Broadcast for {} failed: {}", channel_id, e)),
        }
    }
    let info = mgr.get_channel(&channel_id).map(channel_to_info).ok_or_else(|| "Channel vanished after post".to_string())?;
    drop(mgr);
    push_activity(&state, "FEDERATED_POST", format!("Posted to #{} (event recorded; broadcast delivered to {} other member(s))", info.name, delivered_members));
    persist_federation_snapshot(&state).await;
    Ok(info)
}

/// Diagnoses every bridge from the metrics accumulated in the shared
/// router registry (BridgeHealthMonitor). Bridges never attempted report
/// CandidateStarvation — an honest "no data yet", not a fake healthy.
async fn diagnose_bridges_inner(state: &AppState) -> Vec<BridgeDiagnosis> {
    use omnicore_engine::models::ProtocolKind as P;
    let router = match state.router.read().await.clone() {
        Some(stored) => stored,
        None => std::sync::Arc::new(build_router(state, &[P::Signal, P::Matrix, P::Discord, P::Simplex, P::Tox, P::IMessage, P::Sms, P::Nostr]).await),
    };
    let registry = router.registry();
    let guard = registry.read().await;
    let monitor = omnicore_engine::telemetry::BridgeHealthMonitor::default();
    let kinds = [P::Signal, P::Matrix, P::Discord, P::Simplex, P::Tox, P::IMessage, P::Sms, P::Nostr];
    let mut out = Vec::new();
    for kind in kinds {
        let metric = guard.get_metrics(kind).cloned().unwrap_or_default();
        let anomalies = monitor.diagnose_bridge(kind, &metric).iter().map(|a| format!("{:?}", a)).collect::<Vec<String>>();
        out.push(BridgeDiagnosis {
            protocol: kind.as_str().to_string(),
            total_attempts: metric.total_attempts,
            successful_attempts: metric.successful_attempts,
            average_latency_ms: metric.average_latency_ms,
            consecutive_failures: metric.consecutive_failures,
            circuit_state: format!("{:?}", metric.circuit_state),
            anomalies,
        });
    }
    drop(guard);
    let flagged = out.iter().filter(|d| !d.anomalies.is_empty()).count();
    push_activity(state, "BRIDGE_DIAGNOSIS", format!("Diagnosed {} bridges: {} with anomalies (see Bridges panel)", out.len(), flagged));
    out
}

fn mesh_info(state: &AppState) -> MeshInfo {
    let daemon = state.mesh.lock().unwrap();
    MeshInfo {
        connected_peers: daemon.connected_channel_count(),
        queued_forwards: daemon.router().queued_forward_count(),
        seen_packets: daemon.router().seen_packet_count(),
    }
}

fn attach_mesh_peer_inner(state: &AppState, peer_id: &str, transport_name: &str) -> Result<MeshInfo, String> {
    if peer_id.trim().is_empty() {
        return Err("Mesh peer id cannot be empty".to_string());
    }
    let transport = match transport_name.to_ascii_lowercase().as_str() {
        "ble" | "blemesh" | "ble mesh" => omnicore_engine::discovery::MeshTransportType::BleMesh,
        "wifi" | "wifidirect" | "wi-fi direct" | "wifi direct" => omnicore_engine::discovery::MeshTransportType::WifiDirect,
        "udp" | "udpbroadcast" | "udp broadcast" => omnicore_engine::discovery::MeshTransportType::UdpBroadcast,
        other => return Err(format!("Unknown mesh transport '{}'", other)),
    };
    state.mesh.lock().unwrap().attach_channel(peer_id, transport);
    let info = mesh_info(state);
    push_activity(state, "MESH_PEER_ATTACHED", format!("Mesh peer '{}' attached via {} ({} connected)", peer_id, transport_name, info.connected_peers));
    Ok(info)
}

#[tauri::command]
fn attach_mesh_peer(state: State<'_, AppState>, peer_id: String, transport: String) -> Result<MeshInfo, String> {
    attach_mesh_peer_inner(&state, &peer_id, &transport)
}

#[tauri::command]
fn get_mesh_info(state: State<'_, AppState>) -> MeshInfo {
    mesh_info(&state)
}

/// Records a delivery acknowledgement for a peer and returns their trust.
fn record_delivery_trust(state: &AppState, peer_name: &str) -> PeerTrustInfo {
    let mut engine = state.reputation.lock().unwrap();
    engine.record_delivery_ack(peer_name, now_epoch());
    match engine.get_reputation(peer_name) {
        Some(rep) => PeerTrustInfo {
            name: peer_name.to_string(),
            score: rep.score,
            tier: format!("{:?}", rep.trust_tier()),
            successful_deliveries: rep.successful_deliveries,
            spam_violations: rep.spam_violations,
        },
        None => PeerTrustInfo { name: peer_name.to_string(), score: 0, tier: "Neutral".to_string(), successful_deliveries: 0, spam_violations: 0 },
    }
}

#[tauri::command]
fn get_reputations(state: State<'_, AppState>) -> Vec<PeerTrustInfo> {
    let engine = state.reputation.lock().unwrap();
    state.contacts.lock().unwrap().iter().map(|c| match engine.get_reputation(&c.name) {
        Some(rep) => PeerTrustInfo { name: c.name.clone(), score: rep.score, tier: format!("{:?}", rep.trust_tier()), successful_deliveries: rep.successful_deliveries, spam_violations: rep.spam_violations },
        None => PeerTrustInfo { name: c.name.clone(), score: 0, tier: "Neutral".to_string(), successful_deliveries: 0, spam_violations: 0 },
    }).collect()
}

fn start_call_inner(state: &AppState, contact_name: &str, source_name: &str, target_name: &str) -> Result<CallInfo, String> {
    use omnicore_engine::call::{CallSession, MediaType};
    let source = omnicore_engine::models::ProtocolKind::from_str_name(source_name).ok_or_else(|| format!("Unknown protocol '{}'", source_name))?;
    let target = omnicore_engine::models::ProtocolKind::from_str_name(target_name).ok_or_else(|| format!("Unknown protocol '{}'", target_name))?;
    let seq = state.call_routes.lock().unwrap().len() + 1;
    let call_id = format!("call_{}_{}", now_epoch(), seq);
    // Two sessions bridged by the gateway: local leg on the source protocol,
    // remote leg on the target protocol, SDP offer/answer to Connected.
    let mut local = CallSession::new(&format!("{}:local", call_id), source, "local_user", contact_name, MediaType::AudioVideo);
    local.set_offer("v=0 omnicore-offer").map_err(|e| e.to_string())?;
    local.set_answer("v=0 omnicore-answer").map_err(|e| e.to_string())?;
    let mut remote = CallSession::new(&format!("{}:remote", call_id), target, contact_name, "local_user", MediaType::AudioVideo);
    remote.set_offer("v=0 omnicore-offer").map_err(|e| e.to_string())?;
    remote.set_answer("v=0 omnicore-answer").map_err(|e| e.to_string())?;
    let route_id = state.call_gateway.lock().unwrap().bridge_sessions(source, &local.call_id, target, &remote.call_id).map_err(|e| e.to_string())?;
    let info = CallInfo { route_id: route_id.clone(), contact_name: contact_name.to_string(), source_protocol: source.as_str().to_string(), target_protocol: target.as_str().to_string(), state: "Connected".to_string() };
    state.call_routes.lock().unwrap().push(info.clone());
    push_activity(state, "CALL_STARTED", format!("Call to {} bridged {} -> {} ({})", contact_name, source.as_str(), target.as_str(), route_id));
    Ok(info)
}

fn end_call_inner(state: &AppState, route_id: &str) -> Result<bool, String> {
    let terminated = state.call_gateway.lock().unwrap().terminate_bridge(route_id);
    if terminated {
        let mut routes = state.call_routes.lock().unwrap();
        if let Some(call) = routes.iter_mut().find(|c| c.route_id == route_id) {
            call.state = "Ended".to_string();
        }
        push_activity(state, "CALL_ENDED", format!("Call route {} ended", route_id));
    }
    Ok(terminated)
}

#[tauri::command]
fn start_call(state: State<'_, AppState>, contact_name: String, source_protocol: String, target_protocol: String) -> Result<CallInfo, String> {
    start_call_inner(&state, &contact_name, &source_protocol, &target_protocol)
}

#[tauri::command]
fn end_call(state: State<'_, AppState>, route_id: String) -> Result<bool, String> {
    end_call_inner(&state, &route_id)
}

#[tauri::command]
fn get_calls(state: State<'_, AppState>) -> Vec<CallInfo> {
    state.call_routes.lock().unwrap().clone()
}

#[tauri::command]
async fn diagnose_bridges(state: State<'_, AppState>) -> Result<Vec<BridgeDiagnosis>, String> {
    Ok(diagnose_bridges_inner(&state).await)
}

/// Runs the engine's real heartbeat prober against open/half-open circuits
/// in the shared router and reports each recovery outcome.
async fn probe_bridges_inner(state: &AppState) -> Vec<String> {
    use omnicore_engine::models::ProtocolKind as P;
    let router = match state.router.read().await.clone() {
        Some(stored) => stored,
        None => std::sync::Arc::new(build_router(state, &[P::Signal, P::Matrix]).await),
    };
    let results = router.probe_and_recover_circuits(now_epoch()).await;
    if results.is_empty() {
        push_activity(state, "HEALTH_PROBE", "Heartbeat probe complete: no open/half-open circuits needed probing (BridgeHeartbeatProber)".to_string());
        vec!["none".to_string()]
    } else {
        results.iter().map(|(proto, recovered)| {
            push_activity(state, "HEALTH_PROBE", format!("Heartbeat probe {}: {}", proto.as_str(), if *recovered { "recovered, circuit closed" } else { "still failing" }));
            format!("{}:{}", proto.as_str(), recovered)
        }).collect()
    }
}

#[tauri::command]
async fn run_bridge_probe(state: State<'_, AppState>) -> Result<Vec<ActivityEvent>, String> {
    probe_bridges_inner(&state).await;
    Ok(state.activity.lock().unwrap().clone())
}

#[tauri::command]
fn quit_app(app_handle: AppHandle) {
    app_handle.exit(0);
}

// ---------------------------------------------------------------------------
// Payments (v1.20.5): Monero + bobcoin value transfer inside conversations.
// Backend config comes from the environment (documented in DEPLOY.md):
//   OMNICORE_MONERO_WALLET_RPC   default http://127.0.0.1:18083/json_rpc
//   OMNICORE_BOBCOIN_ENDPOINT    e.g. http://127.0.0.1:3000 (bobcoin-consensus)
//   OMNICORE_BOBCOIN_MNEMONIC    bobcoin key material (never persisted here;
//                                held in memory by the client for signing only)
// Honesty rules mirror the bridges: no wallet, no fake balance — every
// command reports the real backend error verbatim.
// ---------------------------------------------------------------------------

/// Parse a user-entered display amount ("41.25") into integer base units.
/// Rejects negatives, empties, >decimals precision, and values that would
/// overflow u64 — with specific error strings the UI shows verbatim.
fn parse_amount_to_base(amount: &str, asset: omnicore_engine::payments::Asset) -> Result<u64, String> {
    use omnicore_engine::payments::{BOB_DECIMALS, XMR_DECIMALS};
    let trimmed = amount.trim();
    if trimmed.is_empty() {
        return Err("amount is empty".into());
    }
    let (int_part, frac_part) = match trimmed.split_once('.') {
        Some((i, f)) => (i, f),
        None => (trimmed, ""),
    };
    if int_part.is_empty() && frac_part.is_empty() {
        return Err("amount is not a number".into());
    }
    let decimals = match asset {
        omnicore_engine::payments::Asset::Monero => XMR_DECIMALS as usize,
        omnicore_engine::payments::Asset::Bobcoin => BOB_DECIMALS as usize,
    };
    if frac_part.len() > decimals {
        return Err(format!(
            "too many decimal places for {asset}: max {decimals}"
        ));
    }
    // Integer math only: parse digits, pad the fraction to the asset's
    // decimals. f64 is never used for money here.
    let int_units: u64 = if int_part.is_empty() {
        0
    } else {
        int_part
            .parse::<u64>()
            .map_err(|_| format!("invalid amount '{trimmed}'"))?
    };
    let frac_padded = format!("{frac_part:0<decimals$}");
    let frac_units: u64 = if frac_padded.is_empty() {
        0
    } else {
        frac_padded
            .parse::<u64>()
            .map_err(|_| format!("invalid amount '{trimmed}'"))?
    };
    let scale = 10u64
        .checked_pow(decimals as u32)
        .ok_or_else(|| "asset decimals overflow".to_string())?;
    let total = int_units
        .checked_mul(scale)
        .and_then(|v| v.checked_add(frac_units))
        .ok_or_else(|| format!("amount '{trimmed}' is too large"))?;
    if total == 0 {
        return Err("amount must be greater than zero".into());
    }
    Ok(total)
}

fn parse_asset(asset: &str) -> Result<omnicore_engine::payments::Asset, String> {
    match asset.trim().to_ascii_lowercase().as_str() {
        "monero" | "xmr" => Ok(omnicore_engine::payments::Asset::Monero),
        "bobcoin" | "bob" => Ok(omnicore_engine::payments::Asset::Bobcoin),
        other => Err(format!("unknown asset '{other}' (expected monero|bobcoin)")),
    }
}

/// Build the wallet manager from env config. The bobcoin client is only
/// built when a mnemonic is configured — deriving keys from an empty
/// mnemonic would silently sign with an unintended key, so we refuse.
fn build_payment_manager() -> Result<(omnicore_engine::payments::PaymentManager, bool), String> {
    use omnicore_engine::payments::{BobcoinClient, MoneroWalletClient, PaymentManager};
    let monero_endpoint = std::env::var("OMNICORE_MONERO_WALLET_RPC")
        .unwrap_or_else(|_| "http://127.0.0.1:18083/json_rpc".into());
    let bobcoin_mnemonic = std::env::var("OMNICORE_BOBCOIN_MNEMONIC").ok().filter(|s| !s.trim().is_empty());
    let bobcoin_configured = bobcoin_mnemonic.is_some();
    let bobcoin_endpoint =
        std::env::var("OMNICORE_BOBCOIN_ENDPOINT").unwrap_or_else(|_| "http://127.0.0.1:3000".into());
    let bobcoin = match bobcoin_mnemonic {
        Some(m) => Box::new(BobcoinClient::new(&bobcoin_endpoint, &m))
            as Box<dyn omnicore_engine::payments::WalletClient>,
        None => Box::new(omnicore_engine::payments::UnconfiguredWallet::new(
            omnicore_engine::payments::Asset::Bobcoin,
            "bobcoin wallet not configured: set OMNICORE_BOBCOIN_MNEMONIC (and optionally OMNICORE_BOBCOIN_ENDPOINT)",
        )) as Box<dyn omnicore_engine::payments::WalletClient>,
    };
    Ok((
        PaymentManager::new(Box::new(MoneroWalletClient::new(&monero_endpoint)), bobcoin),
        bobcoin_configured,
    ))
}

/// One wallet's status for the Payments panel. `connected: false` always
/// carries the exact backend error in `error` — the UI never shows a
/// made-up balance.
#[derive(serde::Serialize, Clone)]
struct WalletStatusInfo {
    asset: String,
    configured: bool,
    connected: bool,
    address: Option<String>,
    balance_display: Option<String>,
    unlocked_display: Option<String>,
    error: Option<String>,
}

#[tauri::command]
async fn get_wallet_status() -> Result<Vec<WalletStatusInfo>, String> {
    use omnicore_engine::payments::{format_amount, Asset};
    let (mgr, bobcoin_configured) = build_payment_manager()?;
    let mut out = Vec::new();
    for (asset, configured) in [(Asset::Monero, true), (Asset::Bobcoin, bobcoin_configured)] {
        let wallet = mgr.wallet_for(asset);
        let mut info = WalletStatusInfo {
            asset: asset.ticker().into(),
            configured,
            connected: false,
            address: None,
            balance_display: None,
            unlocked_display: None,
            error: None,
        };
        match wallet.get_balance().await {
            Ok(b) => {
                info.connected = true;
                info.balance_display = Some(format_amount(b.total_base, asset));
                info.unlocked_display = Some(format_amount(b.unlocked_base, asset));
                info.address = wallet.get_address().await.ok();
            }
            Err(e) => info.error = Some(e.to_string()),
        }
        out.push(info);
    }
    Ok(out)
}

/// Payment ledger rows, newest first. `thread_id` narrows to a thread.
#[tauri::command]
async fn get_payments(
    state: State<'_, AppState>,
    thread_id: Option<i64>,
) -> Result<Vec<omnicore_engine::payments::PaymentRecord>, String> {
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("database not open — call init_engine first")?;
    db.list_payments(thread_id).map_err(|e| e.to_string())
}

/// Confirmation polling driver. Uses the plan/await/apply split so the
/// std Mutex guards are never held across `.await` (Send-safety — see
/// send_payment for the same shape). Returns one honest activity line per
/// checked row: confirmed / still pending / not found / check failed.
#[tauri::command]
async fn check_payment_confirmations(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let (mgr, _) = build_payment_manager()?;
    // Phase 1 (scoped lock): snapshot the ledger's sent rows.
    let rows = {
        let db_guard = state.db.lock().unwrap();
        let db = db_guard.as_ref().ok_or("database not open — call init_engine first")?;
        db.list_payments(None).map_err(|e| e.to_string())?
    };
    // Phase 2 (no locks): ask the wallet backends about each txid.
    let (updates, notes) = mgr.plan_advances(&rows).await;
    // Phase 3 (scoped lock): persist the promotions + activity notes.
    {
        let db_guard = state.db.lock().unwrap();
        let db = db_guard.as_ref().ok_or("database not open — call init_engine first")?;
        mgr.apply_advances(db, &updates).map_err(|e| e.to_string())?;
    }
    for note in notes.iter() {
        push_activity(&state, "PAYMENT_CONFIRM_CHECK", note.clone());
    }
    if notes.is_empty() {
        push_activity(&state, "PAYMENT_CONFIRM_CHECK", "No sent payments awaiting confirmation.".to_string());
    }
    Ok(notes)
}

/// Record a payment REQUEST (asking someone to pay you). No wallet
/// interaction: the row lives in the ledger with status `requested`.
#[tauri::command]
async fn create_payment_request(
    state: State<'_, AppState>,
    thread_id: Option<i64>,
    counterparty: String,
    asset: String,
    amount: String,
    memo: Option<String>,
) -> Result<omnicore_engine::payments::PaymentRecord, String> {
    use omnicore_engine::payments::PaymentStatus;
    let asset = parse_asset(&asset)?;
    let amount_base = parse_amount_to_base(&amount, asset)?;
    // Guard scoped to this block: holding a MutexGuard<Option<Database>>
    // (rusqlite Connection is !Send) across the later await would make the
    // command future non-Send and deadlock the Tauri IPC runtime.
    let id = {
        let db_guard = state.db.lock().unwrap();
        let db = db_guard.as_ref().ok_or("database not open — call init_engine first")?;
        db.insert_payment(
            thread_id,
            &counterparty,
            asset,
            amount_base,
            memo.as_deref(),
            &PaymentStatus::Requested,
            None,
        )
        .map_err(|e| e.to_string())?
    };
    let all = get_payments(state, thread_id).await?;
    all.into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| "payment row disappeared after insert".to_string())
}

/// Send a payment through the wallet backend and record the outcome
/// (success AND failure both land in the ledger — with the exact error).
#[tauri::command]
async fn send_payment(
    state: State<'_, AppState>,
    thread_id: Option<i64>,
    counterparty: String,
    asset: String,
    amount: String,
    to: String,
    memo: Option<String>,
) -> Result<omnicore_engine::payments::PaymentRecord, String> {
    use omnicore_engine::payments::PaymentStatus;
    let asset = parse_asset(&asset)?;
    let amount_base = parse_amount_to_base(&amount, asset)?;
    let (mgr, _) = build_payment_manager()?;

    // Step 1: ledger row (requested). The std Mutex guard is scoped to
    // each block — never held across an await, or the command future
    // stops being Send and tokio deadlocks the whole IPC layer.
    let id = {
        let db_guard = state.db.lock().unwrap();
        let db = db_guard.as_ref().ok_or("database not open — call init_engine first")?;
        db.insert_payment(
            thread_id,
            &counterparty,
            asset,
            amount_base,
            memo.as_deref(),
            &PaymentStatus::Requested,
            None,
        )
        .map_err(|e| e.to_string())?
    };

    // Step 2: the actual wallet handoff (awaits freely — no locks held).
    let (status, txid) = match mgr.wallet_for(asset).send(&to, amount_base, memo.as_deref()).await {
        Ok(tx) => (PaymentStatus::Sent, Some(tx)),
        Err(e) => (PaymentStatus::Failed(e.to_string()), None),
    };

    // Step 3: persist the honest outcome.
    {
        let db_guard = state.db.lock().unwrap();
        let db = db_guard.as_ref().ok_or("database not open — call init_engine first")?;
        db.update_payment_status(id, &status, txid.as_deref()).map_err(|e| e.to_string())?;
    }

    let record = {
        let db_guard = state.db.lock().unwrap();
        let db = db_guard.as_ref().ok_or("database not open — call init_engine first")?;
        db.list_payments(thread_id)
            .map_err(|e| e.to_string())?
            .into_iter()
            .find(|p| p.id == id)
            .ok_or_else(|| "payment row disappeared after insert".to_string())?
    };
    push_activity(
        &state,
        "PAYMENT",
        format!(
            "{} {} to {} — {}",
            omnicore_engine::payments::format_amount(amount_base, asset),
            asset,
            counterparty,
            record.status.to_db()
        ),
    );
    Ok(record)
}

// Setup System Tray Icon & Menu.
// The tray is the always-available control surface when the window is hidden:
// show/hide, pause/resume routing workers, probe bridges, and quit servers.
// Menu labels that depend on live state are refreshed from AppState on click
// (Tauri menus are static snapshots, so handlers read current state each time).
fn setup_system_tray(app: &tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let show_hide = MenuItem::with_id(app, "toggle_window", "Show / Hide Dashboard", true, None::<&str>)?;
    let toggle_servers_item = MenuItem::with_id(app, "tray_toggle_servers", "Pause / Resume Routing Workers", true, None::<&str>)?;
    let probe = MenuItem::with_id(app, "tray_probe", "Probe Bridges (Health Check)", true, None::<&str>)?;
    let bridge_status = MenuItem::with_id(app, "bridge_status", "Bridges: see dashboard for live latency", false, None::<&str>)?;
    let quit_servers = MenuItem::with_id(app, "quit_servers", "Quit Servers Only (Keep Window)", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit OmniCore & Servers", true, None::<&str>)?;

    let menu = Menu::with_items(app, &[&show_hide, &toggle_servers_item, &probe, &bridge_status, &quit_servers, &quit])?;

    let _tray = TrayIconBuilder::new()
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("OmniCore — Unified Messaging (tray: show/hide, pause workers, quit servers)")
        .on_menu_event(|app, event| match event.id.as_ref() {
            "toggle_window" => {
                if let Some(window) = app.get_webview_window("main") {
                    if window.is_visible().unwrap_or(false) {
                        let _ = window.hide();
                    } else {
                        let _ = window.show();
                        let _ = window.set_focus();
                    }
                }
            }
            "tray_toggle_servers" => {
                if let Some(state) = app.try_state::<AppState>() {
                    let mut running = state.server_running.lock().unwrap();
                    *running = !*running;
                }
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            "tray_probe" => {
                if let Some(state) = app.try_state::<AppState>() {
                    push_activity(&state, "HEALTH_PROBE", "Tray: heartbeat probe requested for all circuits".to_string());
                }
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            "quit_servers" => {
                if let Some(state) = app.try_state::<AppState>() {
                    *state.server_running.lock().unwrap() = false;
                    push_activity(&state, "SERVERS_STOPPED", "Tray: routing workers stopped; window kept open".to_string());
                }
            }
            "quit" => {
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
        })
        .build(app)?;

    Ok(())
}

fn main() {
    tauri::Builder::default()
        .manage(AppState::default())
        .setup(|app| {
            if let Err(e) = setup_system_tray(app) {
                eprintln!("Warning: Failed to initialize system tray: {}", e);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            greet,
            init_engine,
            get_system_metrics,
            get_contacts,
            add_contact,
            get_messages,
            react_to_message,
            send_typing,
            get_typing,
            send_message,
            attach_file,
            get_attachments,
            discover_lan_peers,
            get_discovered_peers,
            get_bridges,
            toggle_bridge,
            toggle_servers,
            get_capabilities,
            get_routing_profiles,
            set_routing_profile,
            get_security_status,
            toggle_tor,
            export_identity_card,
            import_identity_card,
            generate_prekey_bundle,
            consume_prekey,
            create_backup,
            verify_backup,
            get_identity_qr,
            get_network_status,
            get_activity_log,
            get_channels,
            create_channel,
            handover_channel,
            add_channel_member,
            post_channel_message,
            retry_outbox,
            diagnose_bridges,
            start_call,
            end_call,
            get_calls,
            get_reputations,
            attach_mesh_peer,
            get_mesh_info,
            run_bridge_probe,
            get_wallet_status,
            get_payments,
            create_payment_request,
            send_payment,
            check_payment_confirmations,
            get_daemon_status,
            subscribe_daemon_events,
            set_message_reply,
            get_replies,
            set_thread_pin,
            get_pinned_threads,
            set_thread_ttl,
            create_story,
            get_stories,
            quit_app
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::state::*;
    use super::{parse_amount_to_base, parse_asset};

    #[test]
    fn test_app_state_defaults() {
        let state = AppState::default();
        let contacts = state.contacts.lock().unwrap();
        assert_eq!(contacts.len(), 4);
        assert_eq!(contacts[0].primary_protocol, "Signal");

        // Honesty seeds: skeleton bridges boot Offline/disconnected (no live
        // transport), never Connected. See TODO:146 / bridge-honesty fix.
        let bridges = state.bridges.lock().unwrap();
        for proto in ["Signal", "Matrix", "Discord", "SMS"] {
            let b = bridges.iter().find(|b| b.protocol == proto).expect("bridge seed missing");
            assert!(!b.connected, "{proto} must boot disconnected");
            assert!(b.status.contains("Offline"), "{proto} status must say Offline, got {}", b.status);
        }
    }

    #[test]
    fn test_message_validation() {
        let state = AppState::default();
        let mut messages = state.messages.lock().unwrap();
        let content = "";
        let res_err: Result<(), String> = if content.trim().is_empty() {
            Err("Message content cannot be empty".to_string())
        } else {
            messages.push(MessageItem {
                id: "test".to_string(),
                sender: "You".to_string(),
                recipient: "Alice".to_string(),
                content: content.to_string(),
                protocol: "Signal".to_string(),
                timestamp: "Now".to_string(),
                is_outgoing: true,
                status: "dispatched".to_string(),
                reactions: vec![],
                reply_to_message_id: None,
                quoted_preview: None,
                expires_at: None,
            });
            Ok(())
        };
        assert!(res_err.is_err());
    }

    #[tokio::test]
    async fn test_execute_routing_profile_optimal_and_exact_once() {
        let state = AppState::default();
        // Routing profiles execute against the mock-transport router
        // (production bridges have no live transport as of v1.20.2).
        let mock_router = build_mock_router(&[omnicore_engine::models::ProtocolKind::Signal, omnicore_engine::models::ProtocolKind::Matrix, omnicore_engine::models::ProtocolKind::Discord]).await;
        *state.router.write().await = Some(std::sync::Arc::new(mock_router));
        // Optimal cascade executes against mock engine bridges and delivers.
        let ok = crate::execute_routing_profile(&state, "optimal_cascade", "Alice Montgomery", "hello profile", "Signal", "Matrix").await;
        assert!(ok.is_ok(), "optimal cascade should deliver: {:?}", ok.err());
        // Exact-once: first send records the digest, identical resend is rejected.
        let first = crate::execute_routing_profile(&state, "exact_once", "Bob Sterling", "dedup me", "Matrix", "Discord").await;
        assert!(first.is_ok(), "first exact-once send should deliver: {:?}", first.err());
        let dup = crate::execute_routing_profile(&state, "exact_once", "Bob Sterling", "dedup me", "Matrix", "Discord").await;
        assert!(dup.is_err(), "duplicate exact-once send must be rejected");
        // Unknown protocols are rejected, never silently routed.
        let bad = crate::execute_routing_profile(&state, "optimal_cascade", "X", "hi", "CarrierPigeon", "Matrix").await;
        assert!(bad.is_err());
    }

    #[test]
    fn test_settings_persistence_roundtrip() {
        let path = std::env::temp_dir().join(format!("omnicore_settings_{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let state = AppState::default();
        crate::init_database_at(&state, &path, "test_key").unwrap();
        *state.routing_profile.lock().unwrap() = "hedged_racing".to_string();
        crate::persist_setting(&state, "routing_profile", "hedged_racing");
        crate::persist_setting(&state, "tor_enabled", "1");
        crate::persist_setting(&state, "bridge_connected:Nostr", "1");
        *state.db.lock().unwrap() = None;
        // Fresh state restores settings from SQLCipher.
        let state2 = AppState::default();
        crate::init_database_at(&state2, &path, "test_key").unwrap();
        assert_eq!(state2.routing_profile.lock().unwrap().as_str(), "hedged_racing");
        assert!(*state2.tor_enabled.lock().unwrap());
        let bridges = state2.bridges.lock().unwrap();
        assert!(bridges.iter().find(|b| b.protocol == "Nostr").unwrap().connected);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn test_mesh_peer_attach() {
        let state = AppState::default();
        assert_eq!(crate::mesh_info(&state).connected_peers, 0);
        let info = crate::attach_mesh_peer_inner(&state, "node_alpha", "BLE").unwrap();
        assert_eq!(info.connected_peers, 1);
        let info2 = crate::attach_mesh_peer_inner(&state, "node_beta", "WiFi Direct").unwrap();
        assert_eq!(info2.connected_peers, 2);
        // Empty peer id and unknown transport are explicit errors.
        assert!(crate::attach_mesh_peer_inner(&state, "  ", "BLE").is_err());
        assert!(crate::attach_mesh_peer_inner(&state, "node_x", "CarrierPigeon").is_err());
    }

    #[test]
    fn test_delivery_ack_builds_trust() {
        let state = AppState::default();
        let first = crate::record_delivery_trust(&state, "Alice Montgomery");
        assert_eq!(first.successful_deliveries, 1);
        assert!(first.score > 0);
        let second = crate::record_delivery_trust(&state, "Alice Montgomery");
        assert_eq!(second.successful_deliveries, 2);
        assert!(second.score > first.score, "trust must accumulate: {} -> {}", first.score, second.score);
    }

    #[test]
    fn test_call_lifecycle_via_gateway() {
        let state = AppState::default();
        let call = crate::start_call_inner(&state, "Alice Montgomery", "Signal", "Matrix").unwrap();
        assert_eq!(call.state, "Connected");
        assert_eq!(state.call_gateway.lock().unwrap().active_gateway_count(), 1);
        // Unknown protocol is rejected, never bridged.
        assert!(crate::start_call_inner(&state, "Alice Montgomery", "CarrierPigeon", "Matrix").is_err());
        assert!(crate::end_call_inner(&state, &call.route_id).unwrap());
        assert_eq!(state.call_gateway.lock().unwrap().active_gateway_count(), 0);
        // Ending twice reports false instead of pretending success.
        assert!(!crate::end_call_inner(&state, &call.route_id).unwrap());
    }

    /// Test-only router built from explicit mock bridges (production
    /// `build_router` uses honest bridges, whose sends fail until a live
    /// transport exists — routing-behaviour tests need a working
    /// transport, and the mock is the honest way to get one).
    async fn build_mock_router(candidates: &[omnicore_engine::models::ProtocolKind]) -> omnicore_engine::router::MultipathRouter {
        use omnicore_engine::bridges::*;
        use omnicore_engine::models::ProtocolKind as P;
        let mut registry = omnicore_engine::router::BridgeRegistry::new();
        registry.register(P::Signal, Box::new(signal::SignalBridge::new_mock()));
        registry.register(P::Matrix, Box::new(matrix::MatrixBridge::new_mock()));
        registry.register(P::Discord, Box::new(discord::DiscordBridge::new_mock()));
        registry.register(P::Simplex, Box::new(simplex::SimplexBridge::new_mock()));
        registry.register(P::Tox, Box::new(tox::ToxBridge::new_mock()));
        registry.register(P::IMessage, Box::new(imessage::IMessageBridge::new_mock()));
        registry.register(P::Sms, Box::new(sms::SmsBridge::new_mock()));
        registry.register(P::Nostr, Box::new(nostr::NostrBridge::new_mock()));
        for &kind in candidates {
            if let Some(bridge_ref) = registry.get(kind) {
                let mut bridge = bridge_ref.write().await;
                let _ = bridge.initialize().await;
            }
        }
        omnicore_engine::router::MultipathRouter::new(std::sync::Arc::new(tokio::sync::RwLock::new(registry)))
    }

    #[tokio::test]
    async fn test_probe_recovers_tripped_circuit() {
        let state = AppState::default();
        let router = build_mock_router(&[omnicore_engine::models::ProtocolKind::Matrix]).await;
        let router = std::sync::Arc::new(router);
        // Trip the Matrix circuit with 3 consecutive failures.
        {
            let registry = router.registry();
            let mut guard = registry.write().await;
            // Failures recorded 120s ago so the 30s circuit cooldown has expired.
            let past = crate::now_epoch() - 120;
            guard.record_delivery_metrics(omnicore_engine::models::ProtocolKind::Matrix, 20, false, past);
            guard.record_delivery_metrics(omnicore_engine::models::ProtocolKind::Matrix, 20, false, past);
            guard.record_delivery_metrics(omnicore_engine::models::ProtocolKind::Matrix, 20, false, past);
        }
        *state.router.write().await = Some(router);
        // Cooldown has expired, so the heartbeat probe must recover Matrix.
        let results = crate::probe_bridges_inner(&state).await;
        assert!(results.iter().any(|r| r == "Matrix:true"), "probe results: {:?}", results);
        let diagnoses = crate::diagnose_bridges_inner(&state).await;
        let matrix = diagnoses.iter().find(|d| d.protocol == "Matrix").unwrap();
        assert_eq!(matrix.circuit_state, "Closed");
    }

    #[tokio::test]
    async fn test_router_metrics_persist_across_sends() {
        let state = AppState::default();
        // Simulate engine init: store a shared (mock-transport) router, then send twice.
        let router = build_mock_router(&[omnicore_engine::models::ProtocolKind::Signal, omnicore_engine::models::ProtocolKind::Matrix]).await;
        *state.router.write().await = Some(std::sync::Arc::new(router));
        crate::execute_routing_profile(&state, "optimal_cascade", "Alice Montgomery", "one", "Signal", "Matrix").await.unwrap();
        crate::execute_routing_profile(&state, "optimal_cascade", "Alice Montgomery", "two", "Signal", "Matrix").await.unwrap();
        let diagnoses = crate::diagnose_bridges_inner(&state).await;
        let signal = diagnoses.iter().find(|d| d.protocol == "Signal").unwrap();
        assert!(signal.total_attempts >= 2, "metrics must accumulate in the shared router, got {} attempts", signal.total_attempts);
        // A never-attempted bridge honestly reports starvation, not "healthy".
        let nostr = diagnoses.iter().find(|d| d.protocol == "Nostr").unwrap();
        assert!(nostr.anomalies.iter().any(|a| a.contains("CandidateStarvation")), "anomalies: {:?}", nostr.anomalies);
    }

    #[test]
    fn test_backup_create_and_verify_roundtrip() {
        let state = AppState::default();
        // Verify before creation is an explicit error, not a fake success.
        assert!(crate::verify_backup_inner(&state).is_err());
        let summary = crate::create_backup_inner(&state).unwrap();
        assert!(summary.total_chunks >= 1);
        assert!(summary.total_plaintext_size > 0);
        assert!(summary.cipher_algorithm.contains("ChaCha20-Poly1305"), "cipher must be the real AEAD: {}", summary.cipher_algorithm);
        let verified = crate::verify_backup_inner(&state).unwrap();
        assert!(verified.contains("checksums OK"), "verified: {}", verified);
        assert!(verified.contains("4 contact(s)"), "verified: {}", verified);
        // QR payload round-trips the identity card scheme.
        let qr = crate::local_identity_card(&state).unwrap().to_qr_payload().unwrap();
        assert!(qr.starts_with("omnicore://identity?data="));
    }

    #[tokio::test]
    async fn test_outbox_queue_and_retry() {
        let state = AppState::default();
        // Retry runs through the mock-transport router (production
        // bridges have no live transport as of v1.20.2, so a "deliverable"
        // retry needs the explicit mock).
        let mock_router = build_mock_router(&[omnicore_engine::models::ProtocolKind::Signal, omnicore_engine::models::ProtocolKind::Matrix]).await;
        *state.router.write().await = Some(std::sync::Arc::new(mock_router));
        // Queue a deliverable message and retry it through the mock router.
        crate::queue_failed_outgoing(&state, "Alice Montgomery", "retry me", "Signal", "Matrix").await;
        assert_eq!(state.outbox.lock().await.len(), 1);
        let remaining = crate::retry_outbox_inner(&state).await;
        assert_eq!(remaining, 0);
        assert!(state.messages.lock().unwrap().iter().any(|m| m.content == "retry me"));
        // An undeliverable message requeues with backoff instead of vanishing.
        crate::queue_failed_outgoing(&state, "Alice Montgomery", "never delivers", "CarrierPigeon", "Matrix").await;
        let remaining = crate::retry_outbox_inner(&state).await;
        assert_eq!(remaining, 1, "failed retry must requeue with backoff");
    }

    #[tokio::test]
    async fn test_federation_snapshot_roundtrip() {
        let path = std::env::temp_dir().join(format!("omnicore_fed_{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let state = AppState::default();
        crate::init_database_at(&state, &path, "test_key").unwrap();
        let created = crate::create_federated_channel(&state, "Persist Room", "topic", "Matrix").await;
        {
            let mut mgr = state.federation.lock().await;
            let ch = mgr.get_channel_mut(&created.id).unwrap();
            assert!(ch.add_member("alice_unified_1", "Alice Montgomery", "member"));
            ch.post_message("local_user", "survive restart").unwrap();
        }
        crate::persist_federation_snapshot(&state).await;
        *state.db.lock().unwrap() = None;
        // Reopen: snapshot is stashed by DB init and applied to the manager.
        let state2 = AppState::default();
        crate::init_database_at(&state2, &path, "test_key").unwrap();
        let pending = state2.pending_federation.lock().unwrap().take().expect("snapshot should be pending");
        {
            let mut mgr = state2.federation.lock().await;
            for ch in pending { mgr.insert_channel(ch); }
            let restored = mgr.get_channel(&created.id).expect("channel restored");
            assert_eq!(restored.members.len(), 2);
            assert_eq!(restored.event_history.len(), 1);
            assert_eq!(restored.event_history[0].payload, "survive restart");
        }
        let _ = std::fs::remove_file(&path);
    }

    #[tokio::test]
    async fn test_handover_channel_migrates_bridge() {
        let state = AppState::default();
        let created = crate::create_federated_channel(&state, "Migrate Room", "topic", "Signal").await;
        assert_eq!(created.bridge_protocol, "Signal");
        let moved = crate::perform_handover(&state, &created.id, "Matrix").await.unwrap();
        assert_eq!(moved.bridge_protocol, "Matrix");
        // Same-bridge handover is a no-op, unknown protocol is an error.
        let same = crate::perform_handover(&state, &created.id, "Matrix").await.unwrap();
        assert_eq!(same.bridge_protocol, "Matrix");
        assert!(crate::perform_handover(&state, &created.id, "CarrierPigeon").await.is_err());
    }

    #[tokio::test]
    async fn test_federated_channel_creation_uses_manager() {
        let state = AppState::default();
        assert_eq!(state.federation.lock().await.channel_count(), 1);
        let created = crate::create_federated_channel(&state, "Family Chat", "Relatives", "Signal").await;
        assert_eq!(created.name, "Family Chat");
        assert_eq!(created.bridge_protocol, "Signal");
        assert_eq!(created.member_count, 1);
        // Posting records a causal event in the channel history.
        {
            let mut mgr = state.federation.lock().await;
            let ch = mgr.get_channel_mut(&created.id).unwrap();
            let event = ch.post_message("local_user", "hello group").unwrap();
            assert_eq!(event.payload, "hello group");
            assert_eq!(ch.event_history.len(), 1);
        }
        let mgr = state.federation.lock().await;
        assert_eq!(mgr.channel_count(), 2);
        assert!(mgr.get_channel(&created.id).is_some());
        assert_eq!(mgr.list_channels().len(), 2);
    }

    #[test]
    fn test_format_epoch_utc() {
        assert_eq!(crate::format_epoch_utc(0), "1970-01-01 00:00 UTC");
        assert_eq!(crate::format_epoch_utc(1_700_000_000), "2023-11-14 22:13 UTC");
        assert_eq!(crate::format_epoch_utc(1_735_689_600), "2025-01-01 00:00 UTC");
    }

    #[test]
    fn test_db_persistence_roundtrip() {
        let path = std::env::temp_dir().join(format!("omnicore_test_{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        // First run: seeds defaults, persists one outgoing message.
        let state = AppState::default();
        let summary = crate::init_database_at(&state, &path, "test_key").unwrap();
        assert!(summary.contains("seeded"), "summary: {}", summary);
        assert_eq!(state.contacts.lock().unwrap().len(), 4);
        crate::persist_outgoing(&state, "Alice Montgomery", "Signal", "persist me across restarts", "Delivered");
        *state.db.lock().unwrap() = None;
        // Second run: contacts and the message are restored from SQLCipher.
        let state2 = AppState::default();
        let summary2 = crate::init_database_at(&state2, &path, "test_key").unwrap();
        assert!(summary2.contains("restored"), "summary: {}", summary2);
        let contacts2 = state2.contacts.lock().unwrap();
        assert_eq!(contacts2.len(), 4);
        assert!(contacts2.iter().any(|c| c.name == "Alice Montgomery"));
        drop(contacts2);
        let messages2 = state2.messages.lock().unwrap();
        assert!(messages2.iter().any(|m| m.content == "persist me across restarts" && m.recipient == "Alice Montgomery"), "messages: {:?}", messages2.iter().map(|m| &m.content).collect::<Vec<_>>());
        let _ = std::fs::remove_file(&path);
    }

    #[tokio::test]
    async fn test_daemon_subscription_broadcast_flow() {
        let state = AppState::default();
        {
            let mut daemon = state.daemon.write().await;
            daemon.start().await.unwrap();
            daemon.register_session(crate::DESKTOP_SESSION_ID, "desktop_ui", 1700000000).await;
        }
        let daemon = state.daemon.read().await;
        assert_eq!(daemon.session_count().await, 1);
        assert!(daemon.subscribe_session(crate::DESKTOP_SESSION_ID, Some("ops-room".to_string())).await);
        // Channel-targeted event reaches the subscriber; other channels do not.
        assert_eq!(daemon.broadcast_event("message_dispatched", serde_json::json!({}), Some("ops-room")).await, 1);
        assert_eq!(daemon.broadcast_event("message_dispatched", serde_json::json!({}), Some("other")).await, 0);
    }

    #[test]
    fn test_import_identity_card_qr_json_and_tamper() {
        use std::collections::HashMap;
        let state = AppState::default();
        let before = state.contacts.lock().unwrap().len();
        let mut mappings = HashMap::new();
        mappings.insert(omnicore_engine::models::ProtocolKind::Matrix, "@eve:matrix.org".to_string());
        let keypair = omnicore_engine::identity::IdentityKeypair::from_seed([21u8; 32]);
        let card = omnicore_engine::identity::IdentityCard::new("eve_unified", "Eve Pairing", &keypair, mappings);
        // QR payload imports, verifies, and adds exactly one contact.
        let qr = card.to_qr_payload().unwrap();
        let imported = crate::import_identity_card_inner(&state, &qr).expect("QR import should succeed");
        assert_eq!(imported.unified_id, "eve_unified");
        assert!(imported.verified);
        assert_eq!(state.contacts.lock().unwrap().len(), before + 1);
        // Re-import dedupes by unified_id.
        let again = crate::import_identity_card_inner(&state, &qr).expect("re-import should succeed");
        assert_eq!(again.unified_id, "eve_unified");
        assert_eq!(state.contacts.lock().unwrap().len(), before + 1);
        // Raw JSON export imports too.
        let keypair2 = omnicore_engine::identity::IdentityKeypair::from_seed([22u8; 32]);
        let card2 = omnicore_engine::identity::IdentityCard::new("frank_unified", "Frank Pairing", &keypair2, HashMap::new());
        let json = card2.export_json().unwrap();
        assert!(crate::import_identity_card_inner(&state, &json).is_ok());
        // Tampered JSON (name changed after signing) and garbage fail closed.
        let tampered = json.replace("Frank Pairing", "Mallory Forged");
        assert!(crate::import_identity_card_inner(&state, &tampered).is_err());
        assert!(crate::import_identity_card_inner(&state, "not a card").is_err());
        assert!(crate::import_identity_card_inner(&state, "omnicore://identity?data=zz").is_err());
    }

    #[test]
    fn test_prekey_bundle_generate_and_consume() {
        let state = AppState::default();
        // Consuming before generating is an explicit error, not a fake key.
        assert!(crate::consume_prekey_inner(&state).is_err());
        let info = crate::generate_prekey_bundle_inner(&state, 3).expect("bundle generation should succeed");
        assert_eq!(info.one_time_prekeys_remaining, 3);
        let mut seen = std::collections::HashSet::new();
        for _ in 0..3 {
            let key = crate::consume_prekey_inner(&state).expect("prekey should be available");
            assert!(seen.insert(key), "one-time prekeys must be distinct");
        }
        assert!(crate::consume_prekey_inner(&state).is_err(), "exhausted bundle must error");
        assert!(crate::generate_prekey_bundle_inner(&state, 0).is_err(), "empty bundle must be rejected");
    }

    #[test]
    fn test_attach_file_records_and_restores() {
        let path = std::env::temp_dir().join(format!("omnicore_attach_{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let state = AppState::default();
        crate::init_database_at(&state, &path, "test_key").unwrap();
        let data = b"hello attachment bytes".to_vec();
        let info = crate::attach_file_inner(&state, "Alice Montgomery", "notes.txt", "text/plain", data.clone()).expect("attach should succeed");
        assert_eq!(info.file_name, "notes.txt");
        assert_eq!(info.file_size_bytes, data.len() as i64);
        // Hash must be the real SHA-256 of the bytes, and the DB row must exist.
        assert_eq!(info.sha256_hash, omnicore_engine::backup::sha256_hex(&data));
        {
            let db_guard = state.db.lock().unwrap();
            let rows = db_guard.as_ref().unwrap().list_recent_attachments(10).unwrap();
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].0.file_name, "notes.txt");
            assert_eq!(rows[0].1, "Alice Montgomery");
        }
        assert!(state.messages.lock().unwrap().iter().any(|m| m.content.contains("notes.txt")));
        // Validation fails closed: empty file, empty name, unknown recipient, oversize.
        assert!(crate::attach_file_inner(&state, "Alice Montgomery", "x.bin", "application/octet-stream", Vec::new()).is_err());
        assert!(crate::attach_file_inner(&state, "Alice Montgomery", "", "text/plain", b"x".to_vec()).is_err());
        assert!(crate::attach_file_inner(&state, "Nobody Unknown", "x.bin", "text/plain", b"x".to_vec()).is_err());
        assert!(crate::attach_file_inner(&state, "Alice Montgomery", "big.bin", "application/octet-stream", vec![0u8; 2_097_153]).is_err());
        // Restore: a fresh state against the same DB sees the attachment again.
        *state.db.lock().unwrap() = None;
        let state2 = AppState::default();
        crate::init_database_at(&state2, &path, "test_key").unwrap();
        let restored = state2.attachments.lock().unwrap();
        assert_eq!(restored.len(), 1);
        assert_eq!(restored[0].file_name, "notes.txt");
        drop(restored);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn test_discover_lan_peers_finds_beacon_and_ignores_garbage() {
        let state = AppState::default();
        let port = 47991u16;
        state.discovery.lock().unwrap().broadcast_port = port;
        // A "peer" announces itself over UDP shortly after the scan starts.
        let sender = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(300));
            let sock = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
            let beacon = omnicore_engine::discovery::PeerAnnouncement::new("other_dev", "peer_unified", 18765, vec!["Signal".to_string(), "Matrix".to_string()]);
            sock.send_to(&beacon.to_bytes().unwrap(), format!("127.0.0.1:{}", port)).unwrap();
            sock.send_to(b"not a beacon", format!("127.0.0.1:{}", port)).unwrap();
        });
        let peers = crate::discover_lan_peers_inner(&state).expect("discovery scan should succeed");
        sender.join().unwrap();
        assert_eq!(peers.len(), 1, "exactly the valid peer beacon is kept: {:?}", peers.iter().map(|p| &p.unified_id).collect::<Vec<_>>());
        assert_eq!(peers[0].unified_id, "peer_unified");
        assert_eq!(peers[0].supported_protocols, vec!["Signal".to_string(), "Matrix".to_string()]);
        assert_eq!(state.discovery.lock().unwrap().cached_peer_count(), 1);
        // Our own beacon must never be reported as a peer.
        assert!(peers.iter().all(|p| p.unified_id != "local_user"));
    }

    #[tokio::test]
    async fn test_toggle_bridge_probes_engine() {
        use omnicore_engine::models::ProtocolKind as P;
        // Unknown protocols are rejected, never flipped.
        let state = AppState::default();
        assert!(crate::toggle_bridge_inner(&state, "CarrierPigeon").await.is_err());
        // No router yet: honest error, no state change.
        let err = crate::toggle_bridge_inner(&state, "Signal").await.unwrap_err();
        assert!(err.contains("not initialized"), "unexpected: {}", err);
        assert!(!state.bridges.lock().unwrap().iter().find(|b| b.protocol == "Signal").unwrap().connected);
        // Production router: enabling a skeleton bridge fails honestly —
        // the deck reports Offline with the real reason, never Connected.
        let router = crate::build_router(&state, &[P::Signal, P::Matrix, P::Discord, P::Simplex, P::Tox, P::IMessage, P::Sms, P::Nostr]).await;
        *state.router.write().await = Some(std::sync::Arc::new(router));
        let probed = crate::toggle_bridge_inner(&state, "Signal").await.unwrap();
        assert!(!probed.connected);
        assert!(probed.status.starts_with("Offline — "), "status: {}", probed.status);
        // Disabling against a working transport reports Disconnected.
        let mock = build_mock_router(&[P::Signal]).await;
        *state.router.write().await = Some(std::sync::Arc::new(mock));
        {
            let mut bridges = state.bridges.lock().unwrap();
            bridges.iter_mut().find(|b| b.protocol == "Signal").unwrap().connected = true;
        }
        let off = crate::toggle_bridge_inner(&state, "Signal").await.unwrap();
        assert!(!off.connected);
        assert_eq!(off.status, "Disconnected");
    }

    // Payments: integer-only amount parsing. Money never touches f64 —
    // display strings convert straight to base units.
    #[test]
    fn test_parse_amount_to_base() {
        use omnicore_engine::payments::Asset;
        assert_eq!(parse_amount_to_base("1", Asset::Monero).unwrap(), 1_000_000_000_000);
        assert_eq!(parse_amount_to_base("0.5", Asset::Monero).unwrap(), 500_000_000_000);
        assert_eq!(parse_amount_to_base("41.25", Asset::Bobcoin).unwrap(), 41_250_000);
        assert_eq!(parse_amount_to_base(".25", Asset::Bobcoin).unwrap(), 250_000);
        assert_eq!(parse_amount_to_base("1.", Asset::Bobcoin).unwrap(), 1_000_000);
        // Rejections carry specific messages the UI shows verbatim.
        assert!(parse_amount_to_base("", Asset::Monero).unwrap_err().contains("empty"));
        assert!(parse_amount_to_base("0", Asset::Monero).unwrap_err().contains("greater than zero"));
        assert!(parse_amount_to_base("-1", Asset::Monero).is_err());
        assert!(parse_amount_to_base("abc", Asset::Monero).is_err());
        // Bobcoin has 6 decimals: a 7th is rejected, not silently rounded.
        assert!(parse_amount_to_base("0.0000001", Asset::Bobcoin).unwrap_err().contains("decimal"));
        // Monero's 12 decimals are fine.
        assert_eq!(parse_amount_to_base("0.000000000001", Asset::Monero).unwrap(), 1);
        // Overflow guard.
        assert!(parse_amount_to_base("99999999999999999999", Asset::Monero).is_err());
    }

    #[test]
    fn test_parse_asset_aliases() {
        use omnicore_engine::payments::Asset;
        assert_eq!(parse_asset("monero").unwrap(), Asset::Monero);
        assert_eq!(parse_asset("XMR").unwrap(), Asset::Monero);
        assert_eq!(parse_asset("Bobcoin").unwrap(), Asset::Bobcoin);
        assert_eq!(parse_asset("bob").unwrap(), Asset::Bobcoin);
        assert!(parse_asset("dogecoin").unwrap_err().contains("unknown asset"));
    }
}
