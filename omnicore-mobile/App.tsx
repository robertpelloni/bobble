import React, { useState } from 'react';
import { View, Text, TouchableOpacity, StyleSheet, StatusBar } from 'react-native';
import { ConversationScreen } from './src/screens/ConversationScreen';
import { BridgeDeckScreen } from './src/screens/BridgeDeckScreen';
import { SettingsScreen } from './src/screens/SettingsScreen';
import { PaymentsScreen } from './src/screens/PaymentsScreen';

export default function App() {
  const [currentTab, setCurrentTab] = useState<'chat' | 'bridges' | 'pay' | 'settings'>('chat');

  return (
    <View style={styles.appContainer}>
      {/* RN 0.88 StatusBar no longer accepts backgroundColor; the app
          container already paints #020617 behind it. */}
      <StatusBar barStyle="light-content" />
      <View style={styles.contentContainer}>
        {currentTab === 'chat' && <ConversationScreen />}
        {currentTab === 'bridges' && <BridgeDeckScreen />}
        {currentTab === 'pay' && <PaymentsScreen />}
        {currentTab === 'settings' && <SettingsScreen />}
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
        <TouchableOpacity
          style={[styles.navButton, currentTab === 'bridges' && styles.navButtonActive]}
          onPress={() => setCurrentTab('bridges')}
        >
          <Text style={[styles.navText, currentTab === 'bridges' && styles.navTextActive]}>
            🔌 Bridges
          </Text>
        </TouchableOpacity>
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
