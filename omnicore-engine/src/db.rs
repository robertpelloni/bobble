use anyhow::{anyhow, Result};
use rusqlite::{params, Connection};
use std::path::Path;
use crate::models::{ConversationMessage, DeliveryState, ProtocolKind, UnifiedContact};

pub struct Database {
    conn: Connection,
}

#[derive(Debug, Clone)]
pub struct ThreadRecord {
    pub id: i64,
    pub title: String,
    pub contact_id: i64,
    pub is_group: bool,
    pub last_message_at: i64,
}

#[derive(Debug, Clone)]
pub struct AttachmentRecord {
    pub id: i64,
    pub message_id: i64,
    pub file_name: String,
    pub mime_type: String,
    pub file_size_bytes: i64,
    pub storage_path: String,
    pub sha256_hash: String,
}

impl Database {
    pub fn init<P: AsRef<Path>>(path: P, key: &str) -> Result<Self> {
        let conn = Connection::open(path)?;

        // Apply SQLCipher encryption key and security configuration
        conn.pragma_update(None, "key", key)?;
        let _ = conn.pragma_update(None, "cipher_page_size", 4096);
        let _ = conn.pragma_update(None, "kdf_iter", 256000);
        let _ = conn.pragma_update(None, "foreign_keys", "ON");

        // 1. Unified Contacts table
        conn.execute(
            "CREATE TABLE IF NOT EXISTS contacts (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                unified_id TEXT UNIQUE NOT NULL,
                primary_protocol TEXT NOT NULL,
                fallback_protocols TEXT NOT NULL DEFAULT '[]',
                created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
            )",
            [],
        )?;

