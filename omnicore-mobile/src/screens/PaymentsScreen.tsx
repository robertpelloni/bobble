/**
 * Payments screen (mobile).
 *
 * Mirrors the desktop's Payments & wallets surface over the daemon RPC
 * (omnicore-engine server.rs: GetWalletStatus / GetPayments / SendPayment /
 * CreatePaymentRequest / CheckPaymentConfirmations). Honesty contract is
 * identical everywhere: balances and statuses come from the real wallet
 * backends, errors are shown verbatim, and nothing is fabricated — when the
 * daemon is offline this screen says so instead of showing fake rows.
 *
 * Amount handling matches the desktop's `parse_amount_to_base`: display
 * units are converted to INTEGER base units (piconero / 1e-6 BOB) with
 * digit-string math — money never touches f64. The one mobile-specific
 * limit: the JSON wire format carries base units as a JS number, so
 * amounts above Number.MAX_SAFE_INTEGER are refused with an honest message
 * instead of being silently rounded.
 */
import React, { useCallback, useEffect, useState } from 'react';
import { View, Text, TextInput, TouchableOpacity, StyleSheet, ScrollView } from 'react-native';
import { daemon, DaemonCallResult } from '../services/daemon';

export type AssetId = 'monero' | 'bobcoin';

const ASSET_DECIMALS: Record<AssetId, number> = { monero: 12, bobcoin: 6 };
const ASSET_TICKER: Record<AssetId, string> = { monero: 'XMR', bobcoin: 'BOB' };

/**
 * Convert a display-unit amount ("41.25") to integer base units using
 * digit strings only. Rejects empty, zero, negative, non-numeric,
 * over-precision (beyond the asset's decimals) and unsafe-range amounts —
 * each with a specific message the UI shows verbatim (desktop parity).
 */
export function parseAmountToBase(
  amount: string,
  asset: AssetId,
): { ok: true; base: number } | { ok: false; error: string } {
  const trimmed = amount.trim();
  if (!trimmed) return { ok: false, error: 'amount is empty' };
  if (trimmed.startsWith('-')) return { ok: false, error: 'amount must be greater than zero' };
  if (!/^\d*(\.\d*)?$/.test(trimmed)) return { ok: false, error: `amount '${trimmed}' is not a number` };
  const [wholeRaw, fracRaw = ''] = trimmed.split('.');
  const whole = wholeRaw === '' ? '0' : wholeRaw;
  const decimals = ASSET_DECIMALS[asset];
  if (fracRaw.length > decimals) {
    return { ok: false, error: `amount has more than ${decimals} decimal places (${asset === 'monero' ? 'XMR' : 'BOB'})` };
  }
  const frac = fracRaw.padEnd(decimals, '0');
  const digits = (whole + frac).replace(/^0+(?=\d)/, '');
  const base = BigInt(digits === '' ? '0' : digits);
  if (base === 0n) return { ok: false, error: 'amount must be greater than zero' };
  // The daemon wire format carries u64 as a JSON number; refuse rather
  // than let JS silently round a value it cannot represent exactly.
  if (base > BigInt(Number.MAX_SAFE_INTEGER)) {
    return { ok: false, error: 'amount exceeds the mobile client exact-integer range — use the desktop app for this size' };
  }
  return { ok: true, base: Number(base) };
}

interface WalletRow {
  asset: string;
  connected: boolean;
  address: string | null;
  balance_display: string | null;
  unlocked_display: string | null;
  error: string | null;
}

interface PaymentRow {
  id: number;
  counterparty: string;
  asset: string;
  amount_base: number;
  memo: string | null;
  status: string;
  txid: string | null;
}

/** Base units -> display string, integer math only (no float division). */
function formatBase(amountBase: number, asset: string): string {
  const decimals = ASSET_DECIMALS[(asset as AssetId) ?? 'monero'] ?? 12;
  // Honesty guard: rows created by OTHER clients (desktop) can carry u64
  // values beyond JS's exact-integer range; the JSON number arrives lossy,
  // so rendering it would fabricate an amount. Say so instead.
  if (!Number.isSafeInteger(amountBase)) {
    return `> ${Number.MAX_SAFE_INTEGER} base units (not exactly representable on mobile — open the desktop app)`;
  }
  const digits = String(Math.trunc(amountBase)).padStart(decimals + 1, '0');
  const whole = digits.slice(0, digits.length - decimals);
  const frac = digits.slice(digits.length - decimals).replace(/0+$/, '');
  return frac ? `${whole}.${frac}` : whole;
}

