// Domain models for OmniCore universal messaging engine
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProtocolKind {
    Signal,
    Matrix,
    Discord,
    Simplex,
    Tox,
    IMessage,
    Sms,
    Nostr,
}

impl ProtocolKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Signal => "Signal",
            Self::Matrix => "Matrix",
            Self::Discord => "Discord",
            Self::Simplex => "Simplex",
            Self::Tox => "Tox",
            Self::IMessage => "iMessage",
            Self::Sms => "SMS",
            Self::Nostr => "Nostr",
        }
    }

    pub fn from_str_name(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "signal" => Some(Self::Signal),
            "matrix" => Some(Self::Matrix),
            "discord" => Some(Self::Discord),
            "simplex" => Some(Self::Simplex),
            "tox" => Some(Self::Tox),
            "imessage" => Some(Self::IMessage),
            "sms" => Some(Self::Sms),
            "nostr" => Some(Self::Nostr),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeliveryState {
    Queued,
    Sent,
    Delivered,
    Read,
    Failed(String),
    FallbackTriggered {
        from: ProtocolKind,
        to: ProtocolKind,
        reason: String,
    },
}

impl DeliveryState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Queued => "Queued",
            Self::Sent => "Sent",
            Self::Delivered => "Delivered",
            Self::Read => "Read",
            Self::Failed(_) => "Failed",
            Self::FallbackTriggered { .. } => "FallbackTriggered",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnifiedContact {
    pub id: i64,
    pub name: String,
    pub unified_id: String,
    pub primary_protocol: ProtocolKind,
    pub fallback_protocols: Vec<ProtocolKind>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProtocolMapping {
    pub id: i64,
    pub contact_id: i64,
    pub protocol: ProtocolKind,
    pub platform_account_id: String,
    pub verified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversationMessage {
    pub id: i64,
    pub contact_id: i64,
    pub protocol: ProtocolKind,
    pub sender: String,
    pub recipient: String,
    pub content: String,
    pub state: DeliveryState,
    pub timestamp: i64,
    pub is_outgoing: bool,
    /// Emoji reactions attached to this message (one entry per reactor).
    /// `serde(default)` keeps pre-reaction serialized snapshots parseable.
    #[serde(default)]
    pub reactions: Vec<MessageReaction>,
    /// Side-discussion threading (parity tier §2.4–2.5): the parent message
    /// this message replies to, if any. `None` = top-level message.
    /// `serde(default)` keeps pre-thread snapshots parseable.
    #[serde(default)]
    pub reply_to_message_id: Option<i64>,
    /// Quoted snippet of the parent message, captured at reply time so the
    /// thread pane renders even if the parent is later pruned by a TTL.
    #[serde(default)]
    pub quoted_preview: Option<String>,
    /// Disappearing-message expiry (parity tier §2.3): epoch seconds after
    /// which this row must be pruned. `None` = keep. Enforced by
    /// `Database::prune_expired_messages`, never display-only.
    #[serde(default)]
    pub expires_at: Option<i64>,
}

/// A pinned conversation fast-access entry (parity tier §2.6). Pins are
/// engine state in `thread_pins`, ordered by `pinned_at` — the UI grid
/// renders this order and never invents its own.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ThreadPin {
    pub thread_id: i64,
    pub pinned_at: i64,
}

/// Per-thread disappearing-message timer (parity tier §2.3). `None`
/// (no row) = keep forever. New messages in the thread inherit
/// `now + disappear_after_secs` as `expires_at`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ThreadTtl {
    pub thread_id: i64,
    pub disappear_after_secs: i64,
}

/// An ephemeral 24h story/status post (parity tier §2.1/§2.3). Expiry is
/// enforced in the store (`list_active_stories` filters + prunes) — the
/// surface renders only what this store returns, never timer theater.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StoryPost {
    pub id: i64,
    pub author: String,
    pub content: String,
    #[serde(default)]
    pub mime: String,
    pub created_at: i64,
    pub expires_at: i64,
}

/// A single emoji reaction on a message — the parity-tier feature every
/// reference messenger ships (WhatsApp/Signal/Discord/Slack/iMessage/Messenger).
/// `author` is the reactor's unified id ("local_user" for this device).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MessageReaction {
    pub emoji: String,
    pub author: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutingStrategy {
    pub primary: ProtocolKind,
    pub fallbacks: Vec<ProtocolKind>,
    pub timeout_millis: u64,
    pub retry_count: u32,
}

impl Default for RoutingStrategy {
    fn default() -> Self {
        Self {
            primary: ProtocolKind::Signal,
            fallbacks: vec![ProtocolKind::Matrix, ProtocolKind::Sms],
            timeout_millis: 5000,
            retry_count: 2,
        }
    }
}
