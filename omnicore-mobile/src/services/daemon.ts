/**
 * OmniCore daemon client (mobile).
 *
 * Speaks the engine daemon's JSON-RPC over WebSocket (omnicore-engine
 * src/server.rs DaemonRequest/DaemonResponse). The engine daemon currently
 * exposes session/RPC logic; when no socket answers, callers fall back to
 * local state and this client reports `connected === false` honestly
 * instead of pretending messages were delivered by the engine.
 */
export type DaemonEventHandler = (eventType: string, payload: unknown) => void;

/**
 * Result of a request/response RPC call. `ok` mirrors the daemon's
 * Ok/Error envelope; on error, `error` carries the daemon's verbatim
 * reason (never a paraphrase — the honesty contract).
 */
export interface DaemonCallResult {
  ok: boolean;
  message?: string;
  details?: unknown;
  error?: string;
}

interface DaemonEnvelope {
  // Engine DaemonResponse is serde-tagged: { status: "Ok"|"Error"|"EventNotification", data: ... }
  status?: string;
  data?: { message?: string; details?: unknown; event_type?: string; payload?: unknown };
  event_type?: string;
  payload?: unknown;
  // v1.20.17 correlated envelope: the daemon echoes the request's top-level
  // `id` (string|number) on the matching response frame, including errors.
  id?: string | number;
}

/**
 * Daemon JSON-RPC client (mobile). Exported for the correlation tests in
 * daemon.test.mjs — `daemon` remains the shared UI singleton.
 */
export class DaemonClient {
  private socket: WebSocket | null = null;
  private endpoint = 'ws://127.0.0.1:18765';
  connected = false;
  private handlers: DaemonEventHandler[] = [];
  // Pending request/response calls, keyed by the request's correlation id
  // (v1.20.17). Responses resolve EXACTLY the request whose id comes back —
  // no ordering assumptions, and a late reply to a timed-out call cannot
  // steal another call's promise. Pre-v1.20.17 daemons echo no id; their
  // frames fall back to FIFO order (they answer strictly in request order),
  // so mixed-version daemons stay correct either way.
  private pending = new Map<string, (r: DaemonCallResult) => void>();
  private nextId = 1;

  /** One id per call: a counter is enough — ids only need per-connection
   *  uniqueness, and the daemon echoes whatever we send verbatim. */
  private freshId(): string {
    return `c${this.nextId++}`;
  }

  setEndpoint(url: string) {
    this.endpoint = url;
  }
  getEndpoint(): string {
    return this.endpoint;
  }
  onEvent(handler: DaemonEventHandler): void {
    this.handlers.push(handler);
  }

  offEvent(handler: DaemonEventHandler): void {
    this.handlers = this.handlers.filter((h) => h !== handler);
  }

  connect(): Promise<boolean> {
    return new Promise((resolve) => {
      try {
        const ws = new WebSocket(this.endpoint);
        const timer = setTimeout(() => resolve(false), 3000);
        ws.onopen = () => {
          clearTimeout(timer);
          this.socket = ws;
          this.connected = true;
          resolve(true);
        };
        ws.onerror = () => {
          clearTimeout(timer);
          this.connected = false;
          resolve(false);
        };
        ws.onclose = () => {
          this.connected = false;
          this.socket = null;
        };
        ws.onmessage = (msg) => {
          try {
            this.handleFrame(JSON.parse(String(msg.data)) as DaemonEnvelope);
          } catch {
            // Non-JSON frames are ignored; delivery state is unaffected.
          }
        };
      } catch {
        resolve(false);
      }
    });
  }

  /**
   * Dispatch one decoded daemon frame: response frames (Ok/Error) resolve
   * the pending call named by the echoed id, event frames fan out to
   * onEvent handlers. Extracted from connect() so the socket lifecycle and
   * the frame protocol stay independently readable.
   */
  private handleFrame(env: DaemonEnvelope): void {
    if (env.status === 'Ok' || env.status === 'Error') {
      this.resolvePending(env);
      return;
    }
    const eventType = env.event_type ?? (env.status === 'EventNotification' ? env.data?.event_type : undefined);
    const payload = env.payload ?? env.data?.payload;
    if (eventType) {
      for (const h of this.handlers) h(eventType, payload);
    }
  }

