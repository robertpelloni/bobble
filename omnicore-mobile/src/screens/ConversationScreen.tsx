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
import { DEFAULT_BRAND } from '../lib/brand';

interface Message {
  id: string;
  sender: string;
  content: string;
  protocol: string;
  timestamp: string;
  isOutgoing: boolean;
  /** Emoji reactions ({emoji, author}) — parity tier, same as the web twin. */
  reactions: { emoji: string; author: string }[];
  reply_to_message_id?: number | null;
  quoted_preview?: string | null;
  expires_at?: number | null;
}

interface StoryRow { id: number; author: string; content: string; mime: string; created_at: number; expires_at: number; }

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

  // Reaction author matches the desktop/web twins (`local_user`).
  const reactionAuthor = 'local_user';
  const [input, setInput] = useState('');
  // Typing indicator (parity tier): live typers for this thread from the
  // engine's ephemeral map only. Never simulated — empty means render
  // nothing. Author 'mobile_user' distinguishes this client in the shared
  // map; self is filtered out of the bubble.
  const conversationId = 'alice_unified_1';
  const typingAuthor = 'mobile_user';
  const [typers, setTypers] = useState<string[]>([]);
  // Transport shown in the header/composer. A constant: the parity tier shows
  // transport state but doesn't expose a protocol picker (competitors don't
  // either) — the engine's routing profile owns the actual choice.
  const primaryProto = 'Signal';
  const [daemonOnline, setDaemonOnline] = useState(false);
  // Tier-3 parity (engine-backed): stories strip + pins + thread pane + TTL.
  const [stories, setStories] = useState<StoryRow[]>([]);
  const [pins, setPins] = useState<{ thread_id: number }[]>([]);
  const [openThread, setOpenThread] = useState<number | null>(null);
  const [threadReplies, setThreadReplies] = useState<Message[]>([]);

  // Connect to the engine daemon and subscribe to global events. Offline is
  // a normal state (engine not reachable from the phone yet): messages stay
  // local and the header says so instead of faking delivery.
  useEffect(() => {
    let mounted = true;
    daemon.connect().then((ok) => {
      if (!mounted) return;
      setDaemonOnline(ok);
      if (ok) {
        daemon.subscribe(null);
        daemon.getStories().then((r) => { if (r.ok && Array.isArray(r.details)) setStories(r.details as StoryRow[]); });
        daemon.getPinnedThreads().then((r) => {
          const pins = (r.details as { pins?: { thread_id: number }[] } | undefined)?.pins;
          if (Array.isArray(pins)) setPins(pins);
        });
      }
    });
    return () => {
      mounted = false;
    };
  }, []);

  // Poll the engine typing map (2s inside the 3s server TTL) plus live
  // `typing` event fan-out. Both sources are real engine state; expiry is
  // owned by the engine, never by a client timer.
  useEffect(() => {
    if (!daemonOnline) {
      setTypers([]);
      return;
    }
    let mounted = true;
    const applyDetails = (details: unknown) => {
      if (!mounted) return;
      const list = (details as { typers?: string[] } | undefined)?.typers;
      if (Array.isArray(list)) setTypers(list.filter((t) => t !== typingAuthor));
    };
    const poll = () => {
      daemon.getTyping(conversationId).then((r) => {
        if (r.ok) applyDetails(r.details);
      });
    };
    poll();
    const timer = setInterval(poll, 2000);
    const onTyping = (eventType: string, payload: unknown) => {
      if (eventType !== 'typing') return;
      const p = payload as { conversation_id?: string } | undefined;
      if (p?.conversation_id && p.conversation_id !== conversationId) return;
      poll();
    };
    daemon.onEvent(onTyping);
    return () => {
      mounted = false;
      clearInterval(timer);
      daemon.offEvent(onTyping);
    };
  }, [daemonOnline]);

  // Toggle an emoji reaction: second tap with the same emoji removes it,
  // matching the web twin and every reference messenger. Optimistic local
  // toggle first so fixture/demo ids (m1, m_<ts>) stay usable offline;
  // `db_<n>` ids then reconcile against the shared ledger via the daemon
  // (server.rs ReactToMessage), mirroring desktop `react_to_message`.
  // Declared after `daemonOnline` so the online guard reads settled state.
  const toggleReaction = (messageId: string, emoji: string) => {
    setMessages((prev) => prev.map((m) => {
      if (m.id !== messageId) return m;
      const mine = m.reactions.findIndex((r) => r.emoji === emoji && r.author === reactionAuthor);
      const reactions = mine >= 0
        ? m.reactions.filter((_, i) => i !== mine)
        : [...m.reactions, { emoji, author: reactionAuthor }];
      return { ...m, reactions };
    }));
    if (!daemonOnline) return;
    const dbId = messageId.startsWith('db_') ? Number(messageId.slice(3)) : NaN;
    if (!Number.isInteger(dbId)) return;
    daemon.sendReaction(dbId, emoji, reactionAuthor).then((r) => {
      if (!r.ok) return;
      const list = (r.details as { reactions?: { emoji: string; author: string }[] } | undefined)?.reactions;
      if (!Array.isArray(list)) return;
      setMessages((prev) => prev.map((m) => (m.id === messageId ? { ...m, reactions: list } : m)));
    });
  };

  const handleInputChange = (v: string) => {
    setInput(v);
    if (!daemonOnline) return;
    daemon.sendTyping(conversationId, typingAuthor, v.length > 0).then((r) => {
      if (r.ok) {
        const list = (r.details as { typers?: string[] } | undefined)?.typers;
        if (Array.isArray(list)) setTypers(list.filter((t) => t !== typingAuthor));
      }
    });
  };

  const handleSend = () => {
    if (!input.trim()) return;
    const viaDaemon = daemonOnline && daemon.sendMessage(conversationId, input, primaryProto, 'Matrix');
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
    if (daemonOnline) daemon.sendTyping(conversationId, typingAuthor, false);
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

      {stories.length > 0 && (
        <View style={{ flexDirection: 'row', padding: 8 }}>
          {stories.slice(0, 6).map((s) => (
            <View key={s.id} style={{ width: 110, marginRight: 8, padding: 8, borderRadius: 10, backgroundColor: DEFAULT_BRAND.surface, borderWidth: 1, borderColor: '#334155' }}>
              <Text style={{ fontSize: 10, color: DEFAULT_BRAND.muted }}>{s.author}</Text>
              <Text style={{ fontSize: 11, color: DEFAULT_BRAND.text }} numberOfLines={3}>{s.content}</Text>
            </View>
          ))}
        </View>
      )}
      {pins.length > 0 && (
        <View style={{ paddingHorizontal: 12, paddingBottom: 4 }}>
          <Text style={{ fontSize: 10, color: DEFAULT_BRAND.muted }}>Pinned · {pins.length}</Text>
        </View>
      )}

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
            {item.quoted_preview ? <Text style={{ fontSize: 11, color: DEFAULT_BRAND.muted, fontStyle: 'italic' }}>↩ {item.quoted_preview}</Text> : null}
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

      {typers.length > 0 && (
        <View style={styles.typingBubble} accessibilityLabel={`${typers.join(', ')} typing`}>
          <Text style={styles.typingText}>{typers.join(', ')} typing…</Text>
        </View>
      )}

      <View style={styles.inputBar}>
        <TextInput
          style={styles.textInput}
          placeholder={`Message via ${primaryProto}...`}
          placeholderTextColor="#64748b"
          value={input}
          onChangeText={handleInputChange}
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
    borderBottomColor: DEFAULT_BRAND.surface2,
    backgroundColor: DEFAULT_BRAND.surface,
  },
  headerTitle: {
    color: DEFAULT_BRAND.accentContrast,
    fontSize: 18,
    fontWeight: 'bold',
  },
  headerSubtitle: {
    color: DEFAULT_BRAND.muted,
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
    backgroundColor: DEFAULT_BRAND.bubbleIn,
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
    color: DEFAULT_BRAND.muted,
    fontSize: 10,
  },
  contentText: {
    color: DEFAULT_BRAND.accentContrast,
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
    backgroundColor: DEFAULT_BRAND.surface2,
    borderRadius: 999,
    paddingHorizontal: 8,
    paddingVertical: 3,
    borderWidth: 1,
    borderColor: '#334155',
  },
  reactionChipText: {
    color: DEFAULT_BRAND.text,
    fontSize: 11,
  },
  reactionButton: {
    backgroundColor: DEFAULT_BRAND.surface,
    borderRadius: 6,
    paddingHorizontal: 8,
    paddingVertical: 3,
    borderWidth: 1,
    borderColor: DEFAULT_BRAND.surface2,
  },
  reactionButtonText: {
    fontSize: 12,
  },
  inputBar: {
    flexDirection: 'row',
    padding: 12,
    backgroundColor: DEFAULT_BRAND.surface,
    borderTopWidth: 1,
    borderTopColor: DEFAULT_BRAND.surface2,
  },
  textInput: {
    flex: 1,
    backgroundColor: '#020617',
    color: DEFAULT_BRAND.accentContrast,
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
    color: DEFAULT_BRAND.accentContrast,
    fontWeight: 'bold',
  },
  typingBubble: {
    alignSelf: 'flex-start',
    backgroundColor: DEFAULT_BRAND.bubbleIn,
    borderRadius: 14,
    paddingHorizontal: 12,
    paddingVertical: 8,
    marginHorizontal: 16,
    marginBottom: 8,
    borderWidth: 1,
    borderColor: '#334155',
  },
  typingText: {
    color: DEFAULT_BRAND.muted,
    fontSize: 12,
  },
});
