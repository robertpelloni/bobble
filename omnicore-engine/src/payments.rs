//! Payments inside messaging: Monero (XMR) and Bobcoin (BOB) value transfer
//! wired into conversations as payment requests and sends.
//!
//! HONESTY CONTRACT (mirrors `bridge::ProtocolBridge`, v1.20.2 rules):
//! `send`/`get_balance` return `Ok` **only** for a real handoff to a real
//! wallet backend. No fake balances, no fake txids, no "simulated success".
//! Production constructors fail loudly when their backend is unreachable;
//! the simulated transport exists only behind explicit `new_mock()`
//! constructors, for tests and UI preview mode only.
//!
//! BACKENDS:
//! - **Monero**: official `monero-wallet-rpc` JSON-RPC 2.0 over HTTP
//!   (default `http://127.0.0.1:18083/json_rpc`). This is the supported way
//!   to hold real XMR keys outside this codebase — OmniCore never touches
//!   key material itself for Monero.
//! - **Bobcoin**: the experimental bobcoin-consensus node (Express API).
//!   Blocks are constructed and Ed25519-signed *here* using the exact
//!   consensus rules from `bobcoin-consensus/Lattice.js` + `cryptoUtils.js`
//!   (SHA-256 hex hash over ordered fields; signature = ed25519-detached
//!   over the hash-hex UTF-8 bytes; keys base58). Bobcoin is an EXPERIMENT
//!   with no live chain or economic value (see its README) — labels in the
//!   UI and docs must never imply otherwise.
//!
//! AMOUNTS: `amount_base: u64` integer base units. Decimals per asset
//! (XMR_DECIMALS=12 piconero, BOB_DECIMALS=6 OmniCore convention). Display
//! conversion lives in `format_amount`.
//!
//! KNOWN ROUGH EDGE (documented, not hidden): the bobcoin block hash uses
//! JS number formatting (`(41.25).toString() == "41.25"`). Rust f64 Display
//! matches JS `Number.toString()` for all magnitudes JS prints in decimal
//! (< 1e21); balances beyond that would hash differently. Bobcoin balances
//! are nowhere near that, and the cross-implementation test below pins the
//! format against bobcoin's own Node code.

use anyhow::Result;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::fmt;

use crate::backup::sha256_hex;

/// Monero decimals (1 XMR = 10^12 piconero).
pub const XMR_DECIMALS: u32 = 12;
/// Bobcoin decimals as normalized by OmniCore (1 BOB = 10^6 units).
/// Bobcoin itself is f64-based; this fixed-point convention keeps payment
/// records exact in SQLite and only converts at the block boundary.
pub const BOB_DECIMALS: u32 = 6;

/// Bobcoin consensus demurrage constant, copied verbatim from
/// `Lattice.js` (`DEMURRAGE_RATE_PER_MS = 0.0001 / 60000`). Must stay in
/// lockstep with the consensus node or send blocks fail the balance
/// invariant on `processBlock`.
pub const BOB_DEMURRAGE_RATE_PER_MS: f64 = 0.0001 / 60000.0;

/// Which asset a payment moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Asset {
    /// Real Monero via monero-wallet-rpc.
    Monero,
    /// Experimental bobcoin (no live chain — see module docs).
    Bobcoin,
}

impl Asset {
    pub fn decimals(self) -> u32 {
        match self {
            Asset::Monero => XMR_DECIMALS,
            Asset::Bobcoin => BOB_DECIMALS,
        }
    }

    pub fn ticker(self) -> &'static str {
        match self {
            Asset::Monero => "XMR",
            Asset::Bobcoin => "BOB",
        }
    }

    /// Stable text for SQLite columns (never serde-derive-dependent).
    pub fn as_db_str(self) -> &'static str {
        match self {
            Asset::Monero => "monero",
            Asset::Bobcoin => "bobcoin",
        }
    }

    pub fn from_db_str(s: &str) -> Option<Self> {
        match s {
            "monero" => Some(Asset::Monero),
            "bobcoin" => Some(Asset::Bobcoin),
            _ => None,
        }
    }
}

impl fmt::Display for Asset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.ticker())
    }
}

/// Lifecycle of a payment record. `Failed` always carries the reason —
/// the UI shows it verbatim instead of a vague "error".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PaymentStatus {
    /// Created in a thread, not yet handed to a wallet.
    Requested,
    /// Handed to the wallet backend and accepted (txid assigned).
    Sent,
    /// Observed confirmed on-chain / in the bobcoin lattice.
    Confirmed,
    /// Failed at some stage; the String is the exact error.
    Failed(String),
}

impl PaymentStatus {
    /// Stored as text in SQLite (failed keeps its reason after a '|').
    pub fn to_db(&self) -> String {
        match self {
            PaymentStatus::Requested => "requested".into(),
            PaymentStatus::Sent => "sent".into(),
            PaymentStatus::Confirmed => "confirmed".into(),
            PaymentStatus::Failed(r) => format!("failed|{r}"),
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "requested" => PaymentStatus::Requested,
            "sent" => PaymentStatus::Sent,
            "confirmed" => PaymentStatus::Confirmed,
            other => match other.strip_prefix("failed|") {
                Some(r) => PaymentStatus::Failed(r.to_string()),
                // Unknown legacy value: surface it as a failure instead of
                // silently mapping to something friendlier.
                None => PaymentStatus::Failed(format!("unknown status '{other}'")),
            },
        }
    }
}

/// A payment as recorded in the SQLCipher ledger.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentRecord {
    pub id: i64,
    pub thread_id: Option<i64>,
    pub counterparty: String,
    pub asset: Asset,
    /// Integer base units (piconero for XMR, 1e-6 BOB for BOB).
    pub amount_base: u64,
    pub memo: Option<String>,
    pub status: PaymentStatus,
    pub txid: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Wallet-side balance, in base units. `unlocked` is spendable now
/// (Monero has locked change; bobcoin has none, so it equals `total`).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct WalletBalance {
    pub total_base: u64,
    pub unlocked_base: u64,
}

/// What the chain currently says about a previously sent txid. Drives the
/// ledger transition Sent -> Confirmed; `Pending` keeps the row as Sent and
/// carries a human detail (e.g. "3/10 confirmations") for the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum TxObservation {
    Confirmed,
    Pending { detail: String },
    NotFound,
}

#[derive(Debug, thiserror::Error)]
pub enum PaymentError {
    #[error("wallet backend unreachable at {0}: {1}")]
    Unreachable(String, String),
    #[error("wallet RPC error {code}: {message}")]
    Rpc { code: i64, message: String },
    #[error("invalid wallet response: {0}")]
    InvalidResponse(String),
    #[error("invalid payment input: {0}")]
    InvalidInput(String),
    #[error("ledger error: {0}")]
    Ledger(String),
}

