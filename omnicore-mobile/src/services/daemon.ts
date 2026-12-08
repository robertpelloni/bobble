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
}

class DaemonClient {
  private socket: WebSocket | null = null;
  private endpoint = 'ws://127.0.0.1:18765';
  connected = false;
  private handlers: DaemonEventHandler[] = [];
  // FIFO of pending request/response calls. The engine protocol has no
  // request id, so each response resolves the OLDEST pending call — fine
  // for a UI that awaits each RPC in turn (payments flows do exactly that).
  private pending: ((r: DaemonCallResult) => void)[] = [];

  setEndpoint(url: string) {
    this.endpoint = url;
  }
  getEndpoint(): string {
    return this.endpoint;
  }
  onEvent(handler: DaemonEventHandler): void {
    this.handlers.push(handler);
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
            const env = JSON.parse(String(msg.data)) as DaemonEnvelope;
            // Response frames (status Ok/Error) resolve the oldest pending
            // RPC; event frames fan out to onEvent handlers.
            if (env.status === 'Ok' || env.status === 'Error') {
              const resolve = this.pending.shift();
              if (resolve) {
                resolve(
                  env.status === 'Ok'
                    ? { ok: true, message: env.data?.message, details: env.data?.details }
                    : { ok: false, error: String((env.data as { reason?: string } | undefined)?.reason ?? env.data?.message ?? 'daemon error') },
                );
              }
              return;
            }
            const eventType = env.event_type ?? (env.status === 'EventNotification' ? env.data?.event_type : undefined);
            const payload = env.payload ?? env.data?.payload;
            if (eventType) {
              for (const h of this.handlers) h(eventType, payload);
            }
          } catch {
            // Non-JSON frames are ignored; delivery state is unaffected.
          }
        };
      } catch {
        resolve(false);
      }
    });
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
   * hanging the UI.
   */
  call(type: string, payload: unknown, timeoutMs = 8000): Promise<DaemonCallResult> {
    return new Promise((resolve) => {
      if (!this.socket || !this.connected) {
        resolve({ ok: false, error: 'daemon offline' });
        return;
      }
      const timer = setTimeout(() => {
        // Drop the timed-out slot so a late response can't resolve a
        // different request's promise (the queue is position-based).
        const idx = this.pending.indexOf(resolve);
        if (idx >= 0) this.pending.splice(idx, 1);
        resolve({ ok: false, error: `daemon did not answer ${type} within ${timeoutMs}ms` });
      }, timeoutMs);
      this.pending.push((r) => {
        clearTimeout(timer);
        resolve(r);
      });
      try {
        this.socket.send(JSON.stringify({ type, payload }));
      } catch {
        clearTimeout(timer);
        this.pending.pop();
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