export function PaymentsScreen() {
  const [connected, setConnected] = useState(false);
  const [notice, setNotice] = useState('');
  const [wallets, setWallets] = useState<WalletRow[]>([]);
  const [payments, setPayments] = useState<PaymentRow[]>([]);
  // Send form
  const [sendAsset, setSendAsset] = useState<AssetId>('monero');
  const [sendAmount, setSendAmount] = useState('');
  const [sendTo, setSendTo] = useState('');
  const [sendMemo, setSendMemo] = useState('');
  // Request form
  const [reqAsset, setReqAsset] = useState<AssetId>('bobcoin');
  const [reqAmount, setReqAmount] = useState('');
  const [reqCounterparty, setReqCounterparty] = useState('');
  const [reqMemo, setReqMemo] = useState('');

  const refresh = useCallback(async () => {
    const online = await daemon.connect();
    setConnected(online);
    if (!online) {
      setNotice('Daemon offline — start the desktop app (its daemon serves this phone at ws://127.0.0.1:18765).');
      return;
    }
    const status = await daemon.getWalletStatus();
    if (status.ok && Array.isArray(status.details)) {
      setWallets(status.details as WalletRow[]);
    } else if (!status.ok) {
      // Verbatim daemon reason (e.g. 503 "payments not attached").
      setNotice(`Wallet status: ${status.error ?? 'unknown daemon error'}`);
    }
    const rows = await daemon.getPayments(null);
    if (rows.ok && Array.isArray(rows.details)) {
      setPayments(rows.details as PaymentRow[]);
    } else if (!rows.ok) {
      setNotice(`Payments: ${rows.error ?? 'unknown daemon error'}`);
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const handleSend = async () => {
    const parsed = parseAmountToBase(sendAmount, sendAsset);
    if (!parsed.ok) {
      setNotice(parsed.error);
      return;
    }
    if (!sendTo.trim()) {
      setNotice('recipient wallet address / account is required');
      return;
    }
    const res: DaemonCallResult = await daemon.sendPayment(sendAsset, parsed.base, sendTo.trim(), sendMemo.trim() || null);
    if (res.ok) {
      const txid = (res.details as { txid?: string } | undefined)?.txid;
      setNotice(`Sent ${sendAmount} ${ASSET_TICKER[sendAsset]} to ${sendTo.trim()} — txid ${txid ?? 'pending'}.`);
      setSendAmount('');
      setSendMemo('');
    } else {
      // The daemon's exact failure reason — never a generic apology.
      setNotice(`Send failed: ${res.error}`);
    }
    void refresh();
  };

  const handleRequest = async () => {
    const parsed = parseAmountToBase(reqAmount, reqAsset);
    if (!parsed.ok) {
      setNotice(parsed.error);
      return;
    }
    if (!reqCounterparty.trim()) {
      setNotice('counterparty (who should pay you) is required');
      return;
    }
    const res = await daemon.createPaymentRequest(reqCounterparty.trim(), reqAsset, parsed.base, reqMemo.trim() || null);
    if (res.ok) {
      setNotice(`Request recorded: ${reqAmount} ${ASSET_TICKER[reqAsset]} from ${reqCounterparty.trim()}.`);
      setReqAmount('');
      setReqMemo('');
    } else {
      setNotice(`Request failed: ${res.error}`);
    }
    void refresh();
  };

  const handleCheckConfirmations = async () => {
    const res = await daemon.checkPaymentConfirmations();
    if (res.ok) {
      const details = res.details as { checked?: number; promoted?: number; notes?: string[] } | undefined;
      const notes = details?.notes ?? [];
      setNotice(notes.length ? notes.join(' · ') : `Checked ${details?.checked ?? 0} row(s), nothing pending.`);
    } else {
      setNotice(`Confirmation check failed: ${res.error}`);
    }
    void refresh();
  };

  return (
    <ScrollView style={styles.container} contentContainerStyle={styles.content}>
      <Text style={styles.heading}>Payments</Text>
      <Text style={styles.help}>
        Monero (XMR) and experimental bobcoin (BOB). Every action runs against the real wallet backends through the
        desktop daemon — errors are shown exactly as the backend reports them, never faked.
      </Text>
      <View style={styles.statusLine}>
        <Text style={[styles.pill, connected ? styles.pillOk : styles.pillBad]}>{connected ? 'daemon connected' : 'daemon offline'}</Text>
        <TouchableOpacity onPress={() => void refresh()} accessibilityLabel="Refresh payments and wallet status">
          <Text style={styles.link}>Refresh</Text>
        </TouchableOpacity>
      </View>
      {!!notice && <Text style={styles.notice} accessibilityLabel="Last payments result">{notice}</Text>}

      <Text style={styles.subheading}>Wallets</Text>
      {(wallets.length ? wallets : [
        { asset: 'XMR', connected: false, address: null, balance_display: null, unlocked_display: null, error: connected ? 'no wallet status returned' : 'daemon offline — no live wallet status' },
        { asset: 'BOB', connected: false, address: null, balance_display: null, unlocked_display: null, error: connected ? 'no wallet status returned' : 'daemon offline — no live wallet status' },
      ] as WalletRow[]).map((w) => (
        <View key={w.asset} style={styles.card}>
          <View style={styles.cardHeader}>
            <Text style={styles.cardTitle}>{w.asset}</Text>
            <Text style={[styles.pill, w.connected ? styles.pillOk : styles.pillBad]}>{w.connected ? 'connected' : 'not reachable'}</Text>
          </View>
          {w.connected ? (
            <Text style={styles.cardBody}>
              Balance: {w.balance_display} {w.asset}
              {w.unlocked_display !== w.balance_display ? ` (spendable ${w.unlocked_display})` : ''}
            </Text>
          ) : (
            <Text style={styles.errorText}>{w.error}</Text>
          )}
          {!!w.address && <Text style={styles.mono} accessibilityLabel="Receiving address">recv: {w.address}</Text>}
        </View>
      ))}

      <Text style={styles.subheading}>Send payment</Text>
      <View style={styles.card}>
        <Text style={styles.help}>Amount in display units (XMR or BOB). Converted to exact integer base units before it
          touches the wallet or the ledger. Payments are irreversible — double-check the recipient.</Text>
        <View style={styles.row}>
          {(['monero', 'bobcoin'] as AssetId[]).map((a) => (
            <TouchableOpacity key={a} onPress={() => setSendAsset(a)} style={[styles.assetChip, sendAsset === a && styles.assetChipActive]} accessibilityLabel={`Pay in ${ASSET_TICKER[a]}`}>
              <Text style={styles.chipText}>{ASSET_TICKER[a]}{a === 'bobcoin' ? ' (experimental)' : ''}</Text>
            </TouchableOpacity>
          ))}
        </View>
        <TextInput style={styles.input} placeholder="Amount (e.g. 0.5)" placeholderTextColor="#475569" keyboardType="decimal-pad" value={sendAmount} onChangeText={setSendAmount} accessibilityLabel="Payment amount" />
        <TextInput style={styles.input} placeholder="Recipient wallet address / account" placeholderTextColor="#475569" value={sendTo} onChangeText={setSendTo} accessibilityLabel="Recipient wallet address" autoCapitalize="none" />
        <TextInput style={styles.input} placeholder="Memo (stored in the local ledger only)" placeholderTextColor="#475569" value={sendMemo} onChangeText={setSendMemo} accessibilityLabel="Payment memo" />
        <TouchableOpacity style={styles.primaryButton} onPress={() => void handleSend()} accessibilityLabel="Send payment">
          <Text style={styles.primaryButtonText}>Send payment</Text>
        </TouchableOpacity>
      </View>

      <Text style={styles.subheading}>Request payment</Text>
      <View style={styles.card}>
        <Text style={styles.help}>Records a request in the shared ledger (status “requested”) — no funds move until the
          other side pays.</Text>
        <View style={styles.row}>
          {(['monero', 'bobcoin'] as AssetId[]).map((a) => (
            <TouchableOpacity key={a} onPress={() => setReqAsset(a)} style={[styles.assetChip, reqAsset === a && styles.assetChipActive]} accessibilityLabel={`Request ${ASSET_TICKER[a]}`}>
              <Text style={styles.chipText}>{ASSET_TICKER[a]}{a === 'bobcoin' ? ' (experimental)' : ''}</Text>
            </TouchableOpacity>
          ))}
        </View>
        <TextInput style={styles.input} placeholder="Amount" placeholderTextColor="#475569" keyboardType="decimal-pad" value={reqAmount} onChangeText={setReqAmount} accessibilityLabel="Requested amount" />
        <TextInput style={styles.input} placeholder="Counterparty (who should pay you)" placeholderTextColor="#475569" value={reqCounterparty} onChangeText={setReqCounterparty} accessibilityLabel="Counterparty" />
        <TextInput style={styles.input} placeholder="Memo" placeholderTextColor="#475569" value={reqMemo} onChangeText={setReqMemo} accessibilityLabel="Request memo" />
        <TouchableOpacity style={styles.secondaryButton} onPress={() => void handleRequest()} accessibilityLabel="Record payment request">
          <Text style={styles.secondaryButtonText}>Record request</Text>
        </TouchableOpacity>
      </View>

      <View style={styles.rowSpaced}>
        <Text style={styles.subheading}>Payment ledger</Text>
        <TouchableOpacity onPress={() => void handleCheckConfirmations()} accessibilityLabel="Check confirmations">
          <Text style={styles.link}>Check confirmations</Text>
        </TouchableOpacity>
      </View>
      <Text style={styles.help}>
        Confirmations are observed on-chain (XMR: 10 blocks via get_transfers; bobcoin: lattice /blocks). A txid the
        backend cannot see is reported “not found” — never guessed confirmed.
      </Text>
      {payments.length === 0 ? (
        <Text style={styles.help}>No payment rows yet.</Text>
      ) : (
        payments.map((p) => (
          <View key={p.id} style={[styles.card, p.status.startsWith('failed') ? styles.cardFailed : p.status === 'confirmed' ? styles.cardConfirmed : null]}>
            <View style={styles.cardHeader}>
              <Text style={styles.cardTitle}>{formatBase(p.amount_base, p.asset)} {ASSET_TICKER[(p.asset as AssetId) ?? 'monero']}</Text>
              <Text style={styles.statusText}>{p.status.replace('failed|', 'failed: ')}</Text>
            </View>
            <Text style={styles.cardBody}>{p.counterparty}{p.memo ? ` · “${p.memo}”` : ''}</Text>
            {!!p.txid && <Text style={styles.mono}>txid: {p.txid}</Text>}
          </View>
        ))
      )}
    </ScrollView>
  );
}

const styles = StyleSheet.create({
  container: { flex: 1, backgroundColor: '#020617' },
  content: { padding: 16, paddingBottom: 40 },
  heading: { color: '#f1f5f9', fontSize: 22, fontWeight: '700', marginBottom: 4 },
  subheading: { color: '#94a3b8', fontSize: 13, fontWeight: '700', textTransform: 'uppercase', letterSpacing: 1, marginTop: 18, marginBottom: 6 },
  help: { color: '#64748b', fontSize: 12, lineHeight: 17, marginBottom: 6 },
  statusLine: { flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', marginBottom: 8 },
  notice: { color: '#e2e8f0', fontSize: 12, backgroundColor: '#0f172a', borderColor: '#1e293b', borderWidth: 1, borderRadius: 8, padding: 10, marginBottom: 8 },
  pill: { fontSize: 11, fontWeight: '600', paddingHorizontal: 8, paddingVertical: 3, borderRadius: 999, overflow: 'hidden' },
  pillOk: { backgroundColor: '#052e2b', color: '#34d399' },
  pillBad: { backgroundColor: '#2d1117', color: '#f87171' },
  link: { color: '#60a5fa', fontSize: 13, fontWeight: '600' },
  card: { backgroundColor: '#0f172a', borderColor: '#1e293b', borderWidth: 1, borderRadius: 10, padding: 12, marginBottom: 8 },
  cardFailed: { borderColor: '#7f1d1d' },
  cardConfirmed: { borderColor: '#065f46' },
  cardHeader: { flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between' },
  cardTitle: { color: '#fbbf24', fontSize: 14, fontWeight: '700' },
  cardBody: { color: '#cbd5e1', fontSize: 12, marginTop: 4 },
  statusText: { color: '#94a3b8', fontSize: 11 },
  errorText: { color: '#fca5a5', fontSize: 12, marginTop: 4 },
  mono: { color: '#64748b', fontSize: 10, fontFamily: 'monospace', marginTop: 4 },
  row: { flexDirection: 'row', gap: 8, marginBottom: 8 },
  rowSpaced: { flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between' },
  assetChip: { paddingHorizontal: 12, paddingVertical: 6, borderRadius: 8, backgroundColor: '#1e293b' },
  assetChipActive: { backgroundColor: '#1d4ed8' },
  chipText: { color: '#e2e8f0', fontSize: 12, fontWeight: '600' },
  input: { backgroundColor: '#020617', borderColor: '#1e293b', borderWidth: 1, borderRadius: 8, color: '#e2e8f0', paddingHorizontal: 10, paddingVertical: 8, fontSize: 13, marginBottom: 8 },
  primaryButton: { backgroundColor: '#1d4ed8', borderRadius: 8, paddingVertical: 10, alignItems: 'center' },
  primaryButtonText: { color: '#ffffff', fontWeight: '700', fontSize: 13 },
  secondaryButton: { backgroundColor: '#1e293b', borderRadius: 8, paddingVertical: 10, alignItems: 'center' },
  secondaryButtonText: { color: '#e2e8f0', fontWeight: '700', fontSize: 13 },
});