/// The wallet contract. Implementations must uphold the honesty contract:
/// `Ok` only for a real backend handoff. This mirrors
/// `bridge::ProtocolBridge` so both subsystems fail the same way.
#[async_trait]
pub trait WalletClient: Send + Sync {
    fn asset(&self) -> Asset;
    /// True only for explicit `new_mock()` test transports.
    fn is_mock(&self) -> bool;
    /// Our receiving address / account id.
    async fn get_address(&self) -> Result<String, PaymentError>;
    async fn get_balance(&self) -> Result<WalletBalance, PaymentError>;
    /// Hand `amount_base` to the backend for delivery to `to`. Returns the
    /// txid (XMR) or block hash (BOB) only when the backend accepted it.
    async fn send(&self, to: &str, amount_base: u64, memo: Option<&str>) -> Result<String, PaymentError>;
    /// Look up a previously returned txid in the chain. Honesty contract:
    /// `NotFound` stays honest — a txid we can't see is never "confirmed".
    async fn observe_tx(&self, txid: &str) -> Result<TxObservation, PaymentError>;
}

/// Format base units for display: `41250000` XMR base -> "0.00004125".
pub fn format_amount(amount_base: u64, asset: Asset) -> String {
    let decimals = asset.decimals() as usize;
    let s = format!("{:0width$}", amount_base, width = decimals + 1);
    let (int_part, frac_part) = s.split_at(s.len() - decimals);
    let frac_trimmed = frac_part.trim_end_matches('0');
    if frac_trimmed.is_empty() {
        int_part.to_string()
    } else {
        format!("{int_part}.{frac_trimmed}")
    }
}

// ---------------------------------------------------------------------------
// Monero: monero-wallet-rpc JSON-RPC 2.0 client
// ---------------------------------------------------------------------------

/// Client for the official `monero-wallet-rpc` daemon. OmniCore never holds
/// Monero keys: the wallet-rpc process does, and this client only asks it to
/// sign. Default endpoint `http://127.0.0.1:18083/json_rpc`.
pub struct MoneroWalletClient {
    endpoint: String,
    http: reqwest::Client,
    mock: bool,
    #[cfg(test)]
    mock_balance: std::sync::atomic::AtomicU64,
}

#[derive(Debug, Deserialize)]
struct JsonRpcEnvelope {
    // JSON-RPC error object from the wallet; result present on success.
    error: Option<JsonRpcError>,
    result: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
struct JsonRpcError {
    code: i64,
    message: String,
}

impl MoneroWalletClient {
    pub fn new(endpoint: &str) -> Self {
        Self {
            endpoint: endpoint.trim_end_matches('/').to_string(),
            http: reqwest::Client::new(),
            mock: false,
            #[cfg(test)]
            mock_balance: std::sync::atomic::AtomicU64::new(0),
        }
    }

    /// Default local wallet-rpc endpoint.
    pub fn with_default_endpoint() -> Self {
        Self::new("http://127.0.0.1:18083/json_rpc")
    }

    /// Explicit mock transport for tests/simulations only. NEVER wire this
    /// into production paths (same rule as `bridge::*::new_mock()`).
    pub fn new_mock() -> Self {
        Self {
            endpoint: "mock://monero-wallet-rpc".into(),
            http: reqwest::Client::new(),
            mock: true,
            #[cfg(test)]
            mock_balance: std::sync::atomic::AtomicU64::new(1_000_000_000_000),
        }
    }

    /// One JSON-RPC round trip. Unreachable backend is an error here —
    /// callers can't accidentally treat "wallet is down" as success.
    async fn rpc(&self, method: &str, params: serde_json::Value) -> Result<serde_json::Value, PaymentError> {
        let body = serde_json::json!({
            "jsonrpc": "2.0",
            "id": "0",
            "method": method,
            "params": params,
        });
        let resp = self
            .http
            .post(&self.endpoint)
            .json(&body)
            .send()
            .await
            .map_err(|e| PaymentError::Unreachable(self.endpoint.clone(), e.to_string()))?;
        if !resp.status().is_success() {
            return Err(PaymentError::Unreachable(
                self.endpoint.clone(),
                format!("HTTP {}", resp.status()),
            ));
        }
        let env: JsonRpcEnvelope = resp
            .json()
            .await
            .map_err(|e| PaymentError::InvalidResponse(e.to_string()))?;
        if let Some(err) = env.error {
            return Err(PaymentError::Rpc { code: err.code, message: err.message });
        }
        env.result
            .ok_or_else(|| PaymentError::InvalidResponse("missing result".into()))
    }
}

#[async_trait]
impl WalletClient for MoneroWalletClient {
    fn asset(&self) -> Asset {
        Asset::Monero
    }

    fn is_mock(&self) -> bool {
        self.mock
    }

    async fn get_address(&self) -> Result<String, PaymentError> {
        if self.mock {
            return Ok("MockMoneroAddress1111111111111111111111111111111111111111111111111111111111111111".into());
        }
        let result = self.rpc("get_address", serde_json::json!({ "account_index": 0 })).await?;
        result
            .get("address")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .ok_or_else(|| PaymentError::InvalidResponse("get_address: missing address".into()))
    }

    async fn get_balance(&self) -> Result<WalletBalance, PaymentError> {
        if self.mock {
            #[cfg(test)]
            {
                use std::sync::atomic::Ordering;
                let b = self.mock_balance.load(Ordering::Relaxed);
                return Ok(WalletBalance { total_base: b, unlocked_base: b });
            }
            #[allow(unreachable_code)]
            return Ok(WalletBalance { total_base: 0, unlocked_base: 0 });
        }
        let result = self.rpc("get_balance", serde_json::json!({ "account_indices": [0] })).await?;
        // wallet-rpc answers with per-account arrays when account_indices is
        // given; fall back to the flat shape for older wallets.
        let (total, unlocked) = if let Some(arr) = result.get("per_subaddress").and_then(|v| v.as_array()) {
            let row = arr
                .first()
                .ok_or_else(|| PaymentError::InvalidResponse("get_balance: empty per_subaddress".into()))?;
            (
                row.get("balance").and_then(|v| v.as_u64()).unwrap_or(0),
                row.get("unlocked_balance").and_then(|v| v.as_u64()).unwrap_or(0),
            )
        } else {
            (
                result.get("balance").and_then(|v| v.as_u64()).unwrap_or(0),
                result.get("unlocked_balance").and_then(|v| v.as_u64()).unwrap_or(0),
            )
        };
        Ok(WalletBalance { total_base: total, unlocked_base: unlocked })
    }

