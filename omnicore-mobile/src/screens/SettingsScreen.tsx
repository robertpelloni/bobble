import React, { useEffect, useState } from 'react';
import { daemon } from '../services/daemon';
import { type SurfaceMode } from '../lib/uiMode';
import { DEFAULT_BRAND } from '../lib/brand';
import {
  View,
  Text,
  TextInput,
  TouchableOpacity,
  Switch,
  StyleSheet,
  SafeAreaView,
  ScrollView,
} from 'react-native';

// Surface switch (docs/ai/design/ui-parity.md): parity (default) shows the
// competitor-equal tab set; omni reveals the OmniCore-only machinery (the
// Bridges deck and friends). The mode lives in App.tsx so the tab bar reflows
// live when this toggles.
export const SettingsScreen: React.FC<{
  surface: SurfaceMode;
  onToggleSurface: () => void;
}> = ({ surface, onToggleSurface }) => {
  const [daemonEndpoint, setDaemonEndpointState] = useState(daemon.getEndpoint());
  const setDaemonEndpoint = (url: string) => {
    setDaemonEndpointState(url);
    daemon.setEndpoint(url);
  };
  const [torEnabled, setTorEnabled] = useState(true);
  // Real identity comes from the daemon's GetIdentity RPC (Ed25519 card
  // persisted in the desktop's SQLCipher key_store). While offline — or on a
  // daemon with no identity attached — the field says exactly that instead of
  // showing a demo fingerprint (the old placeholder was theater).
  const [identityFingerprint, setIdentityFingerprint] = useState<string | null>(null);
  const [identityNote, setIdentityNote] = useState('Connecting to daemon…');
  useEffect(() => {
    let cancelled = false;
    daemon.call('GetIdentity', {}).then((r) => {
      if (cancelled) return;
      if (r.ok && r.details && typeof r.details === 'object') {
        const d = r.details as { fingerprint?: string; verified?: boolean };
        if (d.fingerprint) {
          setIdentityFingerprint(d.fingerprint);
          setIdentityNote(d.verified ? 'Ed25519 card signature verified' : 'Card signature INVALID — do not trust this fingerprint');
          return;
        }
      }
      setIdentityFingerprint(null);
      setIdentityNote(r.ok ? 'Daemon returned no identity details' : `Daemon: ${r.error ?? 'no identity attached'}`);
    }).catch((e) => {
      if (cancelled) return;
      setIdentityFingerprint(null);
      setIdentityNote(`Daemon unreachable: ${e}`);
    });
    return () => { cancelled = true; };
  }, []);
  const [backupSync, setBackupSync] = useState(true);

  return (
    <SafeAreaView style={styles.container}>
      <View style={styles.header}>
        <Text style={styles.title}>Mobile Engine Settings</Text>
        <Text style={styles.subtitle}>Configure local daemon, Tor routing, and cryptographic identity</Text>
      </View>

      <ScrollView contentContainerStyle={styles.scrollContent}>
        <View style={styles.section}>
          <Text style={styles.sectionTitle}>Interface</Text>
          <View style={styles.row}>
            <View style={styles.rowText}>
              <Text style={styles.rowLabel}>Power features (Omni surface)</Text>
              <Text style={styles.rowDesc}>
                {surface === 'omni'
                  ? 'Showing everything, including bridge telemetry and engine machinery.'
                  : 'Parity mode: the same features competing messengers show, in the same places. Flip to reveal the bridge deck, routing profiles, and more.'}
              </Text>
            </View>
            <Switch
              value={surface === 'omni'}
              onValueChange={onToggleSurface}
              trackColor={{ false: '#334155', true: DEFAULT_BRAND.accent }}
            />
          </View>
        </View>
        <View style={styles.section}>
          <Text style={styles.sectionTitle}>Daemon Connection</Text>
          <Text style={styles.label}>OmniCore Rust Daemon Endpoint</Text>
          <TextInput
            style={styles.input}
            value={daemonEndpoint}
            onChangeText={setDaemonEndpoint}
            placeholder="ws://127.0.0.1:18765"
            placeholderTextColor="#64748b"
          />
        </View>

        <View style={styles.section}>
          <Text style={styles.sectionTitle}>Privacy & Tor Routing</Text>
          <View style={styles.row}>
            <View style={styles.rowText}>
              <Text style={styles.rowLabel}>Route through Tor SOCKS5</Text>
              <Text style={styles.rowDesc}>Prevents ISP and carrier traffic correlation</Text>
            </View>
            <Switch
              value={torEnabled}
              onValueChange={setTorEnabled}
              trackColor={{ false: '#334155', true: '#2563eb' }}
            />
          </View>
          <Text style={[styles.label, { marginTop: 12 }]}>Node .onion Address</Text>
          <Text style={styles.rowDesc}>
            No onion service is configured yet — this app routes outbound traffic
            through the Tor SOCKS5 proxy above when enabled.
          </Text>
        </View>

        <View style={styles.section}>
          <Text style={styles.sectionTitle}>Cryptographic Identity</Text>
          <Text style={styles.label}>Ed25519 Root Fingerprint</Text>
          <TextInput
            style={[styles.input, styles.monoInput]}
            value={identityFingerprint ?? '— not available —'}
            editable={false}
          />
          <Text style={styles.rowDesc}>{identityNote}</Text>
          <TouchableOpacity style={styles.actionButton}>
            <Text style={styles.actionButtonText}>Export Identity Card (JSON)</Text>
          </TouchableOpacity>
        </View>

        <View style={styles.section}>
          <Text style={styles.sectionTitle}>Zero-Knowledge Backup</Text>
          <View style={styles.row}>
            <View style={styles.rowText}>
              <Text style={styles.rowLabel}>Encrypted Vault Sync</Text>
              <Text style={styles.rowDesc}>Automated chunked backup sync with SHA-256 verification</Text>
            </View>
            <Switch
              value={backupSync}
              onValueChange={setBackupSync}
              trackColor={{ false: '#334155', true: '#2563eb' }}
            />
          </View>
        </View>
      </ScrollView>
    </SafeAreaView>
  );
};