  /**
   * Resolve exactly one pending call from a response frame. Correlated
   * daemons (v1.20.17+) echo the request id and win regardless of order;
   * legacy daemons echo nothing and are answered strictly in request order
   * (FIFO). A frame whose id matches nothing — a late reply to a timed-out
   * call — is dropped: a response must NEVER resolve a different request's
   * promise.
   */
  private resolvePending(env: DaemonEnvelope): void {
    const result: DaemonCallResult =
      env.status === 'Ok'
        ? { ok: true, message: env.data?.message, details: env.data?.details }
        : { ok: false, error: String((env.data as { reason?: string } | undefined)?.reason ?? env.data?.message ?? 'daemon error') };
    const key = this.pickPendingKey(env);
    const resolve = key === undefined ? undefined : this.pending.get(key);
    if (key === undefined || resolve === undefined) return; // unknown id or nothing pending: drop
    this.pending.delete(key);
    resolve(result);
  }

  /**
   * Which pending slot a response frame settles: its echoed id when the
   * daemon correlates (v1.20.17+), else the oldest slot for legacy FIFO
   * daemons — but only when the frame carries NO id. A frame with an
   * unknown id (late reply to a timed-out call) matches nothing and the
   * response is dropped rather than resolving a stranger's promise.
   */
  private pickPendingKey(env: DaemonEnvelope): string | undefined {
    if (env.id !== undefined) {
      const id = String(env.id);
      return this.pending.has(id) ? id : undefined;
    }
    const oldest = this.pending.keys().next();
    return oldest.done ? undefined : oldest.value;
  }

  private sendRaw(obj: unknown): boolean {
    if (!this.socket || !this.connected) return false;
    try {
      this.socket.send(JSON.stringify(obj));
      return true;
    } catch {
      return false;
    }
  }

  /** SubscribeEvents RPC: receive events for one channel (or all with null). */
  subscribe(channelId: string | null): boolean {
    return this.sendRaw({ type: 'SubscribeEvents', payload: { channel_id: channelId } });
  }

  /** SendMessage RPC. Returns false when offline so UI can queue locally. */
  sendMessage(recipientId: string, content: string, primaryProtocol: string, fallbackProtocol?: string): boolean {
    return this.sendRaw({
      type: 'SendMessage',
      payload: { recipient_id: recipientId, content, primary_protocol: primaryProtocol, fallback_protocol: fallbackProtocol ?? null },
    });
  }

  /**
   * Request/response RPC. Resolves with the daemon's Ok/Error envelope;
   * offline and timeout resolve `{ok:false}` with a plain reason instead of
   * hanging the UI. Each call carries a correlation `id` (v1.20.17) so the
   * response resolves THIS promise even under pipelining; daemons that
   * don't echo ids are answered in FIFO order as before.
   */
  call(type: string, payload: unknown, timeoutMs = 8000): Promise<DaemonCallResult> {
    return new Promise((resolve) => {
      if (!this.socket || !this.connected) {
        resolve({ ok: false, error: 'daemon offline' });
        return;
      }
      const id = this.freshId();
      const timer = setTimeout(() => {
        // Drop the timed-out slot by ID (the old position-based cleanup
        // could never find its own wrapper and leaked the slot, poisoning
        // every later FIFO match). A late response now resolves nothing.
        this.pending.delete(id);
        resolve({ ok: false, error: `daemon did not answer ${type} within ${timeoutMs}ms` });
      }, timeoutMs);
      this.pending.set(id, (r) => {
        clearTimeout(timer);
        resolve(r);
      });
      try {
        this.socket.send(JSON.stringify({ type, payload, id }));
      } catch {
        clearTimeout(timer);
        this.pending.delete(id);
        resolve({ ok: false, error: `failed to send ${type} to daemon` });
      }
    });
  }