    async fn send(&self, to: &str, amount_base: u64, memo: Option<&str>) -> Result<String, PaymentError> {
        if self.mock {
            #[cfg(test)]
            {
                use std::sync::atomic::Ordering;
                self.mock_balance.fetch_sub(amount_base.min(self.mock_balance.load(Ordering::Relaxed)), Ordering::Relaxed);
            }
            return Ok(format!("mock_xmr_tx_{amount_base}"));
        }
        if to.trim().is_empty() {
            return Err(PaymentError::InvalidInput("empty recipient address".into()));
        }
        if amount_base == 0 {
            return Err(PaymentError::InvalidInput("zero amount".into()));
        }
        // payment_id is unused: integrated addresses / subaddresses carry
        // the routing today. The memo is intentionally NOT sent on-chain
        // (Monero has no plaintext memo field); it stays in the local ledger.
        let _ = memo;
        let result = self
            .rpc(
                "transfer",
                serde_json::json!({
                    "destinations": [{ "amount": amount_base, "address": to }],
                    "get_tx_key": true,
                }),
            )
            .await?;
        result
            .get("tx_hash")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .ok_or_else(|| PaymentError::InvalidResponse("transfer: missing tx_hash".into()))
    }

    async fn observe_tx(&self, txid: &str) -> Result<TxObservation, PaymentError> {
        if self.mock {
            // Mock chains have no pending state; a mock txid settles at once.
            return Ok(TxObservation::Confirmed);
        }
        // `get_transfers` lists outgoing txs in `out` (mined) and
        // `pending`/`pool` (unmined). Matching the txid across those buckets
        // is the only honest confirmation source — balance deltas lie.
        let result = self
            .rpc("get_transfers", serde_json::json!({ "out": true, "pending": true, "pool": true }))
            .await?;
        Ok(classify_monero_transfers(&result, txid))
    }
}

/// Pure classifier over a `get_transfers` result: 10 blocks = confirmed
/// (Monero's usual exchange-grade depth). Extracted for testability.
pub fn classify_monero_transfers(result: &serde_json::Value, txid: &str) -> TxObservation {
    const CONFIRMATIONS_NEEDED: i64 = 10;
    for bucket in ["out", "pending", "pool"] {
        if let Some(rows) = result.get(bucket).and_then(|v| v.as_array()) {
            for row in rows {
                if row.get("txid").and_then(|v| v.as_str()) != Some(txid) {
                    continue;
                }
                let confirmations = row.get("confirmations").and_then(|v| v.as_i64()).unwrap_or(0);
                return if confirmations >= CONFIRMATIONS_NEEDED {
                    TxObservation::Confirmed
                } else {
                    TxObservation::Pending {
                        detail: format!("{confirmations}/{CONFIRMATIONS_NEEDED} confirmations"),
                    }
                };
            }
        }
    }
    // Not in any bucket: either wrong txid or pruned wallet — never guess.
    TxObservation::NotFound
}

// ---------------------------------------------------------------------------
// Bobcoin: experimental lattice client (blocks signed locally)
// ---------------------------------------------------------------------------

/// Ed25519 + base58 keypair derived exactly like `cryptoUtils.js`:
/// `seed = sha256(mnemonic).digest()[0..32]`, `nacl.sign.keyPair.fromSeed(seed)`.
#[derive(Clone)]
pub struct BobcoinKeypair {
    seed: [u8; 32],
    public_bs58: String,
}

impl BobcoinKeypair {
    pub fn from_mnemonic(mnemonic: &str) -> Self {
        use sha2::Digest;
        let digest = sha2::Sha256::digest(mnemonic.as_bytes());
        let mut seed = [0u8; 32];
        seed.copy_from_slice(&digest[..32]);
        let signing = ed25519_dalek::SigningKey::from_bytes(&seed);
        let verifying = signing.verifying_key();
        Self {
            seed,
            public_bs58: bs58::encode(verifying.to_bytes()).into_string(),
        }
    }

    pub fn public_account(&self) -> &str {
        &self.public_bs58
    }

    /// Sign a hash-hex string exactly like `cryptoUtils.js` `sign()`:
    /// ed25519-detached over the UTF-8 bytes of the hex string, base58 out.
    /// Deterministic (RFC 8032), so Rust and Node produce identical bytes.
    pub fn sign_hash_hex(&self, hash_hex: &str) -> String {
        use ed25519_dalek::Signer;
        let signing = ed25519_dalek::SigningKey::from_bytes(&self.seed);
        let sig = signing.sign(hash_hex.as_bytes());
        bs58::encode(sig.to_bytes()).into_string()
    }
}

/// A bobcoin lattice block, matching `Block.js` field for field.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BobcoinBlock {
    /// 'open' | 'send' | 'receive' | 'proposal' | 'vote' | ...
    #[serde(rename = "type")]
    pub block_type: String,
    /// Base58 public key of the chain owner.
    pub account: String,
    /// Frontier hash (null only for 'open').
    pub previous: Option<String>,
    /// Resulting liquid balance (f64, per consensus).
    pub balance: f64,
    pub staked_balance: f64,
    pub height: u64,
    /// 'send' -> destination account; 'receive' -> send block hash.
    pub link: String,
    pub spora: Option<serde_json::Value>,
    pub payload: Option<serde_json::Value>,
    pub timestamp: u64,
    pub hash: String,
    pub signature: Option<String>,
}

impl BobcoinBlock {
    /// Replicates `Block.js` `calculateHash()` exactly:
    /// sha256(type + account + previous + balance + staked + height + link
    ///        + spora_json + payload_json), hex digest. Timestamp and
    /// signature are (deliberately) not covered — same as consensus.
    pub fn calculate_hash(&self) -> String {
        let spora_json = self
            .spora
            .as_ref()
            .map(|v| js_stringify(v))
            .unwrap_or_default();
        let payload_json = self
            .payload
            .as_ref()
            .map(|v| js_stringify(v))
            .unwrap_or_default();
        let concat = format!(
            "{}{}{}{}{}{}{}{}{}",
            self.block_type,
            self.account,
            self.previous.as_deref().unwrap_or(""),
            js_number_to_string(self.balance),
            js_number_to_string(self.staked_balance),
            self.height.to_string(),
            self.link,
            spora_json,
            payload_json,
        );
        sha256_hex(concat.as_bytes())
    }
}

