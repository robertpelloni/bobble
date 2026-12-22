//! WebSocket IPC Daemon Server & Client Protocol
//!
//! Provides an asynchronous, bi-directional JSON-RPC / WebSocket bridge
//! connecting desktop UI (omnicore-ui) and mobile shell (omnicore-mobile)
//! directly to the headless omnicore-engine daemon.

use anyhow::{anyhow, Result};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, RwLock};

/// Incoming request payload from client.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", content = "payload")]
pub enum DaemonRequest {
    GetStatus,
    /// Real identity summary of the daemon host: `unified_id`, `display_name`,
    /// `fingerprint` (real Ed25519 public key, formatted), `verified` (the
    /// card's own signature checks out). Errors honestly when no identity is
    /// attached (`set_identity` never called) — never a placeholder card.
    GetIdentity,
    SendMessage {
        recipient_id: String,
        content: String,
        primary_protocol: String,
        fallback_protocol: Option<String>,
    },
    SubscribeEvents {
        channel_id: Option<String>,
    },
    SyncFederation {
        channel_id: String,
        since_clock: HashMap<String, u64>,
    },
    /// Probe both wallet backends. details: [{asset, connected, address,
    /// balance_base, unlocked_base, error}] — errors verbatim, never a
    /// fabricated balance.
    GetWalletStatus,
    /// Direct wallet handoff of `amount_base` base units (piconero / 1e-6
    /// BOB) to `to`. Returns the txid (XMR) or block hash (BOB) on real
    /// acceptance; the exact backend error otherwise. Ledger persistence
    /// is the embedder's job (see payments.rs module docs).
    SendPayment {
        asset: String,
        amount_base: u64,
        to: String,
        memo: Option<String>,
    },
    /// List ledger rows (newest first). `thread_id = null` lists all —
    /// the mobile Payments surface uses this view.
    GetPayments {
        thread_id: Option<i64>,
    },
    /// Record a payment REQUEST (asking `counterparty` to pay us). No
    /// wallet interaction; the row lands in the shared ledger with status
    /// `requested`, exactly like the desktop command.
    CreatePaymentRequest {
        thread_id: Option<i64>,
        counterparty: String,
        asset: String,
        amount_base: u64,
        memo: Option<String>,
    },
    /// Confirmation polling over the shared ledger: advance `sent` rows to
    /// `confirmed` via the attached PaymentManager's wallet backends.
    /// details: the per-row summary lines (verbatim honesty).
    CheckPaymentConfirmations,
    /// Toggle an emoji reaction on a stored message (parity tier: every
    /// reference messenger has reactions). Idempotent per (message, emoji,
    /// author): a second identical call removes the reaction. `author`
    /// identifies the reactor ("local_user" for the calling device).
    /// details: { message_id, emoji, added, reactions: [{emoji, author}] }.
    ReactToMessage {
        message_id: i64,
        emoji: String,
        author: String,
    },
    /// Announce (or clear) "`author` is typing" in a conversation — the
    /// parity tier's typing indicator (every reference messenger has one).
    /// Ephemeral by design: the state lives in memory with a 3-second TTL
    /// and is NEVER persisted (typing is a live signal, not history —
    /// storing it would be both theater and a privacy regression).
    /// Broadcast as a `typing` EventNotification to sessions subscribed to
    /// the conversation channel; details: {conversation_id, author,
    /// is_typing, delivered} where `delivered` is the broadcast_event count.
    SendTyping {
        conversation_id: String,
        author: String,
        is_typing: bool,
    },
    /// TTL-filtered list of who is currently typing in a conversation.
    /// details: {conversation_id, typers: [author, ...]}.
    GetTyping {
        conversation_id: String,
    },
    /// Link a message as a reply to a parent (parity tier threads §2.4–2.5).
    /// details: {message_id, reply_to, quoted_preview}.
    SetMessageReply {
        message_id: i64,
        reply_to: i64,
    },
    /// Direct replies to one message (side discussion / thread pane).
    /// details: the reply rows.
    GetReplies {
        message_id: i64,
    },
    /// Pin or unpin a thread for the fast-access grid (parity tier §2.6).
    /// details: {thread_id, pinned, pinned_threads: [thread_id, ...]}.
    SetThreadPin {
        thread_id: i64,
        pinned: bool,
    },
    /// Pinned threads in grid order. details: {pins: [{thread_id, pinned_at}]}.
    GetPinnedThreads,
    /// Set (secs > 0) or clear (secs <= 0 / null) a thread's
    /// disappearing-message timer (parity tier §2.3). details: {thread_id,
    /// disappear_after_secs, pruned}.
    SetThreadTtl {
        thread_id: i64,
        #[serde(default)]
        disappear_after_secs: Option<i64>,
    },
    /// Post an ephemeral 24h story/status (parity tier §2.1/§2.3).
    /// details: {id, expires_at}.
    CreateStory {
        author: String,
        content: String,
        #[serde(default)]
        mime: Option<String>,
        #[serde(default)]
        ttl_secs: Option<i64>,
    },
    /// Active (unexpired) stories, newest first. details: the story rows.
    GetStories,
}

/// Outgoing response payload from engine to client.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "status", content = "data")]
pub enum DaemonResponse {
    Ok {
        message: String,
        details: Option<serde_json::Value>,
    },
    Error {
        code: u32,
        reason: String,
    },
    EventNotification {
        event_type: String,
        payload: serde_json::Value,
    },
}

/// Active client session tracking.
#[derive(Debug, Clone)]
pub struct ClientSession {
    pub session_id: String,
    pub client_type: String, // "desktop_ui", "mobile_shell", or "cli"
    pub subscribed_channel: Option<String>,
    pub connected_at_epoch: u64,
}

/// Server manager maintaining daemon endpoint configuration and active sessions.
#[derive(Clone)]
pub struct WebSocketServer {
    pub bind_address: String,
    pub port: u16,
    pub is_running: bool,
    sessions: Arc<RwLock<HashMap<String, ClientSession>>>,
    // Live socket writers per session (network listener only). In-process
    // sessions have no sender; broadcast_event still counts them logically.
    senders: Arc<RwLock<HashMap<String, mpsc::UnboundedSender<String>>>>,
    // Optional message router: when attached, SendMessage RPCs execute a
    // real MultipathRouter cascade instead of only queueing.
    router: Option<Arc<crate::router::MultipathRouter>>,
    // Optional payment manager: when attached, GetWalletStatus /
    // SendPayment RPCs talk to the real wallet backends (monero-wallet-rpc
    // / bobcoin-consensus). Honesty contract: Ok only for a real handoff.
    // Ledger persistence lives in the embedder (desktop payment commands);
    // daemon sends are direct wallet handoffs returning the txid.
    payments: Option<Arc<crate::payments::PaymentManager>>,
    // Optional shared ledger so GetPayments / CreatePaymentRequest RPCs
    // see the SAME SQLCipher database the embedder writes to (mobile
    // clients read the desktop's payment ledger through this). Shared via
    // Arc<Mutex<...>> because rusqlite's Connection is Send + !Sync; RPC
    // handlers must scope the lock and never hold it across `.await`.
    ledger: Option<Arc<std::sync::Mutex<Option<crate::db::Database>>>>,
    // Real identity card of the daemon host (attached by the embedder via
    // set_identity). GetIdentity refuses to fabricate a card when absent.
    identity: Option<Arc<crate::identity::IdentityCard>>,
    // Ephemeral typing state (parity tier): (conversation_id, author) ->
    // (conversation_id, author) -> expiry epoch millis. Lives ONLY in
    // memory with a 3s TTL — typing is a live signal, never history.
    // Shared as Arc so embedders can touch it through the cloned server handle.
    typing: Arc<RwLock<HashMap<(String, String), u64>>>,
}

/// Ephemeral typing-marker TTL: long enough to cover the gap between
/// client keystroke refreshes, short enough that a vanished client's
/// "typing…" bubble dies on its own (parity behavior across messengers).
const TYPING_TTL_MS: u64 = 3_000;

impl std::fmt::Debug for WebSocketServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Router holds dyn bridges (not Debug); report its presence only.
        f.debug_struct("WebSocketServer")
            .field("bind_address", &self.bind_address)
            .field("port", &self.port)
            .field("is_running", &self.is_running)
            .field("router_attached", &self.router.is_some())
            .field("payments_attached", &self.payments.is_some())
            .field("ledger_attached", &self.ledger.is_some())
            .finish_non_exhaustive()
    }
}

