import React, { useState, useEffect } from 'react';
import {
  View,
  Text,
  FlatList,
  TextInput,
  TouchableOpacity,
  StyleSheet,
  SafeAreaView,
} from 'react-native';
import { ProtocolBadge } from '../components/ProtocolBadge';
import { daemon } from '../services/daemon';

interface Message {
  id: string;
  sender: string;
  content: string;
  protocol: string;
  timestamp: string;
  isOutgoing: boolean;
  /** Emoji reactions ({emoji, author}) — parity tier, same as the web twin. */
  reactions: { emoji: string; author: string }[];
}

export const ConversationScreen: React.FC = () => {
  const [messages, setMessages] = useState<Message[]>([
    {
      id: 'm1',
      sender: 'Alice Montgomery',
      content: 'OmniCore mobile client connected to local engine!',
      protocol: 'Signal',
      timestamp: '11:05 AM',
      isOutgoing: false,
      reactions: [],
    },
    {
      id: 'm2',
      sender: 'You',
      content: 'Cross-platform unified routing operational across iOS and Android.',
      protocol: 'Matrix',
      timestamp: '11:06 AM',
      isOutgoing: true,
      reactions: [],
    },
  ]);

  // Toggle an emoji reaction: second tap with the same emoji removes it,
  // matching the web twin and every reference messenger.
  const toggleReaction = (messageId: string, emoji: string) => {
    setMessages((prev) => prev.map((m) => {
      if (m.id !== messageId) return m;
      const mine = m.reactions.findIndex((r) => r.emoji === emoji && r.author === 'local_user');
      const reactions = mine >= 0
        ? m.reactions.filter((_, i) => i !== mine)
        : [...m.reactions, { emoji, author: 'local_user' }];
      return { ...m, reactions };
    }));
  };
  const [input, setInput] = useState('');
  // Transport shown in the header/composer. A constant: the parity tier shows
  // transport state but doesn't expose a protocol picker (competitors don't
  // either) — the engine's routing profile owns the actual choice.
  const primaryProto = 'Signal';
  const [daemonOnline, setDaemonOnline] = useState(false);

  // Connect to the engine daemon and subscribe to global events. Offline is
  // a normal state (engine not reachable from the phone yet): messages stay
  // local and the header says so instead of faking delivery.
  useEffect(() => {
    let mounted = true;
    daemon.connect().then((ok) => {
      if (!mounted) return;
      setDaemonOnline(ok);
      if (ok) daemon.subscribe(null);
    });
    return () => {
      mounted = false;
    };
  }, []);

  const handleSend = () => {
    if (!input.trim()) return;
    const viaDaemon = daemonOnline && daemon.sendMessage('alice_unified_1', input, primaryProto, 'Matrix');
    const newMsg: Message = {
      id: `m_${Date.now()}`,
      sender: 'You',
      content: input,
      protocol: viaDaemon ? `${primaryProto} (via daemon)` : primaryProto,
      timestamp: 'Just now',
      isOutgoing: true,
      reactions: [],
    };
    setMessages((prev) => [...prev, newMsg]);
    setInput('');
  };

  return (
    <SafeAreaView style={styles.container}>
      <View style={styles.header}>
        <Text style={styles.headerTitle}>Alice Montgomery</Text>
        <Text style={styles.headerSubtitle}>Unified ID: alice_unified_1</Text>
        <Text style={styles.headerSubtitle}>{daemonOnline ? 'Engine daemon: connected (subscribed to events)' : 'Engine daemon: offline — messages stay on this device'}</Text>
        <View style={styles.badgeRow}>
          <ProtocolBadge protocol={primaryProto} />
          <ProtocolBadge protocol="Matrix" isFallback />
        </View>
      </View>

      <FlatList
        data={messages}
        keyExtractor={(item) => item.id}
        contentContainerStyle={styles.messageList}
        renderItem={({ item }) => (
          <View
            style={[
              styles.bubble,
              item.isOutgoing ? styles.outgoingBubble : styles.incomingBubble,
            ]}
          >
            <View style={styles.bubbleHeader}>
              <Text style={styles.senderText}>{item.sender}</Text>
              <Text style={styles.timeText}>{item.timestamp}</Text>
            </View>
            <Text style={styles.contentText}>{item.content}</Text>
            {item.reactions.length > 0 && (
              <View style={styles.reactionRow}>
                {Object.entries(item.reactions.reduce((acc, r) => { acc[r.emoji] = (acc[r.emoji] ?? 0) + 1; return acc; }, {} as Record<string, number>)).map(([emoji, count]) => (
                  <TouchableOpacity key={emoji} style={styles.reactionChip} onPress={() => toggleReaction(item.id, emoji)}>
                    <Text style={styles.reactionChipText}>{emoji} {count}</Text>
                  </TouchableOpacity>
                ))}
              </View>
            )}
            <View style={styles.reactionRow}>
              {['👍', '❤️', '😂', '🎉'].map((emoji) => (
                <TouchableOpacity key={emoji} style={styles.reactionButton} onPress={() => toggleReaction(item.id, emoji)} accessibilityLabel={`React ${emoji}`}>
                  <Text style={styles.reactionButtonText}>{emoji}</Text>
                </TouchableOpacity>
              ))}
            </View>
            <Text style={styles.protocolFooter}>Transport: {item.protocol}</Text>
          </View>
        )}
      />

      <View style={styles.inputBar}>
        <TextInput
          style={styles.textInput}
          placeholder={`Message via ${primaryProto}...`}
          placeholderTextColor="#64748b"
          value={input}
          onChangeText={setInput}
        />
        <TouchableOpacity style={styles.sendButton} onPress={handleSend}>
          <Text style={styles.sendButtonText}>Send</Text>
        </TouchableOpacity>
      </View>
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
    borderBottomWidth: 1,
    borderBottomColor: '#1e293b',
    backgroundColor: '#0f172a',
  },
  headerTitle: {
    color: '#ffffff',
    fontSize: 18,
    fontWeight: 'bold',
  },
  headerSubtitle: {
    color: '#94a3b8',
    fontSize: 12,
    marginTop: 2,
  },
  badgeRow: {
    flexDirection: 'row',
    marginTop: 8,
  },
  messageList: {
    padding: 16,
  },
  bubble: {
    padding: 12,
    borderRadius: 14,
    marginBottom: 12,
    maxWidth: '85%',
  },
  incomingBubble: {
    backgroundColor: '#1e293b',
    alignSelf: 'flex-start',
  },
  outgoingBubble: {
    backgroundColor: '#2563eb',
    alignSelf: 'flex-end',
  },
  bubbleHeader: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    marginBottom: 4,
  },
  senderText: {
    color: '#cbd5e1',
    fontSize: 11,
    fontWeight: 'bold',
  },
  timeText: {
    color: '#94a3b8',
    fontSize: 10,
  },
  contentText: {
    color: '#ffffff',
    fontSize: 14,
    lineHeight: 20,
  },
  protocolFooter: {
    color: '#93c5fd',
    fontSize: 10,
    marginTop: 6,
  },
  reactionRow: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    gap: 6,
    marginTop: 6,
  },
  reactionChip: {
    backgroundColor: '#1e293b',
    borderRadius: 999,
    paddingHorizontal: 8,
    paddingVertical: 3,
    borderWidth: 1,
    borderColor: '#334155',
  },
  reactionChipText: {
    color: '#e2e8f0',
    fontSize: 11,
  },
  reactionButton: {
    backgroundColor: '#0f172a',
    borderRadius: 6,
    paddingHorizontal: 8,
    paddingVertical: 3,
    borderWidth: 1,
    borderColor: '#1e293b',
  },
  reactionButtonText: {
    fontSize: 12,
  },
  inputBar: {
    flexDirection: 'row',
    padding: 12,
    backgroundColor: '#0f172a',
    borderTopWidth: 1,
    borderTopColor: '#1e293b',
  },
  textInput: {
    flex: 1,
    backgroundColor: '#020617',
    color: '#ffffff',
    borderRadius: 8,
    paddingHorizontal: 12,
    paddingVertical: 8,
    borderWidth: 1,
    borderColor: '#334155',
  },
  sendButton: {
    backgroundColor: '#2563eb',
    borderRadius: 8,
    paddingHorizontal: 16,
    justifyContent: 'center',
    marginLeft: 8,
  },
  sendButtonText: {
    color: '#ffffff',
    fontWeight: 'bold',
  },
});