/// ECMAScript `Number.prototype.toString(10)` for f64 — the exact strings the
/// node's Block.js concatenates into the hash preimage. Rust's Display prints
/// "1000000000000000000000" / "0.0000001" / "-0" where JS prints "1e+21" /
/// "1e-7" / "0", so hashing with `to_string()` silently diverges from
/// consensus for |x| >= 1e21 and 0 < |x| < 1e-6 (found by the consensus
/// fuzzer, scripts/consensus-fuzz.mjs — vectors generated by real Block.js).
fn js_number_to_string(v: f64) -> String {
    if v.is_nan() {
        return "NaN".to_string();
    }
    if v.is_infinite() {
        return if v > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    if v == 0.0 {
        return "0".to_string(); // covers -0.0: JS String(-0) === "0"
    }
    let neg = v < 0.0;
    // Shortest round-trip digits + decimal exponent of the leading digit.
    let es = format!("{:e}", v.abs()); // e.g. "1.5e21", "5e-324", "3.0000000000000004e-1"
    let (mant, exp) = es.split_once('e').unwrap();
    let k: i32 = exp.parse().unwrap();
    let digits: String = mant.chars().filter(|c| c.is_ascii_digit()).collect();
    let l = digits.len() as i32;
    let body = if k < -6 || k >= 21 {
        // Exponential: "1e+21", "1.5e-7" — ECMA always signs the exponent.
        let mut s = digits[..1].to_string();
        if l > 1 {
            s.push('.');
            s.push_str(&digits[1..]);
        }
        s.push_str(&format!("e{:+}", k));
        s
    } else if k >= 0 {
        if l > k + 1 {
            format!("{}.{}", &digits[..(k + 1) as usize], &digits[(k + 1) as usize..])
        } else if l == k + 1 {
            digits // no fraction part, no trailing dot (JS: (2**53).toString())
        } else {
            format!("{}{}", digits, "0".repeat((k + 1 - l) as usize))
        }
    } else {
        format!("0.{}{}", "0".repeat((-k - 1) as usize), digits)
    };
    if neg { format!("-{body}") } else { body }
}

/// JSON.stringify-exact string escaping, used for string values AND object
/// keys. Kept explicit rather than trusting serde_json's escaper to stay
/// byte-identical to JS on every edge (control chars, escape letters, hex
/// case) — the consensus-fuzz vectors pin the contract either way. JS emits
/// lowercase \u00xx; Rust Strings are valid UTF-8 so lone surrogates can't
/// occur on this side of the comparison.
fn js_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// JSON stringification matching `JSON.stringify` byte for byte, for every
/// value a block can carry. Numbers go through `js_number_to_string` because
/// serde_json/ryu prints "1e21" / "1.8446744073709552e19" where JS prints
/// "1e+21" / "18446744073709552000"; objects walk in insertion order
/// (serde_json `preserve_order`) because JS object key order is insertion
/// order. Both divergences were found by the consensus fuzzer.
fn js_stringify(v: &serde_json::Value) -> String {
    use serde_json::Value;
    match v {
        Value::Null => "null".to_string(),
        Value::Bool(b) => b.to_string(),
        // as_f64() routes u64/i64 through f64, matching the node, whose
        // JSON.parse makes every number a double before JSON.stringify.
        Value::Number(n) => js_number_to_string(n.as_f64().unwrap_or(f64::NAN)),
        Value::String(s) => js_quote(s),
        Value::Array(a) => format!(
            "[{}]",
            a.iter().map(js_stringify).collect::<Vec<_>>().join(",")
        ),
        Value::Object(o) => format!(
            "{{{}}}",
            o.iter()
                .map(|(k, val)| format!("{}:{}", js_quote(k), js_stringify(val)))
                .collect::<Vec<_>>()
                .join(",")
        ),
    }
}

/// Apply consensus demurrage exactly like `Lattice.js` `applyDemurrage`.
pub fn bob_apply_demurrage(balance: f64, last_timestamp: u64, current_timestamp: u64) -> f64 {
    if last_timestamp == 0 || balance <= 0.0 {
        return balance;
    }
    if current_timestamp <= last_timestamp {
        return balance;
    }
    let elapsed = (current_timestamp - last_timestamp) as f64;
    let decay = balance * BOB_DEMURRAGE_RATE_PER_MS * elapsed;
    (balance - decay).max(0.0)
}

/// Client for a bobcoin-consensus node (`server.js` Express API).
/// Send blocks are built and signed locally; the node only validates and
/// relays. EXPERIMENTAL: bobcoin has no live chain or economic value.
pub struct BobcoinClient {
    endpoint: String,
    keypair: BobcoinKeypair,
    http: reqwest::Client,
    mock: bool,
    #[cfg(test)]
    mock_balance: std::sync::Mutex<f64>,
}

#[derive(Debug, Deserialize)]
struct BobChainResponse {
    chain: Vec<BobcoinBlock>,
}

impl BobcoinClient {
    /// `endpoint` is the bobcoin-consensus base URL (no trailing slash).
    pub fn new(endpoint: &str, mnemonic: &str) -> Self {
        Self {
            endpoint: endpoint.trim_end_matches('/').to_string(),
            keypair: BobcoinKeypair::from_mnemonic(mnemonic),
            http: reqwest::Client::new(),
            mock: false,
            #[cfg(test)]
            mock_balance: std::sync::Mutex::new(100.0),
        }
    }

    /// Explicit mock transport for tests/simulations only.
    pub fn new_mock(mnemonic: &str) -> Self {
        Self {
            endpoint: "mock://bobcoin-consensus".into(),
            keypair: BobcoinKeypair::from_mnemonic(mnemonic),
            http: reqwest::Client::new(),
            mock: true,
            #[cfg(test)]
            mock_balance: std::sync::Mutex::new(100.0),
        }
    }

    pub fn account(&self) -> &str {
        self.keypair.public_account()
    }

    /// Build (but do not submit) a signed 'send' block transferring
    /// `amount_units` BOB to `to`. Public so tests can verify block
    /// construction against the cross-implementation fixture.
    pub fn build_send_block(
        &self,
        frontier_hash: String,
        frontier_height: u64,
        frontier_balance: f64,
        frontier_staked: f64,
        frontier_timestamp: u64,
        to: &str,
        amount_units: f64,
        memo: Option<&str>,
        now_ms: u64,
    ) -> BobcoinBlock {
        // The node recomputes demurrage from frontier.timestamp to
        // block.timestamp (block.timestamp is ours), so computing the
        // decayed balance with the same formula makes the balance
        // invariant exact.
        let decayed = bob_apply_demurrage(frontier_balance, frontier_timestamp, now_ms);
        let payload = memo.map(|m| serde_json::json!({ "memo": m }));
        // SPoRA challenge-linkage (Lattice.js:220-227): every block except a
        // SYSTEM_GENESIS open must carry `spora.challenge` equal to
        // `parseInt((previous || sha256(account)).substr(0, 8), 16)`. The
        // challenge is derivable locally from the frontier hash — the
        // supernode service merely computes the same value on request — so
        // attach it here. The node enforces the challenge field alone
        // (chunk proofs are not checked server-side). Found by live rig
        // testing 2026-12-08: sends with `spora: null` crashed the node's
        // verifier before this.
        let spora_challenge = u64::from_str_radix(frontier_hash.get(..8).unwrap_or("0"), 16).unwrap_or(0);
        let mut block = BobcoinBlock {
            block_type: "send".into(),
            account: self.keypair.public_account().to_string(),
            previous: Some(frontier_hash),
            balance: decayed - amount_units,
            staked_balance: frontier_staked,
            height: frontier_height + 1,
            link: to.to_string(),
            spora: Some(serde_json::json!({ "challenge": spora_challenge })),
            payload,
            timestamp: now_ms,
            hash: String::new(),
            signature: None,
        };
        block.hash = block.calculate_hash();
        block.signature = Some(self.keypair.sign_hash_hex(&block.hash));
        block
    }
}

#[async_trait]
impl WalletClient for BobcoinClient {
    fn asset(&self) -> Asset {
        Asset::Bobcoin
    }

    fn is_mock(&self) -> bool {
        self.mock
    }

    async fn get_address(&self) -> Result<String, PaymentError> {
        Ok(self.keypair.public_account().to_string())
    }

    async fn get_balance(&self) -> Result<WalletBalance, PaymentError> {
        if self.mock {
            #[cfg(test)]
            {
                let b = *self.mock_balance.lock().unwrap();
                let base = (b * 10f64.powi(BOB_DECIMALS as i32)) as u64;
                return Ok(WalletBalance { total_base: base, unlocked_base: base });
            }
            #[allow(unreachable_code)]
            return Ok(WalletBalance { total_base: 0, unlocked_base: 0 });
        }
        let url = format!("{}/balance/{}", self.endpoint, self.keypair.public_account());
        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|e| PaymentError::Unreachable(self.endpoint.clone(), e.to_string()))?;
        if !resp.status().is_success() {
            return Err(PaymentError::Unreachable(self.endpoint.clone(), format!("HTTP {}", resp.status())));
        }
        let body: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| PaymentError::InvalidResponse(e.to_string()))?;
        let units = body
            .get("balance")
            .and_then(|v| v.as_f64())
            .ok_or_else(|| PaymentError::InvalidResponse("balance: missing field".into()))?;
        let base = (units * 10f64.powi(BOB_DECIMALS as i32)) as u64;
        // No lock-up concept in bobcoin: everything is spendable.
        Ok(WalletBalance { total_base: base, unlocked_base: base })
    }

    async fn send(&self, to: &str, amount_base: u64, memo: Option<&str>) -> Result<String, PaymentError> {
        if self.mock {
            #[cfg(test)]
            {
                let mut b = self.mock_balance.lock().unwrap();
                *b -= amount_base as f64 / 10f64.powi(BOB_DECIMALS as i32);
            }
            return Ok(format!("mock_bob_block_{amount_base}"));
        }
        if to.trim().is_empty() {
            return Err(PaymentError::InvalidInput("empty recipient account".into()));
        }
        if amount_base == 0 {
            return Err(PaymentError::InvalidInput("zero amount".into()));
        }
        let amount_units = amount_base as f64 / 10f64.powi(BOB_DECIMALS as i32);

        // Frontier state: /frontier gives hash + balances but not height or
        // timestamp, and the block needs both, so read the full chain tail.
        let chain_url = format!("{}/chain/{}", self.endpoint, self.keypair.public_account());
        let chain_resp = self
            .http
            .get(&chain_url)
            .send()
            .await
            .map_err(|e| PaymentError::Unreachable(self.endpoint.clone(), e.to_string()))?;
        if !chain_resp.status().is_success() {
            return Err(PaymentError::Unreachable(self.endpoint.clone(), format!("HTTP {}", chain_resp.status())));
        }
        let chain: BobChainResponse = chain_resp
            .json()
            .await
            .map_err(|e| PaymentError::InvalidResponse(e.to_string()))?;
        let frontier = chain.chain.last().ok_or_else(|| {
            // No chain yet: bobcoin requires an 'open' block first. Say so
            // instead of silently creating one with unknown rules.
            PaymentError::InvalidInput(
                "account has no bobcoin chain yet (an 'open' block is required before sending)".into(),
            )
        })?;

        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let block = self.build_send_block(
            frontier.hash.clone(),
            frontier.height,
            frontier.balance,
            frontier.staked_balance,
            frontier.timestamp,
            to,
            amount_units,
            memo,
            now_ms,
        );

        let url = format!("{}/process", self.endpoint);
        let resp = self
            .http
            .post(&url)
            .json(&serde_json::json!({ "block": block }))
            .send()
            .await
            .map_err(|e| PaymentError::Unreachable(self.endpoint.clone(), e.to_string()))?;
        if !resp.status().is_success() {
            // Include the node's rejection text: consensus errors
            // ("Invalid link", "Insufficient bal") are actionable.
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(PaymentError::Rpc {
                code: status.as_u16() as i64,
                message: format!("process rejected: {body}"),
            });
        }
        // The ledger txid for bobcoin is the block hash itself.
        Ok(block.hash)
    }

    async fn observe_tx(&self, txid: &str) -> Result<TxObservation, PaymentError> {
        if self.mock {
            return Ok(TxObservation::Confirmed);
        }
        // The node keeps the whole lattice chain at /blocks; a block hash
        // present there is final (no reorgs in bobcoin consensus).
        let url = format!("{}/blocks", self.endpoint);
        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|e| PaymentError::Unreachable(self.endpoint.clone(), e.to_string()))?;
        if !resp.status().is_success() {
            return Err(PaymentError::Rpc {
                code: resp.status().as_u16() as i64,
                message: "blocks query rejected".into(),
            });
        }
        let blocks: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| PaymentError::InvalidResponse(e.to_string()))?;
        Ok(bobcoin_observe_blocks(&blocks, txid))
    }
}

