import React, { useState } from 'react';
import { View, Text, TouchableOpacity, StyleSheet, StatusBar } from 'react-native';
import { ConversationScreen } from './src/screens/ConversationScreen';
import { BridgeDeckScreen } from './src/screens/BridgeDeckScreen';
import { SettingsScreen } from './src/screens/SettingsScreen';
import { PaymentsScreen } from './src/screens/PaymentsScreen';
// Surface-mode registry (parity vs omni) — byte-identical twin of
// omnicore-ui/ui/src/uiMode.ts, kept in lockstep by uiMode.test.mjs.
// Parity (default) = competitor-equal tab set: Chat, Pay, Settings — exactly
// what every reference messenger exposes. The Bridges deck is OmniCore-only
// machinery, so it hides until the switch flips (in Settings). Nothing is
// removed: the screen stays mounted-able and fully built behind the gate.
import { isElementVisible, nextSurface, type SurfaceMode } from './src/lib/uiMode';

export default function App() {
  const [currentTab, setCurrentTab] = useState<'chat' | 'bridges' | 'pay' | 'settings'>('chat');
  // Session-only surface preference on mobile (no localStorage here; the
  // desktop keeps the persisted one). Default parity per the parity-first rule.
  const [surface, setSurface] = useState<SurfaceMode>('parity');
  const showBridges = isElementVisible('bridge-deck', surface);

  return (
    <View style={styles.appContainer}>
      {/* RN 0.88 StatusBar no longer accepts backgroundColor; the app
          container already paints #020617 behind it. */}
      <StatusBar barStyle="light-content" />
      <View style={styles.contentContainer}>
        {currentTab === 'chat' && <ConversationScreen />}
        {currentTab === 'bridges' && showBridges && <BridgeDeckScreen />}
        {currentTab === 'pay' && <PaymentsScreen />}
        {currentTab === 'settings' && (
          <SettingsScreen surface={surface} onToggleSurface={() => setSurface((s) => nextSurface(s))} />
        )}
      </View>
      <View style={styles.bottomNav}>
        <TouchableOpacity
          style={[styles.navButton, currentTab === 'chat' && styles.navButtonActive]}
          onPress={() => setCurrentTab('chat')}
        >
          <Text style={[styles.navText, currentTab === 'chat' && styles.navTextActive]}>
            💬 Chat
          </Text>
        </TouchableOpacity>
        {/* The Bridges deck is tier 'omni' in the registry: hidden in parity
            mode, present in omni. Competitor apps have no bridge telemetry,
            so parity mode must not show this tab at all. */}
        {showBridges && (
          <TouchableOpacity
            style={[styles.navButton, currentTab === 'bridges' && styles.navButtonActive]}
            onPress={() => setCurrentTab('bridges')}
          >
            <Text style={[styles.navText, currentTab === 'bridges' && styles.navTextActive]}>
              🔌 Bridges
            </Text>
          </TouchableOpacity>
        )}
        <TouchableOpacity
          style={[styles.navButton, currentTab === 'pay' && styles.navButtonActive]}
          onPress={() => setCurrentTab('pay')}
          accessibilityLabel="Payments"
        >
          <Text style={[styles.navText, currentTab === 'pay' && styles.navTextActive]}>
            💸 Pay
          </Text>
        </TouchableOpacity>
        <TouchableOpacity
          style={[styles.navButton, currentTab === 'settings' && styles.navButtonActive]}
          onPress={() => setCurrentTab('settings')}
        >
          <Text style={[styles.navText, currentTab === 'settings' && styles.navTextActive]}>
            ⚙️ Settings
          </Text>
        </TouchableOpacity>
      </View>
    </View>
  );
}

const styles = StyleSheet.create({
  appContainer: {
    flex: 1,
    backgroundColor: '#020617',
  },
  contentContainer: {
    flex: 1,
  },
  bottomNav: {
    flexDirection: 'row',
    height: 60,
    backgroundColor: '#0f172a',
    borderTopWidth: 1,
    borderTopColor: '#1e293b',
  },
  navButton: {
    flex: 1,
    justifyContent: 'center',
    alignItems: 'center',
  },
  navButtonActive: {
    borderTopWidth: 2,
    borderTopColor: '#3b82f6',
  },
  navText: {
    color: '#64748b',
    fontWeight: '600',
    fontSize: 13,
  },
  navTextActive: {
    color: '#3b82f6',
  },
});