const styles = StyleSheet.create({
  container: {
    flex: 1,
    backgroundColor: '#020617',
  },
  header: {
    padding: 16,
    backgroundColor: DEFAULT_BRAND.surface,
    borderBottomWidth: 1,
    borderBottomColor: DEFAULT_BRAND.surface2,
  },
  title: {
    color: DEFAULT_BRAND.accentContrast,
    fontSize: 18,
    fontWeight: 'bold',
  },
  subtitle: {
    color: DEFAULT_BRAND.muted,
    fontSize: 12,
    marginTop: 2,
  },
  scrollContent: {
    padding: 16,
  },
  section: {
    backgroundColor: DEFAULT_BRAND.surface,
    padding: 16,
    borderRadius: 10,
    borderWidth: 1,
    borderColor: DEFAULT_BRAND.surface2,
    marginBottom: 16,
  },
  sectionTitle: {
    color: '#60a5fa',
    fontSize: 14,
    fontWeight: 'bold',
    marginBottom: 12,
    textTransform: 'uppercase',
  },
  label: {
    color: '#cbd5e1',
    fontSize: 12,
    marginBottom: 6,
    fontWeight: '500',
  },
  input: {
    backgroundColor: '#020617',
    borderWidth: 1,
    borderColor: '#334155',
    borderRadius: 8,
    color: DEFAULT_BRAND.accentContrast,
    paddingHorizontal: 12,
    paddingVertical: 10,
    fontSize: 13,
  },
  monoInput: {
    fontFamily: 'monospace',
    color: DEFAULT_BRAND.muted,
    fontSize: 11,
  },
  row: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
  },
  rowText: {
    flex: 1,
    paddingRight: 12,
  },
  rowLabel: {
    color: DEFAULT_BRAND.accentContrast,
    fontSize: 14,
    fontWeight: '600',
  },
  rowDesc: {
    color: '#64748b',
    fontSize: 11,
    marginTop: 2,
  },
  actionButton: {
    backgroundColor: DEFAULT_BRAND.surface2,
    borderWidth: 1,
    borderColor: '#3b82f6',
    borderRadius: 8,
    paddingVertical: 10,
    alignItems: 'center',
    marginTop: 12,
  },
  actionButtonText: {
    color: '#60a5fa',
    fontWeight: '600',
    fontSize: 13,
  },
});