/// Pure classifier over the `/blocks` chain: present = confirmed (bobcoin
/// has no reorg depth), absent = NotFound. Extracted for testability.
pub fn bobcoin_observe_blocks(blocks: &serde_json::Value, hash: &str) -> TxObservation {
    let rows = match blocks {
        serde_json::Value::Array(rows) => Some(rows.as_slice()),
        other => other.get("blocks").and_then(|v| v.as_array()).map(|v| v.as_slice()),
    };
    match rows {
        Some(rows) if rows.iter().any(|b| b.get("hash").and_then(|v| v.as_str()) == Some(hash)) => {
            TxObservation::Confirmed
        }
        Some(_) => TxObservation::NotFound,
        // Malformed body: surface as NotFound is wrong — that would imply
        // the chain ran; report the parse failure honestly instead.
        None => TxObservation::Pending { detail: "node returned an unrecognized blocks shape".into() },
    }
}

// ---------------------------------------------------------------------------
// Mock wallet (explicit test transport)
// ---------------------------------------------------------------------------

/// Deterministic in-memory wallet for tests and UI preview mode. Like the
/// bridge mocks, it exists so tests have a working transport without
/// pretending a real one exists.
pub struct MockWalletClient {
    asset: Asset,
    address: String,
    balance: std::sync::Mutex<WalletBalance>,
}

impl MockWalletClient {
    pub fn new(asset: Asset) -> Self {
        Self {
            asset,
            address: format!("Mock{asset}Address"),
            balance: std::sync::Mutex::new(WalletBalance {
                total_base: 1_000_000_000,
                unlocked_base: 1_000_000_000,
            }),
        }
    }
}

#[async_trait]
impl WalletClient for MockWalletClient {
    fn asset(&self) -> Asset {
        self.asset
    }

    fn is_mock(&self) -> bool {
        true
    }

    async fn get_address(&self) -> Result<String, PaymentError> {
        Ok(self.address.clone())
    }