        // 2. Cross-Protocol Account Mappings
        conn.execute(
            "CREATE TABLE IF NOT EXISTS mappings (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                contact_id INTEGER NOT NULL,
                protocol TEXT NOT NULL,
                platform_account_id TEXT NOT NULL,
                verified INTEGER NOT NULL DEFAULT 1,
                FOREIGN KEY(contact_id) REFERENCES contacts(id) ON DELETE CASCADE,
                UNIQUE(protocol, platform_account_id)
            )",
            [],
        )?;

        // 3. Conversation Threads (direct 1:1 or multi-party channels)
        conn.execute(
            "CREATE TABLE IF NOT EXISTS threads (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL,
                contact_id INTEGER NOT NULL,
                is_group INTEGER NOT NULL DEFAULT 0,
                last_message_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now')),
                FOREIGN KEY(contact_id) REFERENCES contacts(id) ON DELETE CASCADE
            )",
            [],
        )?;

        // 4. Unified Messages
        conn.execute(
            "CREATE TABLE IF NOT EXISTS messages (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                contact_id INTEGER NOT NULL,
                thread_id INTEGER,
                protocol TEXT NOT NULL,
                sender TEXT NOT NULL,
                recipient TEXT NOT NULL,
                content TEXT NOT NULL,
                delivery_state TEXT NOT NULL,
                timestamp INTEGER NOT NULL DEFAULT (strftime('%s', 'now')),
                is_outgoing INTEGER NOT NULL DEFAULT 1,
                FOREIGN KEY(contact_id) REFERENCES contacts(id) ON DELETE CASCADE,
                FOREIGN KEY(thread_id) REFERENCES threads(id) ON DELETE SET NULL
            )",
            [],
        )?;

        // 5b. Message reactions (parity-tier: every reference messenger has them).
        // One row per (message, emoji, author) — a reactor changing their emoji
        // removes the old row and inserts the new one via toggle_reaction.
        conn.execute(
            "CREATE TABLE IF NOT EXISTS message_reactions (
                message_id INTEGER NOT NULL,
                emoji TEXT NOT NULL,
                author TEXT NOT NULL,
                created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now')),
                PRIMARY KEY (message_id, emoji, author),
                FOREIGN KEY(message_id) REFERENCES messages(id) ON DELETE CASCADE
            )",
            [],
        )?;

        // 6. Encrypted Media Attachments
        conn.execute(
            "CREATE TABLE IF NOT EXISTS attachments (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                message_id INTEGER NOT NULL,
                file_name TEXT NOT NULL,
                mime_type TEXT NOT NULL,
                file_size_bytes INTEGER NOT NULL,
                storage_path TEXT NOT NULL,
                sha256_hash TEXT NOT NULL,
                FOREIGN KEY(message_id) REFERENCES messages(id) ON DELETE CASCADE
            )",
            [],
        )?;

        // 6. Platform Cryptographic Key & Ratchet Store
        conn.execute(
            "CREATE TABLE IF NOT EXISTS key_store (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                protocol TEXT NOT NULL,
                account_id TEXT NOT NULL,
                key_type TEXT NOT NULL,
                encrypted_key_material BLOB NOT NULL,
                updated_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now')),
                UNIQUE(protocol, account_id, key_type)
            )",
            [],
        )?;

        // 7. Sync Tokens
        conn.execute(
            "CREATE TABLE IF NOT EXISTS sync_tokens (
                platform TEXT PRIMARY KEY,
                token TEXT NOT NULL,
                updated_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
            )",
            [],
        )?;

        // 8. Payment ledger (Monero / bobcoin). Text status keeps the
        // failure reason verbatim ('failed|<reason>') so the UI can show
        // exactly what happened instead of a generic error.
        conn.execute(
            "CREATE TABLE IF NOT EXISTS payment_requests (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                thread_id INTEGER,
                counterparty TEXT NOT NULL,
                asset TEXT NOT NULL,
                amount_base INTEGER NOT NULL,
                memo TEXT,
                status TEXT NOT NULL DEFAULT 'requested',
                txid TEXT,
                created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now')),
                updated_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now')),
                FOREIGN KEY(thread_id) REFERENCES threads(id) ON DELETE SET NULL
            )",
            [],
        )?;

        // 9. Pinned conversation fast-access grid (parity tier §2.6).
        // One row per pinned thread; ordering is by pinned_at (engine truth).
        conn.execute(
            "CREATE TABLE IF NOT EXISTS thread_pins (
                thread_id INTEGER PRIMARY KEY,
                pinned_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now')),
                FOREIGN KEY(thread_id) REFERENCES threads(id) ON DELETE CASCADE
            )",
            [],
        )?;

        // 10. Per-thread disappearing-message timers (parity tier §2.3).
        // No row = keep forever. Enforcement lives in prune + read paths.
        conn.execute(
            "CREATE TABLE IF NOT EXISTS thread_ttls (
                thread_id INTEGER PRIMARY KEY,
                disappear_after_secs INTEGER NOT NULL,
                updated_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now')),
                FOREIGN KEY(thread_id) REFERENCES threads(id) ON DELETE CASCADE
            )",
            [],
        )?;

        // 11. Ephemeral 24h stories/status (parity tier §2.1/§2.3).
        // Expiry enforced on read; the surface renders only active rows.
        conn.execute(
            "CREATE TABLE IF NOT EXISTS stories (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                author TEXT NOT NULL,
                content TEXT NOT NULL,
                mime TEXT NOT NULL DEFAULT 'text/plain',
                created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now')),
                expires_at INTEGER NOT NULL
            )",
            [],
        )?;

        // Additive migrations for pre-Tier3 databases: ignore
        // "duplicate column name" (already migrated), propagate anything else.
        for ddl in [
            "ALTER TABLE messages ADD COLUMN reply_to_message_id INTEGER",
            "ALTER TABLE messages ADD COLUMN quoted_preview TEXT",
            "ALTER TABLE messages ADD COLUMN expires_at INTEGER",
        ] {
            if let Err(e) = conn.execute(ddl, []) {
                let msg = e.to_string();
                if !msg.contains("duplicate column") {
                    return Err(e.into());
                }
            }
        }

        // Indices for high-throughput queries
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_messages_contact ON messages(contact_id, timestamp)",
            [],
        )?;
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_messages_thread ON messages(thread_id, timestamp)",
            [],
        )?;
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_attachments_msg ON attachments(message_id)",
            [],
        )?;
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_messages_reply ON messages(reply_to_message_id)",
            [],
        )?;
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_messages_expires ON messages(expires_at)",
            [],
        )?;
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_stories_expires ON stories(expires_at)",
            [],
        )?;

        Ok(Self { conn })
    }

    pub fn insert_contact(
        &self,
        name: &str,
        unified_id: &str,
        primary: ProtocolKind,
        fallbacks: &[ProtocolKind],
    ) -> Result<i64> {
        let fallbacks_json = serde_json::to_string(fallbacks)?;
        self.conn.execute(
            "INSERT INTO contacts (name, unified_id, primary_protocol, fallback_protocols) VALUES (?1, ?2, ?3, ?4)",
            params![name, unified_id, primary.as_str(), fallbacks_json],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn get_contact_by_unified_id(&self, unified_id: &str) -> Result<Option<UnifiedContact>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, unified_id, primary_protocol, fallback_protocols, created_at FROM contacts WHERE unified_id = ?1",
        )?;
        let mut rows = stmt.query(params![unified_id])?;

        if let Some(row) = rows.next()? {
            let id: i64 = row.get(0)?;
            let name: String = row.get(1)?;
            let uid: String = row.get(2)?;
            let primary_str: String = row.get(3)?;
            let fallbacks_json: String = row.get(4)?;
            let created_at: i64 = row.get(5)?;

            let primary = ProtocolKind::from_str_name(&primary_str)
                .ok_or_else(|| anyhow!("Invalid protocol: {}", primary_str))?;
            let fallbacks: Vec<ProtocolKind> = serde_json::from_str(&fallbacks_json)?;

            Ok(Some(UnifiedContact {
                id,
                name,
                unified_id: uid,
                primary_protocol: primary,
                fallback_protocols: fallbacks,
                created_at,
            }))
        } else {
            Ok(None)
        }
    }

    /// All contacts, ordered by id. Used by clients to restore state on launch.
    pub fn list_contacts(&self) -> Result<Vec<UnifiedContact>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, unified_id, primary_protocol, fallback_protocols, created_at FROM contacts ORDER BY id ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            let primary_str: String = row.get(3)?;
            let fallbacks_json: String = row.get(4)?;
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                primary_str,
                fallbacks_json,
                row.get::<_, i64>(5)?,
            ))
        })?;
        let mut contacts = Vec::new();
        for r in rows {
            let (id, name, unified_id, primary_str, fallbacks_json, created_at) = r?;
            let primary = ProtocolKind::from_str_name(&primary_str)
                .ok_or_else(|| anyhow!("Invalid protocol: {}", primary_str))?;
            let fallbacks: Vec<ProtocolKind> = serde_json::from_str(&fallbacks_json)?;
            contacts.push(UnifiedContact { id, name, unified_id, primary_protocol: primary, fallback_protocols: fallbacks, created_at });
        }
        Ok(contacts)
    }

    /// Returns the first direct (non-group) thread for a contact, creating it
    /// on first use so clients do not accumulate duplicate threads per send.
    pub fn get_or_create_direct_thread(&self, contact_id: i64, title: &str) -> Result<i64> {
        let mut stmt = self.conn.prepare(
            "SELECT id FROM threads WHERE contact_id = ?1 AND is_group = 0 ORDER BY id ASC LIMIT 1",
        )?;
        let mut rows = stmt.query(params![contact_id])?;
        if let Some(row) = rows.next()? {
            return Ok(row.get(0)?);
        }
        drop(rows);
        drop(stmt);
        self.insert_thread(title, contact_id, false)
    }

    pub fn insert_thread(&self, title: &str, contact_id: i64, is_group: bool) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO threads (title, contact_id, is_group) VALUES (?1, ?2, ?3)",
            params![title, contact_id, if is_group { 1 } else { 0 }],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn record_message(
        &self,
        contact_id: i64,
        protocol: ProtocolKind,
        sender: &str,
        recipient: &str,
        content: &str,
        is_outgoing: bool,
    ) -> Result<i64> {
        let state_str = DeliveryState::Sent.as_str();
        self.conn.execute(
            "INSERT INTO messages (contact_id, protocol, sender, recipient, content, delivery_state, is_outgoing) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![contact_id, protocol.as_str(), sender, recipient, content, state_str, if is_outgoing { 1 } else { 0 }],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn record_message_with_thread(
        &self,
        contact_id: i64,
        thread_id: i64,
        protocol: ProtocolKind,
        sender: &str,
        recipient: &str,
        content: &str,
        is_outgoing: bool,
    ) -> Result<i64> {
        let state_str = DeliveryState::Sent.as_str();
        // Disappearing-timer inheritance: a thread TTL stamps new rows with
        // expires_at; otherwise the row keeps NULL (keep forever).
        let expires_at: Option<i64> = self
            .get_thread_ttl(thread_id).ok().flatten()
            .map(|t| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs() as i64 + t.disappear_after_secs);
        self.conn.execute(
            "INSERT INTO messages (contact_id, thread_id, protocol, sender, recipient, content, delivery_state, is_outgoing, expires_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![contact_id, thread_id, protocol.as_str(), sender, recipient, content, state_str, if is_outgoing { 1 } else { 0 }, expires_at],
        )?;
        let msg_id = self.conn.last_insert_rowid();

        // Update thread timestamp
        let _ = self.conn.execute(
            "UPDATE threads SET last_message_at = (strftime('%s', 'now')) WHERE id = ?1",
            params![thread_id],
        );

        Ok(msg_id)
    }

    pub fn insert_attachment(
        &self,
        message_id: i64,
        file_name: &str,
        mime_type: &str,
        file_size_bytes: i64,
        storage_path: &str,
        sha256_hash: &str,
    ) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO attachments (message_id, file_name, mime_type, file_size_bytes, storage_path, sha256_hash) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![message_id, file_name, mime_type, file_size_bytes, storage_path, sha256_hash],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Recent attachments with the recipient of their parent message,
    /// newest first. Used to restore attachment history on launch.
    pub fn list_recent_attachments(&self, limit: usize) -> Result<Vec<(AttachmentRecord, String)>> {
        let mut stmt = self.conn.prepare(
            "SELECT a.id, a.message_id, a.file_name, a.mime_type, a.file_size_bytes, a.storage_path, a.sha256_hash, m.recipient \
             FROM attachments a JOIN messages m ON m.id = a.message_id ORDER BY a.id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            Ok((
                AttachmentRecord {
                    id: row.get(0)?,
                    message_id: row.get(1)?,
                    file_name: row.get(2)?,
                    mime_type: row.get(3)?,
                    file_size_bytes: row.get(4)?,
                    storage_path: row.get(5)?,
                    sha256_hash: row.get(6)?,
                },
                row.get::<_, String>(7)?,
            ))
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn save_key_material(
        &self,
        protocol: &str,
        account_id: &str,
        key_type: &str,
        key_bytes: &[u8],
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO key_store (protocol, account_id, key_type, encrypted_key_material) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(protocol, account_id, key_type) DO UPDATE SET encrypted_key_material = excluded.encrypted_key_material, updated_at = (strftime('%s', 'now'))",
            params![protocol, account_id, key_type, key_bytes],
        )?;
        Ok(())
    }

    pub fn get_key_material(
        &self,
        protocol: &str,
        account_id: &str,
        key_type: &str,
    ) -> Result<Option<Vec<u8>>> {
        let mut stmt = self.conn.prepare(
            "SELECT encrypted_key_material FROM key_store WHERE protocol = ?1 AND account_id = ?2 AND key_type = ?3",
        )?;
        let mut rows = stmt.query(params![protocol, account_id, key_type])?;
        if let Some(row) = rows.next()? {
            Ok(Some(row.get(0)?))
        } else {
            Ok(None)
        }
    }

    pub fn update_delivery_state(&self, message_id: i64, state: &DeliveryState) -> Result<()> {
        let state_str = match state {
            DeliveryState::Queued => "Queued".to_string(),
            DeliveryState::Sent => "Sent".to_string(),
            DeliveryState::Delivered => "Delivered".to_string(),
            DeliveryState::Read => "Read".to_string(),
            DeliveryState::Failed(reason) => format!("Failed: {}", reason),
            DeliveryState::FallbackTriggered { from, to, reason } => {
                format!("Fallback: {} -> {} ({})", from.as_str(), to.as_str(), reason)
            }
        };

        self.conn.execute(
            "UPDATE messages SET delivery_state = ?1 WHERE id = ?2",
            params![state_str, message_id],
        )?;
        Ok(())
    }

    /// Toggles an emoji reaction on a message. Returns true when the reaction
    /// was added, false when it was removed (second tap un-reacts, matching
    /// the reference messengers). Idempotent per (message, emoji, author).
    pub fn toggle_reaction(&self, message_id: i64, emoji: &str, author: &str) -> Result<bool> {
        let existing = self.conn.execute(
            "DELETE FROM message_reactions WHERE message_id = ?1 AND emoji = ?2 AND author = ?3",
            params![message_id, emoji, author],
        )?;
        if existing > 0 {
            return Ok(false); // un-reacted
        }
        self.conn.execute(
            "INSERT INTO message_reactions (message_id, emoji, author) VALUES (?1, ?2, ?3)",
            params![message_id, emoji, author],
        )?;
        Ok(true)
    }

    /// All reactions on one message, ordered for stable UI rendering.
    pub fn get_reactions(&self, message_id: i64) -> Result<Vec<crate::models::MessageReaction>> {
        let mut stmt = self.conn.prepare(
            "SELECT emoji, author FROM message_reactions WHERE message_id = ?1 ORDER BY created_at ASC, emoji ASC",
        )?;
        let rows = stmt.query_map(params![message_id], |row| {
            Ok(crate::models::MessageReaction {
                emoji: row.get(0)?,
                author: row.get(1)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_conversation_history(&self, contact_id: i64, limit: usize) -> Result<Vec<ConversationMessage>> {
        let _ = self.prune_expired_messages();
        let mut stmt = self.conn.prepare(
            "SELECT id, contact_id, protocol, sender, recipient, content, delivery_state, timestamp, is_outgoing,
                    reply_to_message_id, quoted_preview, expires_at
             FROM messages WHERE contact_id = ?1 ORDER BY timestamp ASC, id ASC LIMIT ?2",
        )?;

        let rows = stmt.query_map(params![contact_id, limit as i64], |row| {
            let id: i64 = row.get(0)?;
            let contact_id: i64 = row.get(1)?;
            let proto_str: String = row.get(2)?;
            let sender: String = row.get(3)?;
            let recipient: String = row.get(4)?;
            let content: String = row.get(5)?;
            let state_str: String = row.get(6)?;
            let timestamp: i64 = row.get(7)?;
            let is_outgoing: i64 = row.get(8)?;
            let reply_to_message_id: Option<i64> = row.get(9)?;
            let quoted_preview: Option<String> = row.get(10)?;
            let expires_at: Option<i64> = row.get(11)?;

            let protocol = ProtocolKind::from_str_name(&proto_str).unwrap_or(ProtocolKind::Signal);
            let state = match state_str.as_str() {
                "Queued" => DeliveryState::Queued,
                "Sent" => DeliveryState::Sent,
                "Delivered" => DeliveryState::Delivered,
                "Read" => DeliveryState::Read,
                s if s.starts_with("Failed:") => DeliveryState::Failed(s.trim_start_matches("Failed: ").to_string()),
                _ => DeliveryState::Delivered,
            };

            Ok(ConversationMessage {
                id,
                contact_id,
                protocol,
                sender,
                recipient,
                content,
                state,
                timestamp,
                is_outgoing: is_outgoing == 1,
                reactions: Vec::new(), // filled below in one pass
                reply_to_message_id,
                quoted_preview,
                expires_at,
            })
        })?;

        let mut msgs = Vec::new();
        for r in rows {
            msgs.push(r?);
        }
        // Attach reactions per message. N+1 here is bounded by `limit` (500 in
        // practice) and the table is keyed on message_id — a JOIN would
        // duplicate rows for multi-reaction messages and complicate ordering.
        for m in &mut msgs {
            m.reactions = self.get_reactions(m.id)?;
        }
        Ok(msgs)
    }

    /// Attach a reply link: `message_id` answers `reply_to`. Captures a
    /// quoted preview of the parent at reply time so the thread pane stays
    /// readable even after TTL pruning. Errors when either row is missing.
    pub fn set_message_reply(&self, message_id: i64, reply_to: i64) -> Result<()> {
        if message_id == reply_to {
            return Err(anyhow!("message {message_id} cannot reply to itself"));
        }
        let parent: Option<String> = self.conn.query_row(
            "SELECT content FROM messages WHERE id = ?1",
            params![reply_to],
            |row| row.get(0),
        ).map_err(|_| anyhow::anyhow!("parent message {reply_to} not found"))?;
        let parent = parent.ok_or_else(|| anyhow::anyhow!("parent message {reply_to} not found"))?;
        let preview: String = parent.chars().take(140).collect();
        let changed = self.conn.execute(
            "UPDATE messages SET reply_to_message_id = ?1, quoted_preview = ?2 WHERE id = ?3",
            params![reply_to, preview, message_id],
        )?;
        if changed == 0 {
            return Err(anyhow::anyhow!("message {message_id} not found"));
        }
        Ok(())
    }

    /// Direct replies to one message, oldest first. TTL-pruned first so the
    /// thread pane never shows expired rows.
    pub fn get_thread_replies(&self, parent_id: i64) -> Result<Vec<ConversationMessage>> {
        let _ = self.prune_expired_messages();
        let mut stmt = self.conn.prepare(
            "SELECT id, contact_id, protocol, sender, recipient, content, delivery_state, timestamp, is_outgoing,
                    reply_to_message_id, quoted_preview, expires_at
             FROM messages WHERE reply_to_message_id = ?1 ORDER BY timestamp ASC, id ASC",
        )?;
        let rows = stmt.query_map(params![parent_id], |row| {
            let proto_str: String = row.get(2)?;
            let state_str: String = row.get(6)?;
            let protocol = ProtocolKind::from_str_name(&proto_str).unwrap_or(ProtocolKind::Signal);
            let state = match state_str.as_str() {
                "Queued" => DeliveryState::Queued,
                "Sent" => DeliveryState::Sent,
                "Delivered" => DeliveryState::Delivered,
                "Read" => DeliveryState::Read,
                s if s.starts_with("Failed:") => DeliveryState::Failed(s.trim_start_matches("Failed: ").to_string()),
                _ => DeliveryState::Delivered,
            };
            Ok(ConversationMessage {
                id: row.get(0)?,
                contact_id: row.get(1)?,
                protocol,
                sender: row.get(3)?,
                recipient: row.get(4)?,
                content: row.get(5)?,
                state,
                timestamp: row.get(7)?,
                is_outgoing: row.get::<_, i64>(8)? == 1,
                reactions: Vec::new(),
                reply_to_message_id: row.get(9)?,
                quoted_preview: row.get(10)?,
                expires_at: row.get(11)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        for m in &mut out {
            m.reactions = self.get_reactions(m.id)?;
        }
        Ok(out)
    }

    /// Pin a thread for the fast-access grid. Idempotent (re-pin refreshes
    /// the timestamp so the grid order reflects the latest pin action).
    pub fn set_thread_pin(&self, thread_id: i64, pinned: bool) -> Result<()> {
        if pinned {
            // Millisecond clock: two pins in the same second must still order
            // most-recently-first. Second-resolution `strftime('%s','now')`
            // ties and falls back to thread_id ASC, hiding the latest pin.
            let now_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);
            // Strictly monotonic: same-millisecond pins must still order.
            let max_ms: i64 = self.conn.query_row(
                "SELECT COALESCE(MAX(pinned_at), 0) FROM thread_pins",
                [],
                |row| row.get(0),
            ).unwrap_or(0);
            let stamp = now_ms.max(max_ms + 1);
            self.conn.execute(
                "INSERT INTO thread_pins (thread_id, pinned_at) VALUES (?1, ?2)
                 ON CONFLICT(thread_id) DO UPDATE SET pinned_at = excluded.pinned_at",
                params![thread_id, stamp],
            )?;
        } else {
            self.conn.execute("DELETE FROM thread_pins WHERE thread_id = ?1", params![thread_id])?;
        }
        Ok(())
    }

    /// Pinned threads, most-recently-pinned first (the grid order).
    pub fn list_pinned_threads(&self) -> Result<Vec<crate::models::ThreadPin>> {
        let mut stmt = self.conn.prepare("SELECT thread_id, pinned_at FROM thread_pins ORDER BY pinned_at DESC, thread_id ASC")?;
        let rows = stmt.query_map([], |row| {
            Ok(crate::models::ThreadPin { thread_id: row.get(0)?, pinned_at: row.get(1)? })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    /// Set (or clear with `None`) a thread's disappearing-message timer.
    /// Non-positive values clear the timer. Future messages in the thread
    /// inherit `now + secs` as `expires_at`; existing rows are untouched
    /// (a timer change never rewrites history).
    pub fn set_thread_ttl(&self, thread_id: i64, disappear_after_secs: Option<i64>) -> Result<()> {
        match disappear_after_secs {
            Some(secs) if secs > 0 => {
                self.conn.execute(
                    "INSERT INTO thread_ttls (thread_id, disappear_after_secs) VALUES (?1, ?2)
                     ON CONFLICT(thread_id) DO UPDATE SET disappear_after_secs = excluded.disappear_after_secs, updated_at = strftime('%s', 'now')",
                    params![thread_id, secs],
                )?;
            }
            _ => {
                self.conn.execute("DELETE FROM thread_ttls WHERE thread_id = ?1", params![thread_id])?;
            }
        }
        Ok(())
    }

    pub fn get_thread_ttl(&self, thread_id: i64) -> Result<Option<crate::models::ThreadTtl>> {
        let mut stmt = self.conn.prepare("SELECT thread_id, disappear_after_secs FROM thread_ttls WHERE thread_id = ?1")?;
        let mut rows = stmt.query(params![thread_id])?;
        if let Some(row) = rows.next()? {
            Ok(Some(crate::models::ThreadTtl { thread_id: row.get(0)?, disappear_after_secs: row.get(1)? }))
        } else {
            Ok(None)
        }
    }

    /// Delete rows whose `expires_at` has passed. Returns the pruned count.
    /// Called on every history read + explicitly by the TTL RPC.
    pub fn prune_expired_messages(&self) -> Result<usize> {
        let now: i64 = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs() as i64;
        let n = self.conn.execute("DELETE FROM messages WHERE expires_at IS NOT NULL AND expires_at <= ?1", params![now])?;
        Ok(n)
    }

    /// Post an ephemeral story (default 24h). Empty content is rejected.
    pub fn create_story(&self, author: &str, content: &str, mime: Option<&str>, ttl_secs: Option<i64>) -> Result<i64> {
        if content.trim().is_empty() {
            return Err(anyhow::anyhow!("story content must not be empty"));
        }
        if author.trim().is_empty() {
            return Err(anyhow::anyhow!("story author must not be empty"));
        }
        let ttl = ttl_secs.unwrap_or(86_400);
        if ttl <= 0 {
            return Err(anyhow::anyhow!("story ttl must be positive"));
        }
        let now: i64 = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs() as i64;
        self.conn.execute(
            "INSERT INTO stories (author, content, mime, created_at, expires_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![author, content, mime.unwrap_or("text/plain"), now, now + ttl],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Active (unexpired) stories, newest first. Prunes expired rows first
    /// so the surface can render exactly what this returns.
    pub fn list_active_stories(&self) -> Result<Vec<crate::models::StoryPost>> {
        let now: i64 = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs() as i64;
        let _ = self.conn.execute("DELETE FROM stories WHERE expires_at <= ?1", params![now]);
        let mut stmt = self.conn.prepare("SELECT id, author, content, mime, created_at, expires_at FROM stories ORDER BY created_at DESC, id DESC")?;
        let rows = stmt.query_map([], |row| {
            Ok(crate::models::StoryPost {
                id: row.get(0)?,
                author: row.get(1)?,
                content: row.get(2)?,
                mime: row.get(3)?,
                created_at: row.get(4)?,
                expires_at: row.get(5)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn set_sync_token(&self, platform: &str, token: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO sync_tokens (platform, token) VALUES (?1, ?2)
             ON CONFLICT(platform) DO UPDATE SET token = excluded.token, updated_at = strftime('%s', 'now')",
            params![platform, token],
        )?;
        Ok(())
    }

    pub fn get_sync_token(&self, platform: &str) -> Result<Option<String>> {
        let mut stmt = self.conn.prepare("SELECT token FROM sync_tokens WHERE platform = ?1")?;
        let mut rows = stmt.query(params![platform])?;
        if let Some(row) = rows.next()? {
            Ok(Some(row.get(0)?))
        } else {
            Ok(None)
        }
    }

    /// Insert a payment ledger row. `status` is stored via
    /// `PaymentStatus::to_db` so failure reasons survive persistence.
    pub fn insert_payment(
        &self,
        thread_id: Option<i64>,
        counterparty: &str,
        asset: crate::payments::Asset,
        amount_base: u64,
        memo: Option<&str>,
        status: &crate::payments::PaymentStatus,
        txid: Option<&str>,
    ) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO payment_requests (thread_id, counterparty, asset, amount_base, memo, status, txid)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                thread_id,
                counterparty,
                asset.as_db_str(),
                amount_base as i64,
                memo,
                status.to_db(),
                txid,
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Update a payment's status and (optionally) its txid. Keeps
    /// `updated_at` fresh for ordering in the UI.
    pub fn update_payment_status(
        &self,
        id: i64,
        status: &crate::payments::PaymentStatus,
        txid: Option<&str>,
    ) -> Result<()> {
        self.conn.execute(
            "UPDATE payment_requests SET status = ?1, txid = COALESCE(?2, txid), updated_at = strftime('%s', 'now') WHERE id = ?3",
            params![status.to_db(), txid, id],
        )?;
        Ok(())
    }

    /// List payments, newest first. `thread_id = None` lists everything.
    pub fn list_payments(&self, thread_id: Option<i64>) -> Result<Vec<crate::payments::PaymentRecord>> {
        use crate::payments::{PaymentRecord, PaymentStatus};
        let mut stmt = self.conn.prepare(
            "SELECT id, thread_id, counterparty, asset, amount_base, memo, status, txid, created_at, updated_at
             FROM payment_requests
             WHERE (?1 IS NULL OR thread_id = ?1)
             ORDER BY id DESC",
        )?;
        let rows = stmt.query_map(params![thread_id], |row| {
            Ok(PaymentRecord {
                id: row.get(0)?,
                thread_id: row.get(1)?,
                counterparty: row.get(2)?,
                asset: crate::payments::Asset::from_db_str(&row.get::<_, String>(3)?).ok_or_else(|| {
                    // Unknown asset text is rejected, never silently mapped
                    // onto a different asset.
                    rusqlite::Error::InvalidParameterName(format!(
                        "unknown asset in payment_requests row {}",
                        row.get::<_, i64>(0).unwrap_or(-1)
                    ))
                })?,
                amount_base: row.get::<_, i64>(4)? as u64,
                memo: row.get(5)?,
                status: PaymentStatus::from_db(&row.get::<_, String>(6)?),
                txid: row.get(7)?,
                created_at: row.get(8)?,
                updated_at: row.get(9)?,
            })
        })?;
        let mut payments = Vec::new();
        for r in rows {
            payments.push(r?);
        }
        Ok(payments)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn test_database_initialization() {
        let db_path = "test_init.db";
        let _ = fs::remove_file(db_path);

        let db = Database::init(db_path, "test_key").expect("Failed to init db");
        let id = db.insert_contact("Alice", "alice_unified_1", ProtocolKind::Signal, &[ProtocolKind::Matrix])
            .expect("Failed to insert contact");
        assert_eq!(id, 1);

        let c = db.get_contact_by_unified_id("alice_unified_1").unwrap().unwrap();
        assert_eq!(c.name, "Alice");
        assert_eq!(c.primary_protocol, ProtocolKind::Signal);
        assert_eq!(c.fallback_protocols, vec![ProtocolKind::Matrix]);

        let _ = fs::remove_file(db_path);
    }

    #[test]
    fn test_threads_and_attachments() {
        let db_path = "test_threads.db";
        let _ = fs::remove_file(db_path);

        let db = Database::init(db_path, "secret_key").expect("Failed to init db");
        let contact_id = db.insert_contact("Charlie", "charlie_1", ProtocolKind::Discord, &[]).unwrap();
        let thread_id = db.insert_thread("Direct Channel", contact_id, false).unwrap();
        assert_eq!(thread_id, 1);

        let msg_id = db.record_message_with_thread(
            contact_id,
            thread_id,
            ProtocolKind::Discord,
            "Me",
            "Charlie",
            "See attached encrypted report.",
            true,
        ).unwrap();
        assert_eq!(msg_id, 1);

        let attach_id = db.insert_attachment(
            msg_id,
            "report.pdf",
            "application/pdf",
            1048576,
            "/vault/encrypted/report.pdf.enc",
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        ).unwrap();
        assert_eq!(attach_id, 1);

        // Recent-attachments listing joins back to the parent recipient.
        let recent = db.list_recent_attachments(10).unwrap();
        assert_eq!(recent.len(), 1);
        assert_eq!(recent[0].0.file_name, "report.pdf");
        assert_eq!(recent[0].1, "Charlie");
        assert!(db.list_recent_attachments(0).unwrap().is_empty());

        let _ = fs::remove_file(db_path);
    }

    #[test]
    fn test_key_store_operations() {
        let db_path = "test_keys.db";
        let _ = fs::remove_file(db_path);

        let db = Database::init(db_path, "secret_key").expect("Failed to init db");
        let key_data = vec![1, 2, 3, 4, 5, 42];
        db.save_key_material("Signal", "+15550199", "identity_ratchet", &key_data).unwrap();

        let retrieved = db.get_key_material("Signal", "+15550199", "identity_ratchet").unwrap();
        assert_eq!(retrieved, Some(key_data.clone()));

        // Update key material
        let new_key = vec![9, 8, 7];
        db.save_key_material("Signal", "+15550199", "identity_ratchet", &new_key).unwrap();
        let updated = db.get_key_material("Signal", "+15550199", "identity_ratchet").unwrap();
        assert_eq!(updated, Some(new_key));

        let _ = fs::remove_file(db_path);
    }

    #[test]
    fn test_message_history_and_state_updates() {
        let db_path = "test_msgs.db";
        let _ = fs::remove_file(db_path);

        let db = Database::init(db_path, "test_key").expect("Failed to init db");
        let contact_id = db.insert_contact("Bob", "bob_unified_1", ProtocolKind::Matrix, &[])
            .unwrap();

        let msg_id = db.record_message(contact_id, ProtocolKind::Matrix, "Bob", "Me", "Hello world!", false)
            .unwrap();
        assert_eq!(msg_id, 1);

        db.update_delivery_state(msg_id, &DeliveryState::Read).unwrap();

        let history = db.get_conversation_history(contact_id, 10).unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].content, "Hello world!");
        assert!(!history[0].is_outgoing);

        let _ = fs::remove_file(db_path);
    }

    #[test]
    fn test_message_reactions_toggle_and_history() {
        let db_path = "test_reactions.db";
        let _ = fs::remove_file(db_path);

        let db = Database::init(db_path, "test_key").expect("Failed to init db");
        let contact_id = db.insert_contact("Bob", "bob_unified_1", ProtocolKind::Signal, &[]).unwrap();
        let msg_id = db.record_message(contact_id, ProtocolKind::Signal, "Bob", "Me", "React to me", false).unwrap();

        // First tap adds, second tap removes (parity semantics in every
        // reference messenger).
        assert!(db.toggle_reaction(msg_id, "👍", "local_user").unwrap());
        assert!(!db.toggle_reaction(msg_id, "👍", "local_user").unwrap());
        assert!(db.get_reactions(msg_id).unwrap().is_empty());

        // Distinct emoji and distinct authors are independent rows.
        assert!(db.toggle_reaction(msg_id, "👍", "local_user").unwrap());
        assert!(db.toggle_reaction(msg_id, "👍", "bob_unified_1").unwrap());
        assert!(db.toggle_reaction(msg_id, "🎉", "local_user").unwrap());
        let reactions = db.get_reactions(msg_id).unwrap();
        assert_eq!(reactions.len(), 3);

        // History carries the reactions to the UI.
        let history = db.get_conversation_history(contact_id, 10).unwrap();
        assert_eq!(history[0].reactions.len(), 3);

        let _ = fs::remove_file(db_path);
    }

    #[test]
    fn test_list_contacts_and_direct_thread_reuse() {
        let db_path = "test_list.db";
        let _ = fs::remove_file(db_path);
        let db = Database::init(db_path, "test_key").unwrap();
        assert!(db.list_contacts().unwrap().is_empty());
        let a = db.insert_contact("Alice", "alice_1", ProtocolKind::Signal, &[ProtocolKind::Matrix]).unwrap();
        let b = db.insert_contact("Bob", "bob_1", ProtocolKind::Matrix, &[]).unwrap();
        let listed = db.list_contacts().unwrap();
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].id, a);
        assert_eq!(listed[1].id, b);
        assert_eq!(listed[0].fallback_protocols, vec![ProtocolKind::Matrix]);
        // Direct thread is created once and reused.
        let t1 = db.get_or_create_direct_thread(a, "Alice").unwrap();
        let t2 = db.get_or_create_direct_thread(a, "Alice").unwrap();
        assert_eq!(t1, t2);
        let _ = fs::remove_file(db_path);
    }

    #[test]
    fn test_sync_token_upsert() {
        let db_path = "test_tokens.db";
        let _ = fs::remove_file(db_path);

        let db = Database::init(db_path, "test_key").expect("Failed to init db");
        db.set_sync_token("Matrix", "token_v1").unwrap();
        assert_eq!(db.get_sync_token("Matrix").unwrap(), Some("token_v1".to_string()));

        db.set_sync_token("Matrix", "token_v2").unwrap();
        assert_eq!(db.get_sync_token("Matrix").unwrap(), Some("token_v2".to_string()));

        let _ = fs::remove_file(db_path);
    }

    #[test]
    fn test_thread_replies_quote_and_list() {
        let db_path = "test_threads_reply.db";
        let _ = fs::remove_file(db_path);
        let db = Database::init(db_path, "test_key").unwrap();
        let contact = db.insert_contact("Alice", "alice_t1", ProtocolKind::Signal, &[]).unwrap();
        let parent = db.record_message(contact, ProtocolKind::Signal, "Alice", "Me", "parent message here", false).unwrap();
        let child = db.record_message(contact, ProtocolKind::Signal, "Me", "Alice", "child answers", true).unwrap();
        db.set_message_reply(child, parent).unwrap();
        let replies = db.get_thread_replies(parent).unwrap();
        assert_eq!(replies.len(), 1);
        assert_eq!(replies[0].id, child);
        assert_eq!(replies[0].reply_to_message_id, Some(parent));
        assert!(replies[0].quoted_preview.as_deref().unwrap_or("").contains("parent"));
        // Self-reply is rejected, missing rows error.
        assert!(db.set_message_reply(parent, parent).is_err());
        let _ = fs::remove_file(db_path);
    }

    #[test]
    fn test_thread_pins_order() {
        let db_path = "test_pins.db";
        let _ = fs::remove_file(db_path);
        let db = Database::init(db_path, "test_key").unwrap();
        let contact = db.insert_contact("Bob", "bob_pins", ProtocolKind::Matrix, &[]).unwrap();
        let t1 = db.insert_thread("t1", contact, false).unwrap();
        let t2 = db.insert_thread("t2", contact, false).unwrap();
        db.set_thread_pin(t1, true).unwrap();
        db.set_thread_pin(t2, true).unwrap();
        let pins = db.list_pinned_threads().unwrap();
        assert_eq!(pins.len(), 2);
        // Most-recently-pinned first.
        assert_eq!(pins[0].thread_id, t2);
        db.set_thread_pin(t2, false).unwrap();
        assert_eq!(db.list_pinned_threads().unwrap().len(), 1);
        let _ = fs::remove_file(db_path);
    }

    #[test]
    fn test_thread_ttl_prunes_expired() {
        let db_path = "test_ttl.db";
        let _ = fs::remove_file(db_path);
        let db = Database::init(db_path, "test_key").unwrap();
        let contact = db.insert_contact("Cara", "cara_ttl", ProtocolKind::Signal, &[]).unwrap();
        let thread = db.insert_thread("direct", contact, false).unwrap();
        db.set_thread_ttl(thread, Some(3600)).unwrap();
        assert_eq!(db.get_thread_ttl(thread).unwrap().unwrap().disappear_after_secs, 3600);
        // New rows inherit expires_at.
        let contact2 = db.insert_contact("Cara2", "cara_ttl2", ProtocolKind::Signal, &[]).unwrap();
        let thread2 = db.insert_thread("direct2", contact2, false).unwrap();
        db.set_thread_ttl(thread2, Some(3600)).unwrap();
        let m = db.record_message_with_thread(contact2, thread2, ProtocolKind::Signal, "Me", "Cara2", "ephemeral hi", true).unwrap();
        let hist = db.get_conversation_history(contact2, 10).unwrap();
        assert!(hist.iter().any(|x| x.id == m && x.expires_at.is_some()));
        // Expired rows prune.
        db.conn.execute("UPDATE messages SET expires_at = 1 WHERE id = ?1", rusqlite::params![m]).unwrap();
        assert_eq!(db.prune_expired_messages().unwrap(), 1);
        assert!(db.get_conversation_history(contact2, 10).unwrap().iter().all(|x| x.id != m));
        db.set_thread_ttl(thread2, None).unwrap();
        assert!(db.get_thread_ttl(thread2).unwrap().is_none());
        let _ = fs::remove_file(db_path);
    }

    #[test]
    fn test_stories_create_and_expiry() {
        let db_path = "test_stories.db";
        let _ = fs::remove_file(db_path);
        let db = Database::init(db_path, "test_key").unwrap();
        assert!(db.create_story("alice", "   ", None, None).is_err());
        let id = db.create_story("alice", "hello 24h", None, Some(86_400)).unwrap();
        let active = db.list_active_stories().unwrap();
        assert!(active.iter().any(|s| s.id == id));
        // Expire it manually; next read prunes.
        db.conn.execute("UPDATE stories SET expires_at = 1 WHERE id = ?1", rusqlite::params![id]).unwrap();
        assert!(db.list_active_stories().unwrap().iter().all(|s| s.id != id));
        let _ = fs::remove_file(db_path);
    }
}