  // ---- Payments RPCs (mirror omnicore-engine server.rs payment methods) ----
  // Amounts cross the wire as integer base units (piconero / 1e-6 BOB);
  // display-unit parsing happens in the screen before these are called.

  getWalletStatus(): Promise<DaemonCallResult> {
    return this.call('GetWalletStatus', null);
  }

  getPayments(threadId: number | null): Promise<DaemonCallResult> {
    return this.call('GetPayments', { thread_id: threadId });
  }

  sendPayment(asset: string, amountBase: number, to: string, memo: string | null): Promise<DaemonCallResult> {
    return this.call('SendPayment', { asset, amount_base: amountBase, to, memo });
  }

  createPaymentRequest(
    counterparty: string,
    asset: string,
    amountBase: number,
    memo: string | null,
  ): Promise<DaemonCallResult> {
    return this.call('CreatePaymentRequest', { thread_id: null, counterparty, asset, amount_base: amountBase, memo });
  }

  checkPaymentConfirmations(): Promise<DaemonCallResult> {
    return this.call('CheckPaymentConfirmations', null);
  }

  // ---- Typing indicator RPCs (parity tier, ui-parity.md §2.6) ----
  // Ephemeral only (3s TTL, never persisted). Payload keys are snake_case
  // to match the engine serde surface (server.rs DaemonRequest).
  sendTyping(conversationId: string, author: string, isTyping: boolean): Promise<DaemonCallResult> {
    return this.call('SendTyping', { conversation_id: conversationId, author, is_typing: isTyping });
  }

  getTyping(conversationId: string): Promise<DaemonCallResult> {
    return this.call('GetTyping', { conversation_id: conversationId });
  }

  // ---- Reaction RPC (parity tier, reactions slice v1.20.24) ----
  // Toggle an emoji reaction through the shared ledger (server.rs
  // ReactToMessage). Payload keys are snake_case to match the engine
  // serde surface; message_id is the ledger row id (i64). Callers must
  // only send ids parsed from `db_<n>` message ids — fixture/demo ids
  // (m1, m_<ts>) have no ledger row and stay session-local, mirroring
  // the desktop `react_to_message` db_* vs msg_* split.
  sendReaction(messageId: number, emoji: string, author: string): Promise<DaemonCallResult> {
    return this.call('ReactToMessage', { message_id: messageId, emoji, author });
  }

  // ---- Tier-3 parity RPCs (threads / pins / TTLs / stories) ----
  // Engine-backed (server.rs + db.rs); payload keys are snake_case.
  setMessageReply(messageId: number, replyTo: number): Promise<DaemonCallResult> {
    return this.call('SetMessageReply', { message_id: messageId, reply_to: replyTo });
  }

  getReplies(messageId: number): Promise<DaemonCallResult> {
    return this.call('GetReplies', { message_id: messageId });
  }

  setThreadPin(threadId: number, pinned: boolean): Promise<DaemonCallResult> {
    return this.call('SetThreadPin', { thread_id: threadId, pinned });
  }

  getPinnedThreads(): Promise<DaemonCallResult> {
    return this.call('GetPinnedThreads', {});
  }

  setThreadTtl(threadId: number, disappearAfterSecs: number | null): Promise<DaemonCallResult> {
    return this.call('SetThreadTtl', { thread_id: threadId, disappear_after_secs: disappearAfterSecs });
  }

  createStory(author: string, content: string, mime: string | null, ttlSecs: number | null): Promise<DaemonCallResult> {
    return this.call('CreateStory', { author, content, mime, ttl_secs: ttlSecs });
  }

  getStories(): Promise<DaemonCallResult> {
    return this.call('GetStories', {});
  }

  disconnect(): void {
    try {
      this.socket?.close();
    } catch {
      // Closing a never-opened socket is a no-op.
    }
    this.socket = null;
    this.connected = false;
  }
}

/** Shared singleton so Settings and Conversation use the same endpoint. */
export const daemon = new DaemonClient();