    async fn get_balance(&self) -> Result<WalletBalance, PaymentError> {
        Ok(*self.balance.lock().unwrap())
    }

    async fn send(&self, to: &str, amount_base: u64, _memo: Option<&str>) -> Result<String, PaymentError> {
        if to.trim().is_empty() {
            return Err(PaymentError::InvalidInput("empty recipient".into()));
        }
        if amount_base == 0 {
            return Err(PaymentError::InvalidInput("zero amount".into()));
        }
        let mut b = self.balance.lock().unwrap();
        if amount_base > b.unlocked_base {
            return Err(PaymentError::Rpc {
                code: -1,
                message: "insufficient unlocked balance (mock)".into(),
            });
        }
        b.total_base -= amount_base;
        b.unlocked_base -= amount_base;
        Ok(format!("mock_tx_{to}_{amount_base}"))
    }

    async fn observe_tx(&self, _txid: &str) -> Result<TxObservation, PaymentError> {
        // Mock chains have no pending state; mock txids settle at once.
        Ok(TxObservation::Confirmed)
    }
}

// ---------------------------------------------------------------------------
// Unconfigured wallet placeholder
// ---------------------------------------------------------------------------

/// Wallet used when a backend has no credentials configured yet (e.g.
/// bobcoin without `OMNICORE_BOBCOIN_MNEMONIC`). Every operation fails
/// with a specific setup hint instead of pretending to work — same
/// honesty contract as unreachable backends. Lives in the engine so
/// embedders don't need `async-trait` in their own crates.
pub struct UnconfiguredWallet {
    asset: Asset,
    hint: String,
}

impl UnconfiguredWallet {
    pub fn new(asset: Asset, hint: &str) -> Self {
        Self { asset, hint: hint.to_string() }
    }
}

#[async_trait]
impl WalletClient for UnconfiguredWallet {
    fn asset(&self) -> Asset {
        self.asset
    }

    fn is_mock(&self) -> bool {
        false
    }

    async fn get_address(&self) -> Result<String, PaymentError> {
        Err(PaymentError::InvalidInput(self.hint.clone()))
    }

    async fn get_balance(&self) -> Result<WalletBalance, PaymentError> {
        Err(PaymentError::InvalidInput(self.hint.clone()))
    }

    async fn send(&self, _to: &str, _amount_base: u64, _memo: Option<&str>) -> Result<String, PaymentError> {
        Err(PaymentError::InvalidInput(self.hint.clone()))
    }

    async fn observe_tx(&self, _txid: &str) -> Result<TxObservation, PaymentError> {
        Err(PaymentError::InvalidInput(self.hint.clone()))
    }
}

// ---------------------------------------------------------------------------
// PaymentManager: ledger-backed orchestration
// ---------------------------------------------------------------------------

/// Orchestrates payment requests/sends and persists everything to the
/// SQLCipher ledger via `Database`. Wallet clients are injected so tests
/// use mocks and production wiring uses honest clients.
pub struct PaymentManager {
    monero: Box<dyn WalletClient>,
    bobcoin: Box<dyn WalletClient>,
}

impl PaymentManager {
    pub fn new(monero: Box<dyn WalletClient>, bobcoin: Box<dyn WalletClient>) -> Self {
        Self { monero, bobcoin }
    }

    /// Production wiring: honest clients that fail loudly when their
    /// backends are down.
    pub fn with_production_clients(monero_endpoint: &str, bobcoin_endpoint: &str, bobcoin_mnemonic: &str) -> Self {
        Self::new(
            Box::new(MoneroWalletClient::new(monero_endpoint)),
            Box::new(BobcoinClient::new(bobcoin_endpoint, bobcoin_mnemonic)),
        )
    }

    fn client_for(&self, asset: Asset) -> &dyn WalletClient {
        match asset {
            Asset::Monero => self.monero.as_ref(),
            Asset::Bobcoin => self.bobcoin.as_ref(),
        }
    }

    pub fn wallet_for(&self, asset: Asset) -> &dyn WalletClient {
        self.client_for(asset)
    }

    /// Send `amount_base` of `asset` to `to`, then persist the result.
    /// The ledger row is written even on failure — with the failure reason —
    /// so the thread can show what happened honestly.
    pub async fn send_and_record(
        &self,
        db: &crate::db::Database,
        thread_id: Option<i64>,
        counterparty: &str,
        asset: Asset,
        amount_base: u64,
        to: &str,
        memo: Option<&str>,
    ) -> Result<PaymentRecord, PaymentError> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let id = db
            .insert_payment(thread_id, counterparty, asset, amount_base, memo, &PaymentStatus::Requested, None)
            .map_err(|e| PaymentError::Ledger(e.to_string()))?;