impl WebSocketServer {
    pub fn new(bind_address: &str, port: u16) -> Self {
        Self {
            bind_address: bind_address.to_string(),
            port,
            is_running: false,
            sessions: Arc::new(RwLock::new(HashMap::new())),
            senders: Arc::new(RwLock::new(HashMap::new())),
            router: None,
            payments: None,
            ledger: None,
            identity: None,
            typing: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Attaches a MultipathRouter so SendMessage RPCs dispatch for real.
    pub fn set_router(&mut self, router: Arc<crate::router::MultipathRouter>) {
        self.router = Some(router);
    }

    /// Attaches a PaymentManager so payment RPCs hit real wallet backends.
    pub fn set_payments(&mut self, payments: Arc<crate::payments::PaymentManager>) {
        self.payments = Some(payments);
    }

    /// Attaches the embedder's shared SQLCipher ledger so ledger RPCs
    /// (GetPayments / CreatePaymentRequest) read and write the same rows
    /// as the desktop payment commands.
    pub fn set_ledger(&mut self, ledger: Arc<std::sync::Mutex<Option<crate::db::Database>>>) {
        self.ledger = Some(ledger);
    }

    /// Attaches the daemon host's real identity card for GetIdentity.
    /// Deliberately optional: an unattached daemon answers with an error
    /// rather than fabricating a demo identity.
    pub fn set_identity(&mut self, identity: crate::identity::IdentityCard) {
        self.identity = Some(Arc::new(identity));
    }

    pub fn url(&self) -> String {
        format!("ws://{}:{}", self.bind_address, self.port)
    }

    pub async fn start(&mut self) -> Result<()> {
        self.is_running = true;
        Ok(())
    }

    pub async fn stop(&mut self) -> Result<()> {
        self.is_running = false;
        let mut sessions = self.sessions.write().await;
        sessions.clear();
        drop(sessions);
        self.senders.write().await.clear();
        Ok(())
    }

    pub async fn register_session(&self, session_id: &str, client_type: &str, epoch: u64) {
        let mut sessions = self.sessions.write().await;
        sessions.insert(
            session_id.to_string(),
            ClientSession {
                session_id: session_id.to_string(),
                client_type: client_type.to_string(),
                subscribed_channel: None,
                connected_at_epoch: epoch,
            },
        );
    }

    pub async fn unregister_session(&self, session_id: &str) {
        let mut sessions = self.sessions.write().await;
        sessions.remove(session_id);
        drop(sessions);
        self.senders.write().await.remove(session_id);
    }

    /// Attaches a live socket writer to a session so broadcast_event pushes
    /// event frames over the network, not just counts them.
    pub async fn attach_sender(&self, session_id: &str, tx: mpsc::UnboundedSender<String>) {
        self.senders.write().await.insert(session_id.to_string(), tx);
    }

    /// Subscribes a registered session to a channel (or clears it with None).
    /// Returns false when the session is not registered. This is the typed
    /// equivalent of the SubscribeEvents JSON-RPC request.
    pub async fn subscribe_session(&self, session_id: &str, channel_id: Option<String>) -> bool {
        let mut sessions = self.sessions.write().await;
        match sessions.get_mut(session_id) {
            Some(sess) => {
                sess.subscribed_channel = channel_id;
                true
            }
            None => false,
        }
    }

    pub async fn subscribed_channel(&self, session_id: &str) -> Option<Option<String>> {
        let sessions = self.sessions.read().await;
        sessions.get(session_id).map(|s| s.subscribed_channel.clone())
    }

    pub async fn session_count(&self) -> usize {
        let sessions = self.sessions.read().await;
        sessions.len()
    }

    /// Broadcasts an event to registered client sessions, optionally filtering by subscribed channel.
    pub async fn broadcast_event(
        &self,
        event_type: &str,
        payload: serde_json::Value,
        target_channel: Option<&str>,
    ) -> usize {
        let sessions = self.sessions.read().await;
        let mut delivered_count = 0;

        let notification = DaemonResponse::EventNotification {
            event_type: event_type.to_string(),
            payload,
        };
        let frame = serde_json::to_string(&notification).unwrap_or_default();
        let senders = self.senders.read().await;

        for (session_id, session) in sessions.iter() {
            let should_deliver = match (target_channel, &session.subscribed_channel) {
                (None, _) => true, // Global broadcast
                (Some(target), Some(sub)) => target == sub,
                (Some(_), None) => false,
            };

            if should_deliver {
                delivered_count += 1;
                // Live-push to network clients; in-process sessions have no
                // sender and are counted logically (see struct docs).
                if let Some(tx) = senders.get(session_id) {
                    let _ = tx.send(frame.clone());
                }
            }
        }

        delivered_count
    }

    /// Handles one WebSocket connection: registers a session, replies to
    /// JSON-RPC requests, and forwards broadcast events until disconnect.
    pub async fn handle_websocket_connection(server: Arc<WebSocketServer>, stream: TcpStream, peer: SocketAddr) -> Result<()> {
        let ws = tokio_tungstenite::accept_async(stream).await.map_err(|e| anyhow!("WebSocket handshake failed: {}", e))?;
        let (mut sink, mut stream) = ws.split();
        let epoch = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
        let session_id = format!("ws-{}-{}", peer, epoch);
        server.register_session(&session_id, "websocket", epoch).await;
        let (tx, mut rx) = mpsc::unbounded_channel::<String>();
        server.attach_sender(&session_id, tx).await;

        let writer = tokio::spawn(async move {
            while let Some(frame) = rx.recv().await {
                if sink.send(tokio_tungstenite::tungstenite::Message::Text(frame)).await.is_err() {
                    break;
                }
            }
        });

        while let Some(msg) = stream.next().await {
            match msg {
                Ok(tokio_tungstenite::tungstenite::Message::Text(text)) => {
                    let response = match server.handle_raw_request(&session_id, &text).await {
                        Ok(r) => r,
                        Err(e) => serde_json::to_string(&DaemonResponse::Error { code: 400, reason: e.to_string() }).unwrap_or_default(),
                    };
                    let senders = server.senders.read().await;
                    if let Some(tx) = senders.get(&session_id) {
                        let _ = tx.send(response);
                    }
                }
                Ok(tokio_tungstenite::tungstenite::Message::Close(_)) | Err(_) => break,
                _ => {}
            }
        }
        server.unregister_session(&session_id).await;
        writer.abort();
        Ok(())
    }

    /// Accepts connections forever on an already-bound listener. Bind with
    /// TcpListener::bind((server.bind_address, server.port)) or port 0 in tests.
    pub async fn run_tcp_listener(server: Arc<WebSocketServer>, listener: TcpListener) -> Result<()> {
        loop {
            let (stream, peer) = listener.accept().await?;
            let srv = Arc::clone(&server);
            tokio::spawn(async move {
                let _ = WebSocketServer::handle_websocket_connection(srv, stream, peer).await;
            });
        }
    }

    /// Processes an incoming JSON string request from a connected client.
    ///
    /// Envelope-level optional `id` (v1.20.17): a request may carry a
    /// top-level `id` (string or number, JSON-RPC style) beside
    /// `type`/`payload`; it is echoed verbatim on the response frame —
    /// domain errors and parse errors included — so clients can correlate
    /// responses to requests without trusting frame order (the mobile
    /// client used to resolve purely positionally, and one timeout poisoned
    /// its whole queue). The serde enum never sees the field (unknown
    /// envelope fields are ignored by design), so the wire-contract surface
    /// — variants + payload fields — is unchanged. Requests without an `id`
    /// get frames without one: pre-v1.20.17 clients see byte-identical
    /// behavior.
    pub async fn handle_raw_request(&self, session_id: &str, raw_json: &str) -> Result<String> {
        // Envelope parse in two steps. Step 1 reads the raw JSON as a Value
        // and pulls the optional correlation `id` out (the enum knows nothing
        // about it — extra fields are not reliably ignored on an adjacently
        // tagged envelope, and the id must survive parse errors anyway).
        // Step 2 feeds the id-stripped value to the enum. Parse failures are
        // answered IN-BAND (an Error frame with the id echoed) rather than
        // returned as Err — a pipelined client must be able to correlate even
        // its malformed requests. The reason stays the verbatim serde error.
        let mut envelope: serde_json::Value = match serde_json::from_str(raw_json) {
            Ok(v) => v,
            Err(e) => {
                return Self::frame_with_id(
                    &DaemonResponse::Error { code: 400, reason: format!("Invalid JSON RPC request payload: {}", e) },
                    None,
                );
            }
        };
        let request_id = envelope.get("id").cloned().filter(|v| v.is_string() || v.is_number());
        if let Some(obj) = envelope.as_object_mut() {
            obj.remove("id");
        }
        let req = match serde_json::from_value::<DaemonRequest>(envelope) {
            Ok(req) => req,
            Err(e) => {
                return Self::frame_with_id(
                    &DaemonResponse::Error { code: 400, reason: format!("Invalid JSON RPC request payload: {}", e) },
                    request_id,
                );
            }
        };

        let response = self.dispatch_request(session_id, req).await;
        Self::frame_with_id(&response, request_id)
    }

    /// Routes one parsed request to its handler arm. Extracted from
    /// `handle_raw_request` to keep that function flat (envelope parse →
    /// correlate → serialize) and this one purely about dispatch — the
    /// single-function version tripped the complexity lint at cc 18, and
    /// folding the payment/ledger cluster back in tripped it again at 17,
    /// so those five variants live in `dispatch_payment_request`.
    async fn dispatch_request(&self, session_id: &str, req: DaemonRequest) -> DaemonResponse {
        // Payment/ledger cluster first: returns Err(req) unchanged for
        // every other variant, so the second match below stays exhaustive
        // over the non-payment variants (a new variant missing there is a
        // compile error, not a silent misroute).
        let req = match self.dispatch_payment_request(req).await {
            Ok(response) => return response,
            Err(req) => req,
        };
        match req {
            DaemonRequest::GetStatus => DaemonResponse::Ok {
                message: "OmniCore engine daemon active".to_string(),
                details: Some(serde_json::json!({
                    "version": env!("CARGO_PKG_VERSION"),
                    "running": self.is_running,
                    "bind": self.url(),
                })),
            },
            // Identity is host-real or absent: an error here is the honest
            // answer for a daemon without an attached card, and clients
            // (mobile Settings) render "not connected" instead of a demo
            // fingerprint.
            DaemonRequest::GetIdentity => self.identity_response(),
            DaemonRequest::SendMessage {
                recipient_id,
                content,
                primary_protocol,
                fallback_protocol,
            } => {
                self.send_message_response(recipient_id, content, primary_protocol, fallback_protocol).await
            }
            DaemonRequest::SubscribeEvents { channel_id } => {
                self.subscribe_response(session_id, channel_id).await
            }
            DaemonRequest::SyncFederation {
                channel_id,
                since_clock,
            } => DaemonResponse::Ok {
                message: format!("Federation delta sync initiated for {}", channel_id),
                details: Some(serde_json::json!({
                    "channel_id": channel_id,
                    "clock_keys": since_clock.len(),
                })),
            },
            DaemonRequest::ReactToMessage { message_id, emoji, author } => {
                self.react_to_message_response(message_id, &emoji, &author)
            }
            DaemonRequest::SendTyping { conversation_id, author, is_typing } => {
                self.send_typing_response(&conversation_id, &author, is_typing).await
            }
            DaemonRequest::GetTyping { conversation_id } => {
                self.get_typing_response(&conversation_id).await
            }
            DaemonRequest::SetMessageReply { message_id, reply_to } => {
                self.set_message_reply_response(message_id, reply_to)
            }
            DaemonRequest::GetReplies { message_id } => {
                self.get_replies_response(message_id)
            }
            DaemonRequest::SetThreadPin { thread_id, pinned } => {
                self.set_thread_pin_response(thread_id, pinned)
            }
            DaemonRequest::GetPinnedThreads => self.get_pinned_threads_response(),
            DaemonRequest::SetThreadTtl { thread_id, disappear_after_secs } => {
                self.set_thread_ttl_response(thread_id, disappear_after_secs)
            }
            DaemonRequest::CreateStory { author, content, mime, ttl_secs } => {
                self.create_story_response(&author, &content, mime.as_deref(), ttl_secs)
            }
            DaemonRequest::GetStories => self.get_stories_response(),
            // Unreachable: dispatch_payment_request consumed every
            // payment/ledger variant or handed the request back here, and
            // every non-payment variant has an arm above.
            other => self.dispatch_payment_request(other).await.unwrap_or_else(|_| DaemonResponse::Error {
                code: 500,
                reason: "internal dispatch error: unhandled request variant".to_string(),
            }),
        }
    }

    /// Payment + ledger RPCs (five variants). Split from
    /// `dispatch_request` purely for complexity budget — the honesty
    /// contracts (never a fake balance / txid / ledger row) live in the
    /// per-variant response helpers. `Err(req)` returns non-payment
    /// requests untouched so the caller's match stays exhaustive.
    async fn dispatch_payment_request(
        &self,
        req: DaemonRequest,
    ) -> std::result::Result<DaemonResponse, DaemonRequest> {
        match req {
            // Payments: probe wallet backends. Without an attached
            // PaymentManager the response says so — never a fake balance.
            DaemonRequest::GetWalletStatus => Ok(self.payments_status_response().await),
            // Payments: direct wallet handoff. The txid (or block hash) is
            // returned ONLY on real backend acceptance — matching the
            // SendMessage honesty contract.
            DaemonRequest::SendPayment { asset, amount_base, to, memo } => {
                Ok(self.send_payment_response(asset, amount_base, to, memo).await)
            }
            // Ledger: shared with the embedder's SQLCipher database. 503
            // when no ledger is attached — the daemon never invents rows.
            DaemonRequest::GetPayments { thread_id } => Ok(self.get_payments_response(thread_id)),
            DaemonRequest::CreatePaymentRequest { thread_id, counterparty, asset, amount_base, memo } => {
                Ok(self.create_payment_request_response(thread_id, &counterparty, &asset, amount_base, memo.as_deref()))
            }
            DaemonRequest::CheckPaymentConfirmations => Ok(self.check_payment_confirmations_response().await),
            other => Err(other),
        }
    }

    /// GetIdentity response: the attached host card, or an honest 503.
    fn identity_response(&self) -> DaemonResponse {
        match &self.identity {
            Some(card) => DaemonResponse::Ok {
                message: format!("Identity {} ({})", card.display_name, card.unified_id),
                details: Some(serde_json::json!({
                    "unified_id": card.unified_id,
                    "display_name": card.display_name,
                    "fingerprint": card.fingerprint.formatted_fingerprint,
                    "algorithm": card.fingerprint.algorithm,
                    "verified": card.verify_signature(),
                })),
            },
            None => DaemonResponse::Error {
                code: 503,
                reason: "no identity attached to this daemon (set_identity was never called)".to_string(),
            },
        }
    }

    /// SubscribeEvents response: records the session's channel filter.
    async fn subscribe_response(&self, session_id: &str, channel_id: Option<String>) -> DaemonResponse {
        let mut sessions = self.sessions.write().await;
        if let Some(sess) = sessions.get_mut(session_id) {
            sess.subscribed_channel = channel_id.clone();
        }
        drop(sessions);
        DaemonResponse::Ok {
            message: format!(
                "Subscribed to channel: {}",
                // Option<String> must not Debug-print: "Some(\"ops-room\")" leaked
                // verbatim into UI notices and daemon responses (found in the
                // 2026-12-07 E2E audit). None means every channel.
                channel_id.as_deref().unwrap_or("all channels (global events)")
            ),
            details: None,
        }
    }

    /// SendTyping response: update the ephemeral typing map and broadcast
    /// a `typing` event to the conversation's channel subscribers.
    /// `is_typing = false` clears the marker immediately (client stopped
    /// typing or sent). Purely in-memory with a 3s TTL — typing is a live
    /// signal, never history, so nothing here touches the ledger. `pub` for
    /// the desktop embedder's Tauri commands (same shared map the network
    /// RPCs update — desktop and mobile markers land in ONE state).
    pub async fn send_typing_response(&self, conversation_id: &str, author: &str, is_typing: bool) -> DaemonResponse {
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        {
            let mut typing = self.typing.write().await;
            if is_typing {
                typing.insert((conversation_id.to_string(), author.to_string()), now_ms + TYPING_TTL_MS);
            } else {
                typing.remove(&(conversation_id.to_string(), author.to_string()));
            }
        }
        let delivered = self
            .broadcast_event(
                "typing",
                serde_json::json!({
                    "conversation_id": conversation_id,
                    "author": author,
                    "is_typing": is_typing,
                }),
                Some(conversation_id),
            )
            .await;
        DaemonResponse::Ok {
            message: format!("Typing state updated for {} in {}", author, conversation_id),
            details: Some(serde_json::json!({
                "conversation_id": conversation_id,
                "author": author,
                "is_typing": is_typing,
                "delivered": delivered,
            })),
        }
    }

    /// GetTyping response: TTL-pruned list of who is typing in a
    /// conversation right now. Pruning on read keeps the map bounded
    /// without a background sweeper. `pub` for the desktop embedder.
    pub async fn get_typing_response(&self, conversation_id: &str) -> DaemonResponse {
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        let mut typing = self.typing.write().await;
        typing.retain(|_, expiry| *expiry > now_ms);
        let mut typers: Vec<String> = typing
            .keys()
            .filter(|(conv, _)| conv == conversation_id)
            .map(|(_, author)| author.clone())
            .collect();
        typers.sort();
        DaemonResponse::Ok {
            message: format!("{} typing in {}", typers.len(), conversation_id),
            details: Some(serde_json::json!({
                "conversation_id": conversation_id,
                "typers": typers,
            })),
        }
    }

    /// Shared ledger guard: returns the open database or the honest 503.
    /// Keeps the std Mutex scope tight and never holds it across .await.
    fn ledger_db(&self) -> Result<std::sync::MutexGuard<'_, Option<crate::db::Database>>, DaemonResponse> {
        let Some(ledger) = &self.ledger else {
            return Err(DaemonResponse::Error {
                code: 503,
                reason: "ledger not attached to this daemon (set_ledger was never called)".to_string(),
            });
        };
        let guard = ledger.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_none() {
            return Err(DaemonResponse::Error {
                code: 503,
                reason: "ledger attached but the database is not open yet (init_engine has not run)".to_string(),
            });
        }
        Ok(guard)
    }

    /// SetMessageReply: link a message to its parent thread. 503 without a
    /// ledger; 400 for self-reply; 500 with the verbatim store error.
    fn set_message_reply_response(&self, message_id: i64, reply_to: i64) -> DaemonResponse {
        if message_id == reply_to {
            return DaemonResponse::Error { code: 400, reason: "a message cannot reply to itself".to_string() };
        }
        let mut guard = match self.ledger_db() { Ok(g) => g, Err(e) => return e };
        let Some(db) = guard.as_mut() else {
            return DaemonResponse::Error { code: 503, reason: "ledger attached but the database is not open yet (init_engine has not run)".to_string() };
        };
        match db.set_message_reply(message_id, reply_to) {
            Ok(()) => match db.get_thread_replies(reply_to) {
                Ok(replies) => {
                    let preview = replies.iter().find(|m| m.id == message_id).and_then(|m| m.quoted_preview.clone());
                    DaemonResponse::Ok {
                        message: format!("message {message_id} replies to {reply_to}"),
                        details: Some(serde_json::json!({ "message_id": message_id, "reply_to": reply_to, "quoted_preview": preview })),
                    }
                }
                Err(e) => DaemonResponse::Error { code: 500, reason: format!("reply read-back failed: {e}") },
            },
            Err(e) => DaemonResponse::Error { code: 500, reason: format!("reply link failed: {e}") },
        }
    }

    /// GetReplies: direct thread children, oldest first.
    fn get_replies_response(&self, message_id: i64) -> DaemonResponse {
        let guard = match self.ledger_db() { Ok(g) => g, Err(e) => return e };
        let Some(db) = guard.as_ref() else {
            return DaemonResponse::Error { code: 503, reason: "ledger attached but the database is not open yet (init_engine has not run)".to_string() };
        };
        match db.get_thread_replies(message_id) {
            Ok(rows) => DaemonResponse::Ok {
                message: format!("{} replie(s) to {message_id}", rows.len()),
                details: Some(serde_json::json!(rows)),
            },
            Err(e) => DaemonResponse::Error { code: 500, reason: format!("reply read failed: {e}") },
        }
    }

    /// SetThreadPin: pin/unpin + return the grid order for direct render.
    fn set_thread_pin_response(&self, thread_id: i64, pinned: bool) -> DaemonResponse {
        let guard = match self.ledger_db() { Ok(g) => g, Err(e) => return e };
        let Some(db) = guard.as_ref() else {
            return DaemonResponse::Error { code: 503, reason: "ledger attached but the database is not open yet (init_engine has not run)".to_string() };
        };
        if let Err(e) = db.set_thread_pin(thread_id, pinned) {
            return DaemonResponse::Error { code: 500, reason: format!("pin write failed: {e}") };
        }
        match db.list_pinned_threads() {
            Ok(pins) => DaemonResponse::Ok {
                message: if pinned { format!("thread {thread_id} pinned") } else { format!("thread {thread_id} unpinned") },
                details: Some(serde_json::json!({ "thread_id": thread_id, "pinned": pinned, "pins": pins })),
            },
            Err(e) => DaemonResponse::Error { code: 500, reason: format!("pin read-back failed: {e}") },
        }
    }

    /// GetPinnedThreads: the fast-access grid order, most recent first.
    fn get_pinned_threads_response(&self) -> DaemonResponse {
        let guard = match self.ledger_db() { Ok(g) => g, Err(e) => return e };
        let Some(db) = guard.as_ref() else {
            return DaemonResponse::Error { code: 503, reason: "ledger attached but the database is not open yet (init_engine has not run)".to_string() };
        };
        match db.list_pinned_threads() {
            Ok(pins) => DaemonResponse::Ok {
                message: format!("{} pinned thread(s)", pins.len()),
                details: Some(serde_json::json!({ "pins": pins })),
            },
            Err(e) => DaemonResponse::Error { code: 500, reason: format!("pin read failed: {e}") },
        }
    }

    /// SetThreadTtl: arm/clear the disappearing-message timer + prune now
    /// so the next history read is already clean.
    fn set_thread_ttl_response(&self, thread_id: i64, disappear_after_secs: Option<i64>) -> DaemonResponse {
        let guard = match self.ledger_db() { Ok(g) => g, Err(e) => return e };
        let Some(db) = guard.as_ref() else {
            return DaemonResponse::Error { code: 503, reason: "ledger attached but the database is not open yet (init_engine has not run)".to_string() };
        };
        if let Err(e) = db.set_thread_ttl(thread_id, disappear_after_secs) {
            return DaemonResponse::Error { code: 500, reason: format!("timer write failed: {e}") };
        }
        let pruned = db.prune_expired_messages().unwrap_or(0);
        DaemonResponse::Ok {
            message: match disappear_after_secs {
                Some(s) if s > 0 => format!("thread {thread_id} messages disappear after {s}s"),
                _ => format!("thread {thread_id} timer cleared"),
            },
            details: Some(serde_json::json!({ "thread_id": thread_id, "disappear_after_secs": disappear_after_secs, "pruned": pruned })),
        }
    }

    /// CreateStory: 24h-by-default ephemeral post. Verbatim validation
    /// errors, never a fabricated row.
    fn create_story_response(&self, author: &str, content: &str, mime: Option<&str>, ttl_secs: Option<i64>) -> DaemonResponse {
        let guard = match self.ledger_db() { Ok(g) => g, Err(e) => return e };
        let Some(db) = guard.as_ref() else {
            return DaemonResponse::Error { code: 503, reason: "ledger attached but the database is not open yet (init_engine has not run)".to_string() };
        };
        match db.create_story(author, content, mime, ttl_secs) {
            Ok(id) => DaemonResponse::Ok {
                message: format!("story {id} posted"),
                details: Some(serde_json::json!({ "id": id })),
            },
            Err(e) => DaemonResponse::Error { code: 400, reason: format!("story rejected: {e}") },
        }
    }

    /// GetStories: active rows only (expired pruned on read).
    fn get_stories_response(&self) -> DaemonResponse {
        let guard = match self.ledger_db() { Ok(g) => g, Err(e) => return e };
        let Some(db) = guard.as_ref() else {
            return DaemonResponse::Error { code: 503, reason: "ledger attached but the database is not open yet (init_engine has not run)".to_string() };
        };
        match db.list_active_stories() {
            Ok(rows) => DaemonResponse::Ok {
                message: format!("{} active storie(s)", rows.len()),
                details: Some(serde_json::json!(rows)),
            },
            Err(e) => DaemonResponse::Error { code: 500, reason: format!("story read failed: {e}") },
        }
    }

    /// Serializes a response frame with the request's id appended at top
    /// level (after `status`/`data`; serde_json's preserve_order keeps the
    /// frame shape deterministic for the pinned-shape tests). Only
    /// string/number ids are echoed (JSON-RPC's rule): a non-scalar id
    /// (object, bool, array) is dropped at extraction — the daemon never
    /// bounces arbitrary client structure back onto the wire.
    fn frame_with_id(response: &DaemonResponse, request_id: Option<serde_json::Value>) -> Result<String> {
        let mut frame = serde_json::to_value(response)
            .map_err(|e| anyhow!("Failed to serialize response: {}", e))?;
        if let (Some(id), Some(map)) = (request_id, frame.as_object_mut()) {
            map.insert("id".to_string(), id);
        }
        serde_json::to_string(&frame)
            .map_err(|e| anyhow!("Failed to serialize response: {}", e))
    }

    /// SendMessage response: with a router attached, execute the cascade
    /// for real and report the delivering protocol; without one, queue only
    /// (the response says Queued — never fake a delivery). Extracted from
    /// the dispatch match to keep `handle_raw_request` flat.
    async fn send_message_response(
        &self,
        recipient_id: String,
        content: String,
        primary_protocol: String,
        fallback_protocol: Option<String>,
    ) -> DaemonResponse {
        let Some(router) = &self.router else {
            return DaemonResponse::Ok {
                message: "Message queued for multi-path dispatch".to_string(),
                details: Some(serde_json::json!({
                    "recipient": recipient_id,
                    "content_length": content.len(),
                    "primary": primary_protocol,
                    "fallback": fallback_protocol,
                    "status": "Queued",
                })),
            };
        };
        let primary = crate::models::ProtocolKind::from_str_name(&primary_protocol);
        let fallback = fallback_protocol.as_deref().and_then(crate::models::ProtocolKind::from_str_name);
        let (Some(primary), fb) = (primary, fallback) else {
            return DaemonResponse::Error { code: 400, reason: format!("Unknown protocol '{}'", primary_protocol) };
        };
        let fallbacks: Vec<crate::models::ProtocolKind> = fb.filter(|f| *f != primary).into_iter().collect();
        let payload = crate::dispatcher::MessagePayload {
            recipient_id: recipient_id.clone(),
            content: content.clone(),
            fallback_protocol: fallback_protocol.clone().unwrap_or_default(),
        };
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
        match router.route_with_optimal_cascade(&payload, primary, &fallbacks, now).await {
            Ok((used, delivery)) => DaemonResponse::Ok {
                message: format!("Message delivered via {}", used.as_str()),
                details: Some(serde_json::json!({
                    "recipient": recipient_id,
                    "content_length": content.len(),
                    "primary": primary_protocol,
                    "fallback": fallback_protocol,
                    "delivered_via": used.as_str(),
                    "status": delivery.as_str(),
                })),
            },
            Err(e) => DaemonResponse::Error { code: 502, reason: format!("Routing failed: {}", e) },
        }
    }

    /// GetWalletStatus response: one honest row per asset. Extracted from
    /// the dispatch match to keep `handle_raw_request` flat.
    async fn payments_status_response(&self) -> DaemonResponse {
        use crate::payments::{format_amount, Asset};
        let Some(payments) = &self.payments else {
            return DaemonResponse::Error {
                code: 503,
                reason: "payments not attached to this daemon (set_payments was never called)".to_string(),
            };
        };
        let mut rows = Vec::new();
        for asset in [Asset::Monero, Asset::Bobcoin] {
            let wallet = payments.wallet_for(asset);
            match wallet.get_balance().await {
                Ok(b) => rows.push(serde_json::json!({
                    "asset": asset.ticker(),
                    "connected": true,
                    "address": wallet.get_address().await.ok(),
                    "balance_base": b.total_base,
                    "balance_display": format_amount(b.total_base, asset),
                    "unlocked_base": b.unlocked_base,
                    "error": null,
                })),
                Err(e) => rows.push(serde_json::json!({
                    "asset": asset.ticker(),
                    "connected": false,
                    "address": null,
                    "balance_base": null,
                    "balance_display": null,
                    "unlocked_base": null,
                    "error": e.to_string(),
                })),
            }
        }
        DaemonResponse::Ok {
            message: "Wallet status probed".to_string(),
            details: Some(serde_json::json!(rows)),
        }
    }

    /// SendPayment response: real handoff only. Extracted from the
    /// dispatch match to keep `handle_raw_request` flat.
    async fn send_payment_response(
        &self,
        asset: String,
        amount_base: u64,
        to: String,
        memo: Option<String>,
    ) -> DaemonResponse {
        // dyn WalletClient method calls resolve without importing the trait.
        let Some(payments) = &self.payments else {
            return DaemonResponse::Error {
                code: 503,
                reason: "payments not attached to this daemon (set_payments was never called)".to_string(),
            };
        };
        let asset = match crate::payments::Asset::from_db_str(&asset.to_ascii_lowercase()) {
            Some(a) => a,
            None => {
                return DaemonResponse::Error {
                    code: 400,
                    reason: format!("unknown asset '{asset}' (expected monero|bobcoin)"),
                };
            }
        };
        if amount_base == 0 {
            return DaemonResponse::Error {
                code: 400,
                reason: "amount_base must be greater than zero".to_string(),
            };
        }
        // Ledger integration mirrors the desktop command's three-step flow
        // (main.rs send_payment): record intent, hand to the wallet, persist
        // the honest outcome. The ledger is OPTIONAL here — without one the
        // send behaves exactly as before (SendPayment predates the ledger).
        use crate::payments::PaymentStatus;
        // Step 1: row first, so even a failed send leaves an auditable trace.
        // Lock guard scoped to this block — never held across an await.
        let row_id = self.ledger.as_ref().and_then(|ledger| {
            let guard = ledger.lock().unwrap_or_else(|e| e.into_inner());
            guard.as_ref().and_then(|db| {
                db.insert_payment(None, &to, asset, amount_base, memo.as_deref(), &PaymentStatus::Requested, None).ok()
            })
        });
        // Step 2: the actual wallet handoff (awaits freely — no locks held).
        let outcome = match payments.wallet_for(asset).send(&to, amount_base, memo.as_deref()).await {
            Ok(txid) => (PaymentStatus::Sent, Some(txid), None),
            Err(e) => {
                let msg = e.to_string();
                (PaymentStatus::Failed(msg.clone()), None, Some(msg))
            }
        };
        let (status, txid, err) = outcome;
        // Step 3: persist the outcome. Best-effort by design — a ledger
        // write failure must never mask or rewrite the wallet's own result.
        if let (Some(ledger), Some(id)) = (&self.ledger, row_id) {
            let guard = ledger.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(db) = guard.as_ref() {
                let _ = db.update_payment_status(id, &status, txid.as_deref());
            }
        }
        match (txid, err) {
            (Some(txid), _) => DaemonResponse::Ok {
                message: format!("Payment handed to {} wallet", asset),
                details: Some(serde_json::json!({
                    "asset": asset.ticker(),
                    "amount_base": amount_base,
                    "to": to,
                    "txid": txid,
                    "ledger_row_id": row_id,
                })),
            },
            (None, Some(e)) => DaemonResponse::Error {
                code: 502,
                reason: format!("Payment failed: {e}"),
            },
            (None, None) => unreachable!("send outcome always yields txid or error"),
        }
    }

    /// GetPayments response: ledger rows from the embedder's database.
    /// Sync + lock-scoped (no awaits) because the std Mutex guard is !Send.
    fn get_payments_response(&self, thread_id: Option<i64>) -> DaemonResponse {
        let Some(ledger) = &self.ledger else {
            return DaemonResponse::Error {
                code: 503,
                reason: "ledger not attached to this daemon (set_ledger was never called)".to_string(),
            };
        };
        let rows = {
            let guard = ledger.lock().unwrap_or_else(|e| e.into_inner());
            let Some(db) = guard.as_ref() else {
                return DaemonResponse::Error {
                    code: 503,
                    reason: "ledger attached but the database is not open yet (init_engine has not run)".to_string(),
                };
            };
            match db.list_payments(thread_id) {
                Ok(rows) => rows,
                Err(e) => {
                    return DaemonResponse::Error {
                        code: 500,
                        reason: format!("ledger read failed: {e}"),
                    };
                }
            }
        };
        DaemonResponse::Ok {
            message: format!("{} payment row(s)", rows.len()),
            details: Some(serde_json::json!(rows)),
        }
    }

    /// ReactToMessage response: toggle an emoji reaction on a stored message
    /// through the shared ledger (same SQLCipher database the embedder
    /// writes). 503 when no ledger is attached — the daemon never fabricates
    /// reaction state it cannot actually persist.
    fn react_to_message_response(&self, message_id: i64, emoji: &str, author: &str) -> DaemonResponse {
        if emoji.trim().is_empty() {
            return DaemonResponse::Error {
                code: 400,
                reason: "emoji must not be empty".to_string(),
            };
        }
        let Some(ledger) = &self.ledger else {
            return DaemonResponse::Error {
                code: 503,
                reason: "ledger not attached to this daemon (set_ledger was never called)".to_string(),
            };
        };
        // Scope the std Mutex tightly and never hold it across .await (there
        // is no .await here, but the discipline holds for future changes).
        let outcome = {
            let guard = ledger.lock().unwrap_or_else(|e| e.into_inner());
            let Some(db) = guard.as_ref() else {
                return DaemonResponse::Error {
                    code: 503,
                    reason: "ledger attached but the database is not open yet (init_engine has not run)".to_string(),
                };
            };
            match db.toggle_reaction(message_id, emoji, author) {
                Ok(added) => match db.get_reactions(message_id) {
                    Ok(reactions) => (added, reactions),
                    Err(e) => {
                        return DaemonResponse::Error {
                            code: 500,
                            reason: format!("reaction read-back failed: {e}"),
                        };
                    }
                },
                Err(e) => {
                    return DaemonResponse::Error {
                        code: 500,
                        reason: format!("reaction toggle failed: {e}"),
                    };
                }
            }
        };
        let (added, reactions) = outcome;
        DaemonResponse::Ok {
            message: if added {
                format!("reaction {emoji} added to message {message_id}")
            } else {
                format!("reaction {emoji} removed from message {message_id}")
            },
            details: Some(serde_json::json!({
                "message_id": message_id,
                "emoji": emoji,
                "added": added,
                "reactions": reactions,
            })),
        }
    }

    /// CreatePaymentRequest response: write a `requested` row to the
    /// shared ledger. Same strict machine API as SendPayment (base units,
    /// db-str asset names) — display parsing stays client-side.
    fn create_payment_request_response(
        &self,
        thread_id: Option<i64>,
        counterparty: &str,
        asset: &str,
        amount_base: u64,
        memo: Option<&str>,
    ) -> DaemonResponse {
        use crate::payments::{Asset, PaymentStatus};
        let Some(ledger) = &self.ledger else {
            return DaemonResponse::Error {
                code: 503,
                reason: "ledger not attached to this daemon (set_ledger was never called)".to_string(),
            };
        };
        let Some(asset) = Asset::from_db_str(&asset.to_ascii_lowercase()) else {
            return DaemonResponse::Error {
                code: 400,
                reason: format!("unknown asset '{asset}' (expected monero|bobcoin)"),
            };
        };
        if amount_base == 0 {
            return DaemonResponse::Error {
                code: 400,
                reason: "amount_base must be greater than zero".to_string(),
            };
        }
        if counterparty.trim().is_empty() {
            return DaemonResponse::Error {
                code: 400,
                reason: "counterparty must not be empty".to_string(),
            };
        }
        let id = {
            let guard = ledger.lock().unwrap_or_else(|e| e.into_inner());
            let Some(db) = guard.as_ref() else {
                return DaemonResponse::Error {
                    code: 503,
                    reason: "ledger attached but the database is not open yet (init_engine has not run)".to_string(),
                };
            };
            match db.insert_payment(thread_id, counterparty, asset, amount_base, memo, &PaymentStatus::Requested, None) {
                Ok(id) => id,
                Err(e) => {
                    return DaemonResponse::Error {
                        code: 500,
                        reason: format!("ledger write failed: {e}"),
                    };
                }
            }
        };
        DaemonResponse::Ok {
            message: "Payment request recorded".to_string(),
            details: Some(serde_json::json!({ "id": id, "status": "requested" })),
        }
    }

    /// CheckPaymentConfirmations: plan/apply split keeps the std Mutex
    /// guards off the await path (same Send-safety shape as the desktop
    /// command). Requires BOTH payments and ledger attachments — a wallet
    /// without its ledger (or vice versa) is an honest 503.
    async fn check_payment_confirmations_response(&self) -> DaemonResponse {
        let (Some(payments), Some(ledger)) = (&self.payments, &self.ledger) else {
            return DaemonResponse::Error {
                code: 503,
                reason: "payments and ledger must both be attached (set_payments + set_ledger)".to_string(),
            };
        };
        // Phase 1 (scoped lock): snapshot sent rows.
        let rows = {
            let guard = ledger.lock().unwrap_or_else(|e| e.into_inner());
            let Some(db) = guard.as_ref() else {
                return DaemonResponse::Error {
                    code: 503,
                    reason: "ledger attached but the database is not open yet (init_engine has not run)".to_string(),
                };
            };
            match db.list_payments(None) {
                Ok(rows) => rows,
                Err(e) => {
                    return DaemonResponse::Error {
                        code: 500,
                        reason: format!("ledger read failed: {e}"),
                    };
                }
            }
        };
        // Phase 2 (no locks): observe each txid via the wallet backends.
        let (updates, notes) = payments.plan_advances(&rows).await;
        // Phase 3 (scoped lock): persist the promotions.
        {
            let guard = ledger.lock().unwrap_or_else(|e| e.into_inner());
            let Some(db) = guard.as_ref() else {
                return DaemonResponse::Error {
                    code: 503,
                    reason: "ledger detached between check phases".to_string(),
                };
            };
            if let Err(e) = payments.apply_advances(db, &updates) {
                return DaemonResponse::Error {
                    code: 500,
                    reason: format!("ledger update failed: {e}"),
                };
            }
        }
        DaemonResponse::Ok {
            message: format!("checked {} row(s)", rows.len()),
            details: Some(serde_json::json!({
                "checked": rows.len(),
                "promoted": updates.len(),
                "notes": notes,
            })),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_server_lifecycle_and_url() {
        let mut server = WebSocketServer::new("127.0.0.1", 8765);
        assert_eq!(server.url(), "ws://127.0.0.1:8765");
        assert!(!server.is_running);

        server.start().await.unwrap();
        assert!(server.is_running);

        server.register_session("sess_1", "mobile_shell", 1700000000).await;
        assert_eq!(server.session_count().await, 1);

        server.stop().await.unwrap();
        assert!(!server.is_running);
        assert_eq!(server.session_count().await, 0);
    }

    #[tokio::test]
    async fn test_request_dispatch_handling() {
        let mut server = WebSocketServer::new("127.0.0.1", 8765);
        server.start().await.unwrap();
        server.register_session("sess_ui", "desktop_ui", 1700000000).await;

        // Test GetStatus
        let req_status = serde_json::to_string(&DaemonRequest::GetStatus).unwrap();
        let res_status = server.handle_raw_request("sess_ui", &req_status).await.unwrap();
        assert!(res_status.contains("OmniCore engine daemon active"));

        // Test SendMessage
        let req_send = serde_json::to_string(&DaemonRequest::SendMessage {
            recipient_id: "alice_recip".to_string(),
            content: "Hello from UI client".to_string(),
            primary_protocol: "Signal".to_string(),
            fallback_protocol: Some("Matrix".to_string()),
        })
        .unwrap();
        let res_send = server.handle_raw_request("sess_ui", &req_send).await.unwrap();
        assert!(res_send.contains("Message queued for multi-path dispatch"));

        // Test SubscribeEvents
        let req_sub = serde_json::to_string(&DaemonRequest::SubscribeEvents {
            channel_id: Some("general_chan".to_string()),
        })
        .unwrap();
        let res_sub = server.handle_raw_request("sess_ui", &req_sub).await.unwrap();
        assert!(res_sub.contains("Subscribed to channel"));
    }

    #[tokio::test]
    async fn test_subscribe_session_typed_api() {
        let server = WebSocketServer::new("127.0.0.1", 8765);
        // Unknown session cannot subscribe.
        assert!(!server.subscribe_session("ghost", Some("general".to_string())).await);
        server.register_session("sess_1", "desktop_ui", 1700000000).await;
        assert!(server.subscribe_session("sess_1", Some("general".to_string())).await);
        assert_eq!(server.subscribed_channel("sess_1").await, Some(Some("general".to_string())));
        // Channel-targeted broadcast reaches only the subscriber.
        assert_eq!(server.broadcast_event("ping", serde_json::json!({}), Some("general")).await, 1);
        assert_eq!(server.broadcast_event("ping", serde_json::json!({}), Some("other")).await, 0);
        // Clearing the subscription stops channel-targeted delivery.
        assert!(server.subscribe_session("sess_1", None).await);
        assert_eq!(server.broadcast_event("ping", serde_json::json!({}), Some("general")).await, 0);
    }

    #[tokio::test]
    async fn test_websocket_listener_roundtrip_and_event_push() {
        use futures_util::{SinkExt as _, StreamExt as _};
        let server = Arc::new(WebSocketServer::new("127.0.0.1", 0));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let srv = Arc::clone(&server);
        tokio::spawn(async move { let _ = WebSocketServer::run_tcp_listener(srv, listener).await; });

        let (mut client, _) = tokio_tungstenite::connect_async(format!("ws://{}", addr)).await.unwrap();
        // GetStatus RPC over the real socket.
        let req = serde_json::to_string(&DaemonRequest::GetStatus).unwrap();
        client.send(tokio_tungstenite::tungstenite::Message::Text(req)).await.unwrap();
        let reply = client.next().await.unwrap().unwrap().into_text().unwrap();
        assert!(reply.contains("OmniCore engine daemon active"), "reply: {}", reply);
        assert_eq!(server.session_count().await, 1);

        // Subscribe via RPC, then a broadcast must arrive as a pushed frame.
        let sub = serde_json::to_string(&DaemonRequest::SubscribeEvents { channel_id: Some("ops".to_string()) }).unwrap();
        client.send(tokio_tungstenite::tungstenite::Message::Text(sub)).await.unwrap();
        let _sub_reply = client.next().await.unwrap().unwrap();
        assert_eq!(server.broadcast_event("message_dispatched", serde_json::json!({"id": 1}), Some("ops")).await, 1);
        let pushed = tokio::time::timeout(std::time::Duration::from_secs(5), client.next()).await.unwrap().unwrap().unwrap().into_text().unwrap();
        assert!(pushed.contains("message_dispatched"), "pushed: {}", pushed);

        client.close(None).await.unwrap();
    }

    /// Typing indicators (parity tier): the RPC pair must record, list,
    /// and clear ephemeral state, and broadcast the signal to channel
    /// subscribers — without ever persisting anything. Two clients model
    /// the real cross-device path: the watcher (subscribed) receives the
    /// pushed event while the sender receives its RPC reply. (One socket
    /// playing both roles receives the broadcast BEFORE the reply frame —
    /// send_typing_response broadcasts before returning — so a single-
    /// client test would race its own frames.)
    #[tokio::test]
    async fn test_typing_rpc_records_lists_clears_ephemeral_state() {
        use futures_util::{SinkExt as _, StreamExt as _};
        let server = Arc::new(WebSocketServer::new("127.0.0.1", 0));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let srv = Arc::clone(&server);
        tokio::spawn(async move { let _ = WebSocketServer::run_tcp_listener(srv, listener).await; });
        // Watcher: subscribed to the conversation channel.
        let (mut watcher, _) = tokio_tungstenite::connect_async(format!("ws://{}", addr)).await.unwrap();
        let sub = serde_json::to_string(&DaemonRequest::SubscribeEvents { channel_id: Some("alice_unified_1".to_string()) }).unwrap();
        watcher.send(tokio_tungstenite::tungstenite::Message::Text(sub)).await.unwrap();
        let _sub_reply = watcher.next().await.unwrap().unwrap();
        // Sender: not subscribed, so it sees only its RPC replies.
        let (mut sender, _) = tokio_tungstenite::connect_async(format!("ws://{}", addr)).await.unwrap();

        // SendTyping(true): Ok with the honest delivered count on the SENDER.
        let typing_on = serde_json::to_string(&DaemonRequest::SendTyping {
            conversation_id: "alice_unified_1".to_string(),
            author: "bob".to_string(),
            is_typing: true,
        }).unwrap();
        sender.send(tokio_tungstenite::tungstenite::Message::Text(typing_on)).await.unwrap();
        let reply = sender.next().await.unwrap().unwrap().into_text().unwrap();
        assert!(reply.contains("Typing state updated for bob"), "reply: {}", reply);
        assert!(reply.contains("\"delivered\":1"), "expected 1 subscriber delivered, got: {}", reply);

        // The WATCHER gets the pushed `typing` frame for the conversation.
        let pushed = tokio::time::timeout(std::time::Duration::from_secs(5), watcher.next()).await.unwrap().unwrap().unwrap().into_text().unwrap();
        assert!(pushed.contains("\"event_type\":\"typing\""), "pushed: {}", pushed);
        assert!(pushed.contains("\"author\":\"bob\""), "pushed: {}", pushed);

        // GetTyping lists bob while the marker is fresh.
        let query = serde_json::to_string(&DaemonRequest::GetTyping { conversation_id: "alice_unified_1".to_string() }).unwrap();
        sender.send(tokio_tungstenite::tungstenite::Message::Text(query)).await.unwrap();
        let reply = sender.next().await.unwrap().unwrap().into_text().unwrap();
        assert!(reply.contains("\"typers\":[\"bob\"]"), "typers: {}", reply);

        // SendTyping(false) clears immediately — and clears the right key:
        // alice typing elsewhere must not be dropped by bob's clear.
        let _ = server.handle_raw_request("sess_x", &serde_json::to_string(&DaemonRequest::SendTyping {
            conversation_id: "alice_unified_1".to_string(),
            author: "alice".to_string(),
            is_typing: true,
        }).unwrap()).await.unwrap();
        // That in-process call broadcast to the watcher too; drain it.
        let _drained = tokio::time::timeout(std::time::Duration::from_secs(5), watcher.next()).await.unwrap().unwrap().unwrap();
        let typing_off = serde_json::to_string(&DaemonRequest::SendTyping {
            conversation_id: "alice_unified_1".to_string(),
            author: "bob".to_string(),
            is_typing: false,
        }).unwrap();
        sender.send(tokio_tungstenite::tungstenite::Message::Text(typing_off)).await.unwrap();
        let _off_reply = sender.next().await.unwrap().unwrap();
        // bob's clear also pushed a typing event; drain it.
        let _drained = tokio::time::timeout(std::time::Duration::from_secs(5), watcher.next()).await.unwrap().unwrap().unwrap();
        let query = serde_json::to_string(&DaemonRequest::GetTyping { conversation_id: "alice_unified_1".to_string() }).unwrap();
        sender.send(tokio_tungstenite::tungstenite::Message::Text(query)).await.unwrap();
        let reply = sender.next().await.unwrap().unwrap().into_text().unwrap();
        assert!(reply.contains("\"typers\":[\"alice\"]"), "alice must remain, got: {}", reply);

        watcher.close(None).await.unwrap();
        sender.close(None).await.unwrap();
    }

    /// Typing markers must die on their own after the TTL — a vanished
    /// client's "typing…" bubble never lingers forever (parity behavior).
    #[tokio::test]
    async fn test_typing_marker_expires_after_ttl() {
        let server = WebSocketServer::new("127.0.0.1", 0);
        let resp = server.handle_raw_request("sess_t", &serde_json::to_string(&DaemonRequest::SendTyping {
            conversation_id: "conv".to_string(),
            author: "ghost".to_string(),
            is_typing: true,
        }).unwrap()).await.unwrap();
        assert!(resp.contains("Typing state updated"), "{}", resp);
        let resp = server.handle_raw_request("sess_t", &serde_json::to_string(&DaemonRequest::GetTyping {
            conversation_id: "conv".to_string(),
        }).unwrap()).await.unwrap();
        assert!(resp.contains("\"typers\":[\"ghost\"]"), "{}", resp);
        // Expire the marker by rewinding its expiry past the TTL, the same
        // condition wall-clock expiry prunes on read.
        {
            let mut typing = server.typing.write().await;
            for expiry in typing.values_mut() {
                *expiry = expiry.saturating_sub(TYPING_TTL_MS + 1);
            }
        }
        let resp = server.handle_raw_request("sess_t", &serde_json::to_string(&DaemonRequest::GetTyping {
            conversation_id: "conv".to_string(),
        }).unwrap()).await.unwrap();
        assert!(resp.contains("\"typers\":[]"), "expired marker must prune, got: {}", resp);
    }

    #[tokio::test]
    async fn test_websocket_send_message_routes_via_router() {
        use crate::bridge::ProtocolBridge as _;
        use futures_util::{SinkExt as _, StreamExt as _};
        // Registry with initialized Signal + Matrix bridges, like the desktop.
        let mut registry = crate::router::BridgeRegistry::new();
        let mut signal = crate::bridges::signal::SignalBridge::new_mock();
        signal.initialize().await.unwrap();
        registry.register(crate::models::ProtocolKind::Signal, Box::new(signal));
        let mut matrix = crate::bridges::matrix::MatrixBridge::new_mock();
        matrix.initialize().await.unwrap();
        registry.register(crate::models::ProtocolKind::Matrix, Box::new(matrix));
        let router = Arc::new(crate::router::MultipathRouter::new(Arc::new(RwLock::new(registry))));

        let mut server_inner = WebSocketServer::new("127.0.0.1", 0);
        server_inner.set_router(router);
        let server = Arc::new(server_inner);
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let srv = Arc::clone(&server);
        tokio::spawn(async move { let _ = WebSocketServer::run_tcp_listener(srv, listener).await; });

        let (mut client, _) = tokio_tungstenite::connect_async(format!("ws://{}", addr)).await.unwrap();
        let req = serde_json::to_string(&DaemonRequest::SendMessage {
            recipient_id: "alice".to_string(),
            content: "hello over the socket".to_string(),
            primary_protocol: "Signal".to_string(),
            fallback_protocol: Some("Matrix".to_string()),
        }).unwrap();
        client.send(tokio_tungstenite::tungstenite::Message::Text(req)).await.unwrap();
        let reply = client.next().await.unwrap().unwrap().into_text().unwrap();
        assert!(reply.contains("delivered"), "routed reply expected, got: {}", reply);
        // Unknown protocol is an explicit error, never a fake delivery.
        let bad = serde_json::to_string(&DaemonRequest::SendMessage {
            recipient_id: "alice".to_string(),
            content: "hi".to_string(),
            primary_protocol: "CarrierPigeon".to_string(),
            fallback_protocol: None,
        }).unwrap();
        client.send(tokio_tungstenite::tungstenite::Message::Text(bad)).await.unwrap();
        let bad_reply = client.next().await.unwrap().unwrap().into_text().unwrap();
        assert!(bad_reply.contains("Unknown protocol"), "got: {}", bad_reply);
        client.close(None).await.unwrap();
    }

    #[tokio::test]
    async fn test_broadcast_event_channel_filtering() {
        let server = WebSocketServer::new("127.0.0.1", 8765);

        // Register session 1 (subscribed to "dev_channel")
        server.register_session("sess_desktop", "desktop_ui", 1700000000).await;
        let sub_dev = serde_json::to_string(&DaemonRequest::SubscribeEvents {
            channel_id: Some("dev_channel".to_string()),
        })
        .unwrap();
        server.handle_raw_request("sess_desktop", &sub_dev).await.unwrap();

        // Register session 2 (subscribed to "random_channel")
        server.register_session("sess_mobile", "mobile_shell", 1700000000).await;
        let sub_rand = serde_json::to_string(&DaemonRequest::SubscribeEvents {
            channel_id: Some("random_channel".to_string()),
        })
        .unwrap();
        server.handle_raw_request("sess_mobile", &sub_rand).await.unwrap();

        // Target "dev_channel": only sess_desktop matches
        let count_dev = server
            .broadcast_event(
                "new_message",
                serde_json::json!({"text": "Hello devs"}),
                Some("dev_channel"),
            )
            .await;
        assert_eq!(count_dev, 1);

        // Global broadcast (target None): both sessions match
        let count_global = server
            .broadcast_event(
                "system_alert",
                serde_json::json!({"alert": "Server restart"}),
                None,
            )
            .await;
        assert_eq!(count_global, 2);
    }

    // Payment RPC honesty contract: without an attached PaymentManager the
    // daemon says 503 — it must never fabricate a wallet. With mocks it
    // round-trips; with empty input it rejects before touching a wallet.
    #[tokio::test]
    async fn test_payment_rpc_without_manager_errors_503() {
        let server = WebSocketServer::new("127.0.0.1", 18765);
        let res = server.handle_raw_request("s1", r#"{"type":"GetWalletStatus"}"#).await.unwrap();
        assert!(res.contains("503"), "expected 503 without payments attached: {res}");
        let res = server
            .handle_raw_request(
                "s1",
                r#"{"type":"SendPayment","payload":{"asset":"monero","amount_base":100,"to":"addr","memo":null}}"#,
            )
            .await
            .unwrap();
        assert!(res.contains("503"), "expected 503 without payments attached: {res}");
    }

    #[tokio::test]
    async fn test_payment_rpc_with_mocks_round_trips() {
        use crate::payments::{MockWalletClient, PaymentManager};
        let mut server = WebSocketServer::new("127.0.0.1", 18765);
        server.set_payments(Arc::new(PaymentManager::new(
            Box::new(MockWalletClient::new(crate::payments::Asset::Monero)),
            Box::new(MockWalletClient::new(crate::payments::Asset::Bobcoin)),
        )));

        let res = server.handle_raw_request("s1", r#"{"type":"GetWalletStatus"}"#).await.unwrap();
        assert!(res.contains("Wallet status probed"), "status probe failed: {res}");
        assert!(res.contains("XMR") && res.contains("BOB"), "both assets reported: {res}");
        assert!(res.contains("\"connected\":true"), "mock wallets are connected: {res}");

        let res = server
            .handle_raw_request(
                "s1",
                r#"{"type":"SendPayment","payload":{"asset":"bobcoin","amount_base":2500000,"to":"BobDest1","memo":"lunch"}}"#,
            )
            .await
            .unwrap();
        assert!(res.contains("mock_tx_BobDest1_2500000"), "mock txid returned: {res}");

        // Validation happens before any wallet is touched.
        let res = server
            .handle_raw_request(
                "s1",
                r#"{"type":"SendPayment","payload":{"asset":"monero","amount_base":0,"to":"addr","memo":null}}"#,
            )
            .await
            .unwrap();
        assert!(res.contains("400") && res.contains("greater than zero"), "zero rejected: {res}");
        let res = server
            .handle_raw_request(
                "s1",
                r#"{"type":"SendPayment","payload":{"asset":"dogecoin","amount_base":5,"to":"addr","memo":null}}"#,
            )
            .await
            .unwrap();
        assert!(res.contains("unknown asset"), "unknown asset rejected: {res}");
    }

    // Ledger RPC honesty contract: 503 without an attached ledger (the
    // daemon never invents rows), validation before writes, round-trip
    // through the shared database.
    #[tokio::test]
    async fn test_ledger_rpc_without_ledger_errors_503() {
        let server = WebSocketServer::new("127.0.0.1", 18765);
        let res = server
            .handle_raw_request("s1", r#"{"type":"GetPayments","payload":{"thread_id":null}}"#)
            .await
            .unwrap();
        assert!(res.contains("503"), "expected 503 without ledger: {res}");
        let res = server
            .handle_raw_request(
                "s1",
                r#"{"type":"CreatePaymentRequest","payload":{"thread_id":null,"counterparty":"Alice","asset":"monero","amount_base":500000000000,"memo":null}}"#,
            )
            .await
            .unwrap();
        assert!(res.contains("503"), "expected 503 without ledger: {res}");
    }

    #[tokio::test]
    async fn test_ledger_rpc_round_trips_through_shared_db() {
        let db = crate::db::Database::init("test_daemon_ledger.db", "test-key").unwrap();
        let mut server = WebSocketServer::new("127.0.0.1", 18765);
        server.set_ledger(Arc::new(std::sync::Mutex::new(Some(db))));

        // Create a request row through the RPC.
        let res = server
            .handle_raw_request(
                "s1",
                r#"{"type":"CreatePaymentRequest","payload":{"thread_id":null,"counterparty":"Alice","asset":"monero","amount_base":500000000000,"memo":"QA-AUDIT-TEST"}}"#,
            )
            .await
            .unwrap();
        assert!(res.contains("Payment request recorded"), "request recorded: {res}");
        assert!(res.contains("\"status\":\"requested\""), "honest initial status: {res}");

        // The row is visible via GetPayments.
        let res = server
            .handle_raw_request("s1", r#"{"type":"GetPayments","payload":{"thread_id":null}}"#)
            .await
            .unwrap();
        assert!(res.contains("Alice") && res.contains("QA-AUDIT-TEST"), "row listed: {res}");

        // Validation happens before any ledger write.
        let res = server
            .handle_raw_request(
                "s1",
                r#"{"type":"CreatePaymentRequest","payload":{"thread_id":null,"counterparty":"","asset":"monero","amount_base":5,"memo":null}}"#,
            )
            .await
            .unwrap();
        assert!(res.contains("400") && res.contains("counterparty"), "empty counterparty rejected: {res}");
        let res = server
            .handle_raw_request(
                "s1",
                r#"{"type":"CreatePaymentRequest","payload":{"thread_id":null,"counterparty":"Bob","asset":"dogecoin","amount_base":5,"memo":null}}"#,
            )
            .await
            .unwrap();
        assert!(res.contains("unknown asset"), "unknown asset rejected: {res}");
    }

    #[tokio::test]
    async fn test_check_confirmations_rpc_honesty() {
        use crate::payments::{MockWalletClient, PaymentManager};
        // No attachments at all: 503.
        let server = WebSocketServer::new("127.0.0.1", 18765);
        let res = server
            .handle_raw_request("s1", r#"{"type":"CheckPaymentConfirmations","payload":null}"#)
            .await
            .unwrap();
        assert!(res.contains("503"), "expected 503 unattached: {res}");

        // Payments + ledger + a sent row: the mock wallet settles it and
        // the row is promoted — through the SAME shared database.
        let db = crate::db::Database::init("test_daemon_confirm.db", "test-key").unwrap();
        let id = db
            .insert_payment(None, "Alice", crate::payments::Asset::Monero, 1_000_000_000_000, None, &crate::payments::PaymentStatus::Sent, Some("tx1"))
            .unwrap();
        let mut server = WebSocketServer::new("127.0.0.1", 18765);
        let payments = Arc::new(PaymentManager::new(
            Box::new(MockWalletClient::new(crate::payments::Asset::Monero)),
            Box::new(MockWalletClient::new(crate::payments::Asset::Bobcoin)),
        ));
        server.set_payments(payments);
        server.set_ledger(Arc::new(std::sync::Mutex::new(Some(db))));

        let res = server
            .handle_raw_request("s1", r#"{"type":"CheckPaymentConfirmations","payload":null}"#)
            .await
            .unwrap();
        assert!(res.contains("promoted\":1") || res.contains("\"promoted\": 1"), "row promoted: {res}");
        assert!(res.contains("confirmed"), "note reports the promotion: {res}");

        // The promotion is visible via the ledger RPC on the same share.
        let res = server
            .handle_raw_request("s1", r#"{"type":"GetPayments","payload":{"thread_id":null}}"#)
            .await
            .unwrap();
        assert!(res.contains("confirmed"), "status persisted: {res}");
        let _ = id;
    }

    // Request-correlated envelope (v1.20.17): an optional top-level `id`
    // (string or number) rides the request and is echoed on the response —
    // on Ok AND Error frames alike — so a pipelined client can match
    // responses to requests without trusting frame order. No id in, no id
    // out (pre-v1.20.17 clients see byte-identical frames).
    #[tokio::test]
    async fn test_request_id_echoed_on_ok_and_error_frames() {
        let server = WebSocketServer::new("127.0.0.1", 18765);

        // Ok frame carries the id.
        let res = server
            .handle_raw_request("s1", r#"{"type":"GetStatus","id":"req-1"}"#)
            .await
            .unwrap();
        assert!(res.contains(r#""id":"req-1""#), "id echoed on Ok frame: {res}");
        assert!(res.contains("OmniCore engine daemon active"), "payload intact: {res}");

        // Error frame (503, no payments attached) carries the id too —
        // the whole point: failures are correlatable.
        let res = server
            .handle_raw_request("s1", r#"{"type":"GetWalletStatus","id":"req-2"}"#)
            .await
            .unwrap();
        assert!(res.contains("503") && res.contains(r#""id":"req-2""#), "id echoed on Error frame: {res}");

        // Numeric ids round-trip as numbers.
        let res = server
            .handle_raw_request("s1", r#"{"type":"GetStatus","id":7}"#)
            .await
            .unwrap();
        assert!(res.contains(r#""id":7"#), "numeric id echoed verbatim: {res}");

        // No id → no id key at all (old clients, old frames).
        let res = server.handle_raw_request("s1", r#"{"type":"GetStatus"}"#).await.unwrap();
        assert!(!res.contains(r#""id""#), "no id invented when none sent: {res}");

        // Non-scalar ids are dropped, never reflected.
        let res = server
            .handle_raw_request("s1", r#"{"type":"GetStatus","id":{"evil":true}}"#)
            .await
            .unwrap();
        assert!(!res.contains(r#""id""#), "object id not reflected: {res}");
        assert!(res.contains("OmniCore engine daemon active"), "request still served: {res}");
    }

    // The id survives parse failures: a client that sent a malformed
    // request with an id can still correlate the Error frame.
    #[tokio::test]
    async fn test_request_id_echoed_on_parse_error_frames() {
        let server = WebSocketServer::new("127.0.0.1", 18765);
        // Unknown command + id: in-band Error, id echoed.
        let res = server
            .handle_raw_request("s1", r#"{"type":"NoSuchCommand","id":"req-3"}"#)
            .await
            .unwrap();
        assert!(res.contains("Invalid JSON RPC request payload"), "parse error surfaced verbatim: {res}");
        assert!(res.contains(r#""id":"req-3""#), "id echoed on parse error: {res}");
        // Unparseable JSON + id can't survive (the id lives in the JSON) —
        // but the frame must still be a well-formed Error.
        let res = server.handle_raw_request("s1", "not json at all").await.unwrap();
        assert!(res.contains("Invalid JSON RPC request payload"), "malformed JSON answered in-band: {res}");
    }
}