        let outcome = self.client_for(asset).send(to, amount_base, memo).await;
        let (status, txid) = match outcome {
            Ok(tx) => (PaymentStatus::Sent, Some(tx)),
            Err(e) => (PaymentStatus::Failed(e.to_string()), None),
        };
        db.update_payment_status(id, &status, txid.as_deref())
            .map_err(|e| PaymentError::Ledger(e.to_string()))?;
        Ok(PaymentRecord {
            id,
            thread_id,
            counterparty: counterparty.to_string(),
            asset,
            amount_base,
            memo: memo.map(|s| s.to_string()),
            status,
            txid,
            created_at: now,
            updated_at: now,
        })
    }

    /// Confirmation polling: walk every `sent` ledger row and advance it to
    /// `Confirmed` when its txid is observed confirmed on-chain. `Pending`
    /// rows keep their Sent status (the detail is reported, not persisted —
    /// status churn for intermediate confirmation counts would just bloat
    /// the ledger). Returns one human summary line per checked row so the
    /// caller can push honest activity notes.
    ///
    /// Split into plan (awaits, touches no DB) + apply (sync DB writes) so
    /// embedders holding a non-Send DB lock can call the phases inside
    /// scoped blocks without holding the guard across `.await` — the same
    /// Send-safety shape as the desktop payment commands.
    pub async fn plan_advances(
        &self,
        rows: &[crate::payments::PaymentRecord],
    ) -> (Vec<(i64, PaymentStatus)>, Vec<String>) {
        let mut updates = Vec::new();
        let mut notes = Vec::new();
        for row in rows {
            if row.status != PaymentStatus::Sent {
                continue;
            }
            let Some(txid) = row.txid.as_deref() else {
                continue;
            };
            let note_prefix = format!("payment #{} ({} {})", row.id, format_amount(row.amount_base, row.asset), row.asset.ticker());
            match self.client_for(row.asset).observe_tx(txid).await {
                Ok(TxObservation::Confirmed) => {
                    updates.push((row.id, PaymentStatus::Confirmed));
                    notes.push(format!("{note_prefix} confirmed (txid {txid})"));
                }
                Ok(TxObservation::Pending { detail }) => {
                    notes.push(format!("{note_prefix} still pending: {detail}"));
                }
                Ok(TxObservation::NotFound) => {
                    // Honest non-guess: the txid isn't observable right now
                    // (pruned wallet, wrong node, too old). Say so.
                    notes.push(format!("{note_prefix} txid {txid} not found by wallet backend"));
                }
                Err(e) => {
                    notes.push(format!("{note_prefix} confirmation check failed: {e}"));
                }
            }
        }
        (updates, notes)
    }

    /// Sync phase of confirmation polling: persist planned status updates.
    pub fn apply_advances(
        &self,
        db: &crate::db::Database,
        updates: &[(i64, PaymentStatus)],
    ) -> Result<(), PaymentError> {
        for (id, status) in updates {
            db.update_payment_status(*id, status, None)
                .map_err(|e| PaymentError::Ledger(e.to_string()))?;
        }
        Ok(())
    }

    /// Convenience wrapper for callers that own their `&Database` freely
    /// (tests, engine-side tools). Tauri commands use plan/apply directly.
    pub async fn advance_statuses(
        &self,
        db: &crate::db::Database,
    ) -> Result<Vec<String>, PaymentError> {
        let rows = db
            .list_payments(None)
            .map_err(|e| PaymentError::Ledger(e.to_string()))?;
        let (updates, notes) = self.plan_advances(&rows).await;
        self.apply_advances(db, &updates)?;
        Ok(notes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Database;

    // Cross-implementation fixture generated with bobcoin's OWN Node code
    // (cryptoUtils.js deriveKeypair + Block.js calculateHash/signBlock):
    //   mnemonic 'omnicore test fixture mnemonic', send block with
    //   previous='a'*64, balance=41.25, staked=0, height=7,
    //   link='BobDestinationAccount1111111111111111111',
    //   payload={"memo":"QA fixture"}.
    // If this test fails, our Rust hash/signature has drifted from the
    // consensus node and every send block would be rejected.
    const FIXTURE_MNEMONIC: &str = "omnicore test fixture mnemonic";
    const FIXTURE_PUBLIC: &str = "89jtcWkyFGSdTC9rBQxcikRiE64NK3vZbkNYiToJQe9L";
    const FIXTURE_HASH: &str = "63ccccfdec30cc82f2fa516411b5ad8fc83355f0041c5b2e1b1c33432b87b4b9";
    const FIXTURE_SIGNATURE: &str = "379cariLbAUJFCtZ2gaixYJHFV1VCapjhaNmoVVxXYux9p3mYxLHnVEpnSkRPUMm2MApnFizoKvdAuX5jwoR96i5";

    #[test]
    fn test_bobcoin_keypair_matches_node_fixture() {
        let kp = BobcoinKeypair::from_mnemonic(FIXTURE_MNEMONIC);
        assert_eq!(kp.public_account(), FIXTURE_PUBLIC);
    }

    /// Cross-implementation consensus fuzzer (IDEAS.md #1): every vector in
    /// tests/data/consensus-fuzz-vectors.json was hashed by the node's REAL
    /// consensus code (bobcoin-consensus/Block.js calculateHash) via
    /// scripts/consensus-fuzz.mjs. This test rebuilds each block from the
    /// same fields and asserts our production hash agrees BYTE FOR BYTE.
    /// Any failure is consensus drift: Rust and the node would disagree
    /// about a block's identity on a live chain.
    #[test]
    fn test_consensus_fuzz_vectors_match_node_block_js() {
        let raw = include_str!("../tests/data/consensus-fuzz-vectors.json");
        let vectors: Vec<serde_json::Value> =
            serde_json::from_str(raw).expect("vectors file parses");
        let mut failures = Vec::new();
        for (i, v) in vectors.iter().enumerate() {
            // Built field-by-field (not via serde) so the vectors need not
            // carry hash/timestamp/signature, which the hash excludes anyway.
            let block = BobcoinBlock {
                block_type: v["type"].as_str().unwrap().to_string(),
                account: v["account"].as_str().unwrap().to_string(),
                previous: v["previous"].as_str().map(|s| s.to_string()),
                balance: v["balance"].as_f64().unwrap(),
                staked_balance: v["staked_balance"].as_f64().unwrap(),
                height: v["height"].as_u64().unwrap(),
                link: v["link"].as_str().unwrap().to_string(),
                spora: if v["spora"].is_null() { None } else { Some(v["spora"].clone()) },
                payload: if v["payload"].is_null() { None } else { Some(v["payload"].clone()) },
                timestamp: 0,
                hash: String::new(),
                signature: None,
            };
            let got = block.calculate_hash();
            let want = v["expected_hash"].as_str().unwrap();
            if got != want {
                failures.push(format!(
                    "vec #{i} ({}):\n    balance={}  staked={}  height={}  previous={}\n    spora={}\n    payload={}\n    node (Block.js) = {want}\n    rust (ours)    = {got}",
                    v["type"], v["balance"], v["staked_balance"], v["height"],
                    v["previous"], v["spora"], v["payload"],
                ));
            }
        }
        assert!(
            failures.is_empty(),
            "{} of {} vectors diverged — Rust and node consensus disagree on block identity:\n{}",
            failures.len(),
            vectors.len(),
            failures.join("\n")
        );
    }

    #[test]
    fn test_bobcoin_block_hash_and_signature_match_node_fixture() {
        let kp = BobcoinKeypair::from_mnemonic(FIXTURE_MNEMONIC);
        let mut block = BobcoinBlock {
            block_type: "send".into(),
            account: FIXTURE_PUBLIC.to_string(),
            previous: Some("a".repeat(64)),
            balance: 41.25,
            staked_balance: 0.0,
            height: 7,
            link: "BobDestinationAccount1111111111111111111".into(),
            spora: None,
            payload: Some(serde_json::json!({ "memo": "QA fixture" })),
            timestamp: 1796700000000,
            hash: String::new(),
            signature: None,
        };
        block.hash = block.calculate_hash();
        assert_eq!(block.hash, FIXTURE_HASH);
        let sig = kp.sign_hash_hex(&block.hash);
        assert_eq!(sig, FIXTURE_SIGNATURE);
    }

    #[test]
    fn test_bobcoin_demurrage_matches_consensus_formula() {
        // decay = balance * (0.0001/60000) * elapsed; check monotonic decay.
        let b = bob_apply_demurrage(100.0, 1_000_000, 1_060_000);
        assert!((b - 99.99).abs() < 1e-9, "decay over 1 minute: {b}");
        // No time elapsed -> no decay.
        assert_eq!(bob_apply_demurrage(100.0, 5, 5), 100.0);
        // Consensus quirk faithfully replicated: Lattice.js guards with
        // `!lastTimestamp`, so a zero last-timestamp means NO decay.
        assert_eq!(bob_apply_demurrage(100.0, 0, 999), 100.0);
    }

    #[test]
    fn test_format_amount() {
        assert_eq!(format_amount(41_250_000, Asset::Bobcoin), "41.25");
        assert_eq!(format_amount(1_000_000, Asset::Bobcoin), "1");
        assert_eq!(format_amount(1_000_000_000_000, Asset::Monero), "1");
        assert_eq!(format_amount(1, Asset::Monero), "0.000000000001");
    }

    #[tokio::test]
    async fn test_monero_client_fails_honestly_when_unreachable() {
        // Port 1 is not a wallet: production send must error, never fake.
        let client = MoneroWalletClient::new("http://127.0.0.1:1/json_rpc");
        let res = client.send("some_address", 100, None).await;
        assert!(res.is_err(), "unreachable wallet-rpc must not report success");
    }

    #[tokio::test]
    async fn test_bobcoin_client_fails_honestly_when_unreachable() {
        let client = BobcoinClient::new("http://127.0.0.1:1", FIXTURE_MNEMONIC);
        let res = client.send("BobDest", 100, None).await;
        assert!(res.is_err(), "unreachable bobcoin node must not report success");
    }

    #[tokio::test]
    async fn test_mock_wallet_flow_and_ledger_roundtrip() {
        let _ = std::fs::remove_file("test_payments.db");
        let db = Database::init("test_payments.db", "test-key").unwrap();
        let mgr = PaymentManager::new(
            Box::new(MockWalletClient::new(Asset::Bobcoin)),
            Box::new(MockWalletClient::new(Asset::Bobcoin)),
        );
        let rec = mgr
            .send_and_record(&db, None, "alice_unified_1", Asset::Bobcoin, 2_500_000, "BobDest1", Some("lunch"))
            .await
            .unwrap();
        assert_eq!(rec.status, PaymentStatus::Sent);
        assert!(rec.txid.as_deref().unwrap().starts_with("mock_tx_"));

        let listed = db.list_payments(None).unwrap();
        assert!(listed.iter().any(|p| p.id == rec.id && p.status == PaymentStatus::Sent));

        db.update_payment_status(rec.id, &PaymentStatus::Confirmed, rec.txid.as_deref())
            .unwrap();
        let listed = db.list_payments(None).unwrap();
        let got = listed.iter().find(|p| p.id == rec.id).unwrap();
        assert_eq!(got.status, PaymentStatus::Confirmed);
    }

    #[tokio::test]
    async fn test_failed_send_is_recorded_honestly() {
        let _ = std::fs::remove_file("test_payments_fail.db");
        let db = Database::init("test_payments_fail.db", "test-key").unwrap();
        let mgr = PaymentManager::new(
            Box::new(MockWalletClient::new(Asset::Bobcoin)),
            Box::new(MockWalletClient::new(Asset::Bobcoin)),
        );
        // Empty recipient: must fail AND leave a ledger row with the reason.
        let rec = mgr
            .send_and_record(&db, None, "bob", Asset::Bobcoin, 100, "", None)
            .await
            .unwrap();
        assert!(matches!(rec.status, PaymentStatus::Failed(_)));
        assert!(rec.txid.is_none());
        match &rec.status {
            PaymentStatus::Failed(reason) => assert!(reason.contains("empty recipient")),
            other => panic!("expected Failed, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn test_mock_balance_decreases_on_send() {
        let wallet = MockWalletClient::new(Asset::Monero);
        let before = wallet.get_balance().await.unwrap();
        wallet.send("dest", 1000, None).await.unwrap();
        let after = wallet.get_balance().await.unwrap();
        assert_eq!(after.unlocked_base, before.unlocked_base - 1000);
    }

    #[test]
    fn test_payment_status_db_roundtrip() {
        for s in [
            PaymentStatus::Requested,
            PaymentStatus::Sent,
            PaymentStatus::Confirmed,
            PaymentStatus::Failed("boom".into()),
        ] {
            assert_eq!(PaymentStatus::from_db(&s.to_db()), s);
        }
    }

    // Confirmation polling: pure classifiers (no backend needed) + the
    // ledger transition. The classifiers must never promote a txid that
    // the chain data doesn't show — NotFound stays NotFound.
    #[test]
    fn test_classify_monero_transfers_buckets() {
        let j = serde_json::json!({
            "out": [
                {"txid": "txA", "confirmations": 12},
                {"txid": "txB", "confirmations": 3}
            ],
            "pending": [{"txid": "txC", "confirmations": 0}],
            "pool": []
        });
        assert_eq!(classify_monero_transfers(&j, "txA"), TxObservation::Confirmed);
        assert_eq!(
            classify_monero_transfers(&j, "txB"),
            TxObservation::Pending { detail: "3/10 confirmations".into() }
        );
        assert_eq!(
            classify_monero_transfers(&j, "txC"),
            TxObservation::Pending { detail: "0/10 confirmations".into() }
        );
        assert_eq!(classify_monero_transfers(&j, "txZ"), TxObservation::NotFound);
    }

    #[test]
    fn test_bobcoin_observe_blocks_shapes() {
        let arr = serde_json::json!([
            {"hash": "aaa"},
            {"hash": "bbb"}
        ]);
        assert_eq!(bobcoin_observe_blocks(&arr, "bbb"), TxObservation::Confirmed);
        assert_eq!(bobcoin_observe_blocks(&arr, "ccc"), TxObservation::NotFound);
        // Wrapped shape also accepted.
        let wrapped = serde_json::json!({"blocks": [{"hash": "bbb"}]});
        assert_eq!(bobcoin_observe_blocks(&wrapped, "bbb"), TxObservation::Confirmed);
    }

    #[tokio::test]
    async fn test_advance_statuses_promotes_confirmed_sent_rows() {
        // Same scratch-DB convention as the other ledger tests here.
        let db = Database::init("test_payments_confirm.db", "test-key").unwrap();
        let manager = PaymentManager::new(
            Box::new(MockWalletClient::new(Asset::Monero)),
            Box::new(MockWalletClient::new(Asset::Bobcoin)),
        );
        // A sent row (mock txids observe as Confirmed) and a failed row
        // that must be left alone.
        let sent_id = db
            .insert_payment(None, "Alice", Asset::Monero, 1_000_000_000_000, None, &PaymentStatus::Sent, Some("txA"))
            .unwrap();
        let failed_id = db
            .insert_payment(None, "Bob", Asset::Bobcoin, 5, None, &PaymentStatus::Failed("boom".into()), None)
            .unwrap();

        let notes = manager.advance_statuses(&db).await.unwrap();
        assert_eq!(notes.len(), 1, "only sent rows are polled: {notes:?}");
        assert!(notes[0].contains("confirmed"), "note reports the promotion: {notes:?}");

        let rows = db.list_payments(None).unwrap();
        let sent_row = rows.iter().find(|r| r.id == sent_id).unwrap();
        assert_eq!(sent_row.status, PaymentStatus::Confirmed);
        let failed_row = rows.iter().find(|r| r.id == failed_id).unwrap();
        assert_eq!(failed_row.status, PaymentStatus::Failed("boom".into()));
    }
}
