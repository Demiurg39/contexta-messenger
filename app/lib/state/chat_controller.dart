import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:uuid/uuid.dart';

import '../data/app_config.dart';
import '../src/rust/api/events.dart';
import '../src/rust/third_party/contexta_common/events.dart';
import '../src/rust/third_party/contexta_common/models.dart';
import 'app_providers.dart';
import 'auth_controller.dart';

final serverEventsStreamProvider = StreamProvider<ServerEvent>((ref) {
  final (isAuthenticated, _, _) = ref.watch(authSessionKeyProvider);
  if (!isAuthenticated) {
    return const Stream.empty();
  }
  if (!AppConfig.useMock) {
    final authToken = ref.watch(
      authControllerProvider.select(
        (auth) => auth.isAuthenticated ? auth.accessToken : null,
      ),
    );
    if (authToken == null) {
      return const Stream.empty();
    }
  }

  final repo = ref.watch(twinAndEventsRepositoryProvider);
  final controller = StreamController<ServerEvent>();
  StreamSubscription<ServerEvent>? sub;

  try {
    sub = repo.subscribeEvents().listen(
      controller.add,
      onError: controller.addError,
      onDone: controller.close,
    );
  } catch (e, st) {
    controller.addError(e, st);
    unawaited(controller.close());
  }

  ref.onDispose(() async {
    await sub?.cancel();
    await controller.close();
  });

  return controller.stream;
});

String formatMessagePreview(MessageDto message) {
  if (message.kind == MessageKind.voice) {
    final tr = message.transcript?.trim();
    if (tr != null && tr.isNotEmpty) {
      final chars = tr.runes.toList();
      if (chars.length > 40) {
        return '🎤 ${String.fromCharCodes(chars.take(40))}…';
      }
      return '🎤 $tr';
    }
    return '🎤 Голосовое сообщение';
  }
  final text = message.text?.trim();
  if (text != null && text.isNotEmpty) return text;
  final tr = message.transcript?.trim();
  if (tr != null && tr.isNotEmpty) return tr;
  return switch (message.kind) {
    MessageKind.image => 'Фото',
    MessageKind.video => 'Видео',
    MessageKind.file => message.attachment?.fileName ?? 'Файл',
    _ => 'Вложение',
  };
}

class ChatsNotifier extends AsyncNotifier<List<ChatSummary>> {
  @override
  Future<List<ChatSummary>> build() async {
    final (isAuthenticated, _, _) = ref.watch(authSessionKeyProvider);
    ref.onDispose(() {
      _presenceRefreshDebounce?.cancel();
    });
    if (!isAuthenticated) {
      return const <ChatSummary>[];
    }
    ref.listen<AsyncValue<ServerEvent>>(serverEventsStreamProvider, (_, next) {
      next.whenData(_handleServerEvent);
    });

    final repo = ref.read(chatRepositoryProvider);
    return repo.getChats();
  }

  bool _refreshInFlight = false;
  Timer? _presenceRefreshDebounce;

  void _schedulePresenceRefresh() {
    _presenceRefreshDebounce?.cancel();
    _presenceRefreshDebounce = Timer(const Duration(seconds: 2), () {
      unawaited(_refreshSilently());
    });
  }

  void _handleServerEvent(ServerEvent event) {
    final current = state.asData?.value;
    if (current == null) return;

    if (event case ServerEvent_PresenceChanged()) {
      _schedulePresenceRefresh();
      return;
    }

    if (event case ServerEvent_ChatCreated(:final chat)) {
      final exists = current.any((c) => c.id == chat.id);
      if (exists) {
        state = AsyncData(
          current.map((c) => c.id == chat.id ? chat : c).toList(),
        );
      } else {
        state = AsyncData([chat, ...current]);
      }
    } else if (event case ServerEvent_MessageReceived(:final message)) {
      final hasChat = current.any((c) => c.id == message.chatId);
      if (!hasChat) {
        unawaited(_refreshSilently());
        return;
      }

      final currentUserId = ref.read(authControllerProvider).profile?.id;
      final isIncoming =
          currentUserId == null || message.senderId != currentUserId;

      ChatSummary? updatedChat;
      final others = <ChatSummary>[];
      for (final chat in current) {
        if (chat.id != message.chatId) {
          others.add(chat);
          continue;
        }
        final preview = formatMessagePreview(message);
        updatedChat = ChatSummary(
          id: chat.id,
          kind: chat.kind,
          title: chat.title,
          avatarUrl: chat.avatarUrl,
          lastMessagePreview: preview,
          lastMessageAt: message.createdAt,
          unreadCount: isIncoming ? chat.unreadCount + 1 : chat.unreadCount,
          twinEnabled: chat.twinEnabled,
          isMuted: chat.isMuted,
          isArchived: chat.isArchived,
          isOnline: chat.isOnline,
          lastSeenAt: chat.lastSeenAt,
          needsOwnerReason: isIncoming ? chat.needsOwnerReason : null,
          needsOwnerMessageId: isIncoming ? chat.needsOwnerMessageId : null,
          isBlocked: chat.isBlocked,
        );
      }
      if (updatedChat != null) {
        state = AsyncData([updatedChat, ...others]);
      }
    } else if (event case ServerEvent_MessageUpdated(:final message)) {
      if (message.kind != MessageKind.voice) return;
      final updated = current.map((chat) {
        if (chat.id != message.chatId) return chat;
        final isLatest = chat.lastMessageAt == null ||
            !message.createdAt.isBefore(chat.lastMessageAt!);
        if (!isLatest) return chat;
        return ChatSummary(
          id: chat.id,
          kind: chat.kind,
          title: chat.title,
          avatarUrl: chat.avatarUrl,
          lastMessagePreview: formatMessagePreview(message),
          lastMessageAt: chat.lastMessageAt,
          unreadCount: chat.unreadCount,
          twinEnabled: chat.twinEnabled,
          isMuted: chat.isMuted,
          isArchived: chat.isArchived,
          isOnline: chat.isOnline,
          lastSeenAt: chat.lastSeenAt,
          needsOwnerReason: chat.needsOwnerReason,
          needsOwnerMessageId: chat.needsOwnerMessageId,
          isBlocked: chat.isBlocked,
        );
      }).toList();
      state = AsyncData(updated);
    } else if (event case ServerEvent_TwinNeedsOwner(
      :final chatId,
      :final messageId,
      :final reason,
    )) {
      final cleaned = reason.trim();
      final updated = current.map((chat) {
        if (chat.id != chatId) return chat;
        return ChatSummary(
          id: chat.id,
          kind: chat.kind,
          title: chat.title,
          avatarUrl: chat.avatarUrl,
          lastMessagePreview: chat.lastMessagePreview,
          lastMessageAt: chat.lastMessageAt,
          unreadCount: chat.unreadCount,
          twinEnabled: chat.twinEnabled,
          isMuted: chat.isMuted,
          isArchived: chat.isArchived,
          isOnline: chat.isOnline,
          lastSeenAt: chat.lastSeenAt,
          needsOwnerReason:
              cleaned.isEmpty ? 'Owner reply needed' : cleaned,
          needsOwnerMessageId: messageId,
          isBlocked: chat.isBlocked,
        );
      }).toList();
      state = AsyncData(updated);
    }
  }

  Future<void> _refreshSilently() async {
    if (_refreshInFlight) return;
    _refreshInFlight = true;
    try {
      final fetched = await ref.read(chatRepositoryProvider).getChats();
      state = AsyncData(fetched);
    } catch (_) {
      // Keep current chat list on transient refresh failure.
    } finally {
      _refreshInFlight = false;
    }
  }

  Future<void> refresh() async {
    state = const AsyncLoading();
    state = await AsyncValue.guard(
      () => ref.read(chatRepositoryProvider).getChats(),
    );
  }

  Future<ChatSummary> createChat({
    required ChatKind kind,
    required List<UuidValue> memberIds,
    String? title,
    String? description,
  }) async {
    final created = await ref.read(chatRepositoryProvider).createChat(
          kind: kind,
          memberIds: memberIds,
          title: title,
          description: description,
        );
    final current = state.asData?.value ?? const <ChatSummary>[];
    final withoutDup = current.where((c) => c.id != created.id).toList();
    state = AsyncData([created, ...withoutDup]);
    return created;
  }

  Future<void> deleteChat(UuidValue chatId) async {
    await ref.read(chatRepositoryProvider).deleteChat(chatId: chatId);
    final current = state.asData?.value;
    if (current != null) {
      state = AsyncData(current.where((c) => c.id != chatId).toList());
    }
  }

  Future<void> clearChatHistory(UuidValue chatId) async {
    await ref.read(chatRepositoryProvider).clearChatHistory(chatId: chatId);
    ref.invalidate(chatMessagesProvider);
  }

  Future<void> markChatRead(UuidValue chatId) async {
    final current = state.asData?.value;
    if (current == null) return;
    state = AsyncData(
      current
          .map(
            (chat) => chat.id == chatId
                ? ChatSummary(
                    id: chat.id,
                    kind: chat.kind,
                    title: chat.title,
                    avatarUrl: chat.avatarUrl,
                    lastMessagePreview: chat.lastMessagePreview,
                    lastMessageAt: chat.lastMessageAt,
                    unreadCount: 0,
                    twinEnabled: chat.twinEnabled,
                    isMuted: chat.isMuted,
                    isArchived: chat.isArchived,
                    isOnline: chat.isOnline,
                    lastSeenAt: chat.lastSeenAt,
                    needsOwnerReason: chat.needsOwnerReason,
                    needsOwnerMessageId: chat.needsOwnerMessageId,
                    isBlocked: chat.isBlocked,
                  )
                : chat,
          )
          .toList(),
    );
  }

  void clearNeedsOwnerLocal(UuidValue chatId) {
    final current = state.asData?.value;
    if (current == null) return;
    final target = chatId.uuid.toLowerCase();
    state = AsyncData(
      current
          .map(
            (chat) => chat.id.uuid.toLowerCase() == target
                ? ChatSummary(
                    id: chat.id,
                    kind: chat.kind,
                    title: chat.title,
                    avatarUrl: chat.avatarUrl,
                    lastMessagePreview: chat.lastMessagePreview,
                    lastMessageAt: chat.lastMessageAt,
                    unreadCount: chat.unreadCount,
                    twinEnabled: chat.twinEnabled,
                    isMuted: chat.isMuted,
                    isArchived: chat.isArchived,
                    isOnline: chat.isOnline,
                    lastSeenAt: chat.lastSeenAt,
                    needsOwnerReason: null,
                    needsOwnerMessageId: null,
                    isBlocked: chat.isBlocked,
                  )
                : chat,
          )
          .toList(),
    );
  }

  void setChatBlockedLocal(UuidValue chatId, bool isBlocked) {
    final current = state.asData?.value;
    if (current == null) return;
    final target = chatId.uuid.toLowerCase();
    state = AsyncData(
      current
          .map(
            (chat) => chat.id.uuid.toLowerCase() == target
                ? ChatSummary(
                    id: chat.id,
                    kind: chat.kind,
                    title: chat.title,
                    avatarUrl: chat.avatarUrl,
                    lastMessagePreview: chat.lastMessagePreview,
                    lastMessageAt: chat.lastMessageAt,
                    unreadCount: chat.unreadCount,
                    twinEnabled: chat.twinEnabled,
                    isMuted: chat.isMuted,
                    isArchived: chat.isArchived,
                    isOnline: chat.isOnline,
                    lastSeenAt: chat.lastSeenAt,
                    needsOwnerReason: chat.needsOwnerReason,
                    needsOwnerMessageId: chat.needsOwnerMessageId,
                    isBlocked: isBlocked,
                  )
                : chat,
          )
          .toList(),
    );
  }

  Future<void> setTwinEnabled({
    required List<UuidValue> chatIds,
    required bool enabled,
  }) async {
    final previous = state.asData?.value;
    final setIds = chatIds.toSet();
    if (previous != null) {
      state = AsyncData(
        previous
            .map(
              (chat) => setIds.contains(chat.id)
                  ? ChatSummary(
                      id: chat.id,
                      kind: chat.kind,
                      title: chat.title,
                      avatarUrl: chat.avatarUrl,
                      lastMessagePreview: chat.lastMessagePreview,
                      lastMessageAt: chat.lastMessageAt,
                      unreadCount: chat.unreadCount,
                      twinEnabled: enabled,
                      isMuted: chat.isMuted,
                      isArchived: chat.isArchived,
                      isOnline: chat.isOnline,
                      lastSeenAt: chat.lastSeenAt,
                      needsOwnerReason: chat.needsOwnerReason,
                      needsOwnerMessageId: chat.needsOwnerMessageId,
                      isBlocked: chat.isBlocked,
                    )
                  : chat,
            )
            .toList(),
      );
    }

    try {
      await ref.read(chatRepositoryProvider).setTwinForChats(
            chatIds: chatIds,
            enabled: enabled,
          );
    } catch (_) {
      if (previous != null) {
        state = AsyncData(previous);
      }
      rethrow;
    }
  }
}

final chatsProvider = AsyncNotifierProvider<ChatsNotifier, List<ChatSummary>>(
  ChatsNotifier.new,
);

class ContactsNotifier extends AsyncNotifier<List<ContactDto>> {
  @override
  Future<List<ContactDto>> build() async {
    final (isAuthenticated, _, _) = ref.watch(authSessionKeyProvider);
    if (!isAuthenticated) {
      return const <ContactDto>[];
    }
    final contacts = await ref.read(chatRepositoryProvider).getContacts();
    return _sortAlphabetically(contacts);
  }

  static String displayNameFor(ContactDto c) {
    final nick = c.nickname?.trim();
    if (nick != null && nick.isNotEmpty) return nick;
    final display = c.profile.displayName?.trim();
    if (display != null && display.isNotEmpty) return display;
    final first = c.profile.firstName?.trim();
    if (first != null && first.isNotEmpty) return first;
    return c.profile.phone;
  }

  static List<ContactDto> _sortAlphabetically(List<ContactDto> items) {
    final sorted = List<ContactDto>.from(items.where((c) => !c.isBlocked));
    sorted.sort(
      (a, b) => displayNameFor(a)
          .toLowerCase()
          .compareTo(displayNameFor(b).toLowerCase()),
    );
    return sorted;
  }

  Future<void> refresh() async {
    try {
      final fetched = await ref.read(chatRepositoryProvider).getContacts();
      state = AsyncData(_sortAlphabetically(fetched));
    } catch (err, st) {
      if (!state.hasValue) {
        state = AsyncError(err, st);
      }
    }
  }

  Future<void> addContact({
    required UuidValue contactUserId,
    String? nickname,
  }) async {
    await ref.read(chatRepositoryProvider).addContact(
          contactUserId: contactUserId,
          nickname: nickname,
        );
    await refresh();
  }
}

final contactsProvider =
    AsyncNotifierProvider<ContactsNotifier, List<ContactDto>>(
  ContactsNotifier.new,
);

class ChatMessagesQuery {
  const ChatMessagesQuery({
    required this.chatId,
    this.threadId,
    this.limit = 50,
  });

  final UuidValue chatId;
  final UuidValue? threadId;
  final int limit;

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is ChatMessagesQuery &&
          other.chatId == chatId &&
          other.threadId == threadId &&
          other.limit == limit;

  @override
  int get hashCode => Object.hash(chatId, threadId, limit);
}

class ChatMessagesNotifier extends AsyncNotifier<List<MessageDto>> {
  ChatMessagesNotifier(this._query);

  final ChatMessagesQuery _query;

  static List<MessageDto> _sortChronologically(List<MessageDto> items) {
    final copy = List<MessageDto>.from(items);
    copy.sort((a, b) => a.createdAt.compareTo(b.createdAt));
    return copy;
  }

  @override
  Future<List<MessageDto>> build() async {
    final (isAuthenticated, _, _) = ref.watch(authSessionKeyProvider);
    if (!isAuthenticated) {
      return const <MessageDto>[];
    }
    ref.listen<AsyncValue<ServerEvent>>(serverEventsStreamProvider, (_, next) {
      next.whenData((event) {
        final current = state.asData?.value;
        if (current == null) return;

        switch (event) {
          case ServerEvent_MessageReceived(:final message):
            if (message.chatId != _query.chatId) return;
            if (_query.threadId != null &&
                message.threadId != _query.threadId) {
              return;
            }
            if (!current.any((m) => m.id == message.id)) {
              state = AsyncData(_sortChronologically([...current, message]));
            }
          case ServerEvent_MessageUpdated(:final message):
            if (message.chatId != _query.chatId) return;
            final exists = current.any((m) => m.id == message.id);
            if (exists) {
              state = AsyncData(
                current.map((m) => m.id == message.id ? message : m).toList(),
              );
            } else if (_query.threadId == null ||
                message.threadId == _query.threadId) {
              state = AsyncData(_sortChronologically([...current, message]));
            }
          case ServerEvent_MessageDeleted(:final chatId, :final messageId):
            if (chatId != _query.chatId) return;
            state =
                AsyncData(current.where((m) => m.id != messageId).toList());
          case ServerEvent_DeliveryStatusUpdated(
              :final chatId,
              :final messageId,
              :final status
            ):
            if (chatId != _query.chatId) return;
            state = AsyncData(
              current
                  .map(
                    (m) => m.id == messageId
                        ? MessageDto(
                            id: m.id,
                            chatId: m.chatId,
                            senderId: m.senderId,
                            threadId: m.threadId,
                            replyToId: m.replyToId,
                            kind: m.kind,
                            text: m.text,
                            transcript: m.transcript,
                            sentByTwin: m.sentByTwin,
                            deliveryStatus: status,
                            attachment: m.attachment,
                            createdAt: m.createdAt,
                            editedAt: m.editedAt,
                          )
                        : m,
                  )
                  .toList(),
            );
          default:
            break;
        }
      });
    });

    final loaded = await ref.read(messageRepositoryProvider).getMessages(
          chatId: _query.chatId,
          threadId: _query.threadId,
          beforeId: null,
          limit: _query.limit,
        );
    return _sortChronologically(loaded);
  }

  Future<void> sendText({
    required String text,
    UuidValue? replyToId,
  }) async {
    final trimmed = text.trim();
    if (trimmed.isEmpty) return;

    final senderId = ref.read(authControllerProvider).profile?.id ??
        UuidValue.fromString(Namespace.nil.value);
    final tempId = UuidValue.fromString(const Uuid().v4());
    final optimistic = MessageDto(
      id: tempId,
      chatId: _query.chatId,
      senderId: senderId,
      threadId: _query.threadId,
      replyToId: replyToId,
      kind: MessageKind.text,
      text: trimmed,
      transcript: null,
      sentByTwin: false,
      deliveryStatus: DeliveryStatus.sending,
      attachment: null,
      createdAt: DateTime.now().toUtc(),
      editedAt: null,
    );

    final initial = state.asData?.value ?? const <MessageDto>[];
    state = AsyncData(_sortChronologically([...initial, optimistic]));

    try {
      final sent = await ref.read(messageRepositoryProvider).sendMessage(
            chatId: _query.chatId,
            text: trimmed,
            replyToId: replyToId,
            threadId: _query.threadId,
          );

      final current = state.asData?.value ?? const <MessageDto>[];
      final withoutTemp = current.where((m) => m.id != tempId).toList();
      if (!withoutTemp.any((m) => m.id == sent.id)) {
        withoutTemp.add(sent);
      }
      state = AsyncData(_sortChronologically(withoutTemp));
    } catch (_) {
      final current = state.asData?.value ?? const <MessageDto>[];
      state = AsyncData(
        current
            .map(
              (m) => m.id == tempId
                  ? MessageDto(
                      id: m.id,
                      chatId: m.chatId,
                      senderId: m.senderId,
                      threadId: m.threadId,
                      replyToId: m.replyToId,
                      kind: m.kind,
                      text: m.text,
                      transcript: m.transcript,
                      sentByTwin: m.sentByTwin,
                      deliveryStatus: DeliveryStatus.failed,
                      attachment: m.attachment,
                      createdAt: m.createdAt,
                      editedAt: m.editedAt,
                    )
                  : m,
            )
            .toList(),
      );
      rethrow;
    }
  }

  Future<void> sendVoice({
    required List<int> audioBytes,
    required String mimeType,
    required int durationMs,
    UuidValue? replyToId,
  }) async {
    final sent = await ref.read(messageRepositoryProvider).sendVoice(
          chatId: _query.chatId,
          audioBytes: audioBytes,
          mimeType: mimeType,
          durationMs: durationMs,
          replyToId: replyToId,
          threadId: _query.threadId,
        );

    final current = state.asData?.value ?? const <MessageDto>[];
    if (!current.any((m) => m.id == sent.id)) {
      state = AsyncData(_sortChronologically([...current, sent]));
    }
  }

  Future<void> sendAttachment({
    required List<int> fileBytes,
    required String fileName,
    required String mimeType,
    String? caption,
    UuidValue? replyToId,
  }) async {
    final sent = await ref.read(messageRepositoryProvider).sendAttachment(
          chatId: _query.chatId,
          fileBytes: fileBytes,
          fileName: fileName,
          mimeType: mimeType,
          caption: caption,
          replyToId: replyToId,
          threadId: _query.threadId,
        );

    final current = state.asData?.value ?? const <MessageDto>[];
    if (!current.any((m) => m.id == sent.id)) {
      state = AsyncData(_sortChronologically([...current, sent]));
    }
  }

  Future<MessageDto> transcribeMessage(UuidValue messageId) async {
    final updated = await ref
        .read(messageRepositoryProvider)
        .transcribeMessage(messageId: messageId);
    final current = state.asData?.value;
    if (current != null && current.any((m) => m.id == updated.id)) {
      state = AsyncData(
        current.map((m) => m.id == updated.id ? updated : m).toList(),
      );
    }
    return updated;
  }

  Future<MessageDto> editMessage({
    required UuidValue messageId,
    required String text,
  }) async {
    final trimmed = text.trim();
    final updated = await ref.read(messageRepositoryProvider).editMessage(
          messageId: messageId,
          text: trimmed,
        );
    final current = state.asData?.value;
    if (current != null && current.any((m) => m.id == updated.id)) {
      state = AsyncData(
        current.map((m) => m.id == updated.id ? updated : m).toList(),
      );
    }
    return updated;
  }

  Future<void> deleteMessage(UuidValue messageId) async {
    final previous = state.asData?.value;
    if (previous != null) {
      state = AsyncData(previous.where((m) => m.id != messageId).toList());
    }
    try {
      await ref
          .read(messageRepositoryProvider)
          .deleteMessage(messageId: messageId);
      unawaited(
        ref.read(chatThreadsProvider.notifier).loadForChat(_query.chatId),
      );
    } catch (_) {
      if (previous != null) {
        state = AsyncData(previous);
      }
      rethrow;
    }
  }

  Future<MessageDto> clearMessageThread(UuidValue messageId) async {
    final updated = await ref.read(messageRepositoryProvider).setMessageThread(
          messageId: messageId,
          threadId: null,
        );
    final current = state.asData?.value;
    if (current != null && current.any((m) => m.id == updated.id)) {
      state = AsyncData(
        current.map((m) => m.id == updated.id ? updated : m).toList(),
      );
    }
    unawaited(
      ref.read(chatThreadsProvider.notifier).loadForChat(_query.chatId),
    );
    return updated;
  }

  UuidValue? _targetMessageId;
  UuidValue? get targetMessageId => _targetMessageId;

  // Запрашивает программный скролл к конкретному messageId (из поиска или «Памяти»)
  void requestScrollToMessage(UuidValue messageId) {
    _targetMessageId = messageId;
    final current = state.asData?.value;
    if (current != null) {
      state = AsyncData(List<MessageDto>.from(current));
    }
  }

  void clearTargetMessage() {
    _targetMessageId = null;
  }

  // Загружает более старые сообщения по курсору beforeId без дублей
  Future<void> loadMore() async {
    final current = state.asData?.value;
    if (current == null || current.isEmpty) return;

    final oldestId = current.first.id;
    final older = await ref.read(messageRepositoryProvider).getMessages(
          chatId: _query.chatId,
          threadId: _query.threadId,
          beforeId: oldestId,
          limit: _query.limit,
        );
    if (older.isEmpty) return;

    final existingIds = current.map((m) => m.id).toSet();
    final uniqueOlder = older.where((m) => !existingIds.contains(m.id)).toList();
    if (uniqueOlder.isNotEmpty) {
      state = AsyncData(_sortChronologically([...uniqueOlder, ...current]));
    }
  }
}

final chatMessagesProvider = AsyncNotifierProvider.family<
    ChatMessagesNotifier, List<MessageDto>, ChatMessagesQuery>(
  ChatMessagesNotifier.new,
);

class ChatThreadsNotifier extends Notifier<Map<UuidValue, List<ThreadDto>>> {
  @override
  Map<UuidValue, List<ThreadDto>> build() {
    final (isAuthenticated, _, _) = ref.watch(authSessionKeyProvider);
    if (!isAuthenticated) {
      return const <UuidValue, List<ThreadDto>>{};
    }
    ref.listen<AsyncValue<ServerEvent>>(serverEventsStreamProvider, (_, next) {
      next.whenData((event) {
        if (event case ServerEvent_ThreadUpdated(:final thread)) {
          final currentForChat =
              List<ThreadDto>.from(state[thread.chatId] ?? const <ThreadDto>[]);
          final idx = currentForChat.indexWhere((t) => t.id == thread.id);
          if (idx >= 0) {
            currentForChat[idx] = thread;
          } else {
            currentForChat.add(thread);
          }
          final nextMap = Map<UuidValue, List<ThreadDto>>.from(state);
          nextMap[thread.chatId] = currentForChat;
          state = nextMap;
        } else if (event case ServerEvent_MessageDeleted(:final chatId)) {
          if (state.containsKey(chatId)) {
            unawaited(loadForChat(chatId));
          }
        }
      });
    });
    return const <UuidValue, List<ThreadDto>>{};
  }

  /// Fetches real thread titles from `GET /api/v1/chats/{id}/threads` so stale `Тред #N`
  /// fallbacks are replaced immediately on chat open.
  Future<void> loadForChat(UuidValue chatId) async {
    try {
      final threads =
          await ref.read(chatRepositoryProvider).getChatThreads(chatId: chatId);
      final nextMap = Map<UuidValue, List<ThreadDto>>.from(state);
      nextMap[chatId] = threads;
      state = nextMap;
    } catch (_) {
      // Keep cached/WS threads if transient network error occurs.
    }
  }
}

final chatThreadsProvider =
    NotifierProvider<ChatThreadsNotifier, Map<UuidValue, List<ThreadDto>>>(
  ChatThreadsNotifier.new,
);

class ChatInfoNotifier extends AsyncNotifier<ChatInfoDto> {
  ChatInfoNotifier(this._chatId);

  final UuidValue _chatId;

  @override
  Future<ChatInfoDto> build() async {
    ref.watch(authSessionKeyProvider);
    ref.listen<AsyncValue<ServerEvent>>(serverEventsStreamProvider, (_, next) {
      next.whenData((event) {
        final current = state.asData?.value;
        if (current == null) return;

        if (event case ServerEvent_MemoryExtracted(:final memory)) {
          if (memory.chatId != _chatId) return;
          if (current.memories.any((m) => m.id == memory.id)) return;
          state = AsyncData(
            ChatInfoDto(
              chat: current.chat,
              peerProfile: current.peerProfile,
              description: current.description,
              memberCount: current.memberCount,
              members: current.members,
              memories: [memory, ...current.memories],
              media: current.media,
              voices: current.voices,
              files: current.files,
              links: current.links,
              sharedGroups: current.sharedGroups,
            ),
          );
        } else if (event case ServerEvent_MemoryUpdated(:final memory)) {
          if (memory.chatId != _chatId) return;
          final updatedMemories = current.memories.map((m) {
            return m.id == memory.id ? memory : m;
          }).toList();
          state = AsyncData(
            ChatInfoDto(
              chat: current.chat,
              peerProfile: current.peerProfile,
              description: current.description,
              memberCount: current.memberCount,
              members: current.members,
              memories: updatedMemories,
              media: current.media,
              voices: current.voices,
              files: current.files,
              links: current.links,
              sharedGroups: current.sharedGroups,
            ),
          );
        }
      });
    });

    return ref.read(chatRepositoryProvider).getChatInfo(chatId: _chatId);
  }

  Future<void> refresh() async {
    state = const AsyncLoading();
    state = await AsyncValue.guard(
      () => ref.read(chatRepositoryProvider).getChatInfo(chatId: _chatId),
    );
  }

  Future<void> setTwinEnabled(bool enabled) async {
    await ref.read(chatsProvider.notifier).setTwinEnabled(
          chatIds: [_chatId],
          enabled: enabled,
        );
    await refresh();
  }
}

final chatInfoProvider =
    AsyncNotifierProvider.family<ChatInfoNotifier, ChatInfoDto, UuidValue>(
  ChatInfoNotifier.new,
);


enum ChatInfoTab { memories, media, voices, files, links, sharedGroups }

extension ChatInfoDtoTabs on ChatInfoDto {
  // Вычисляет только непустые вкладки карточки чата
  List<ChatInfoTab> get nonEmptyTabs {
    return [
      if (memories.isNotEmpty) ChatInfoTab.memories,
      if (media.isNotEmpty) ChatInfoTab.media,
      if (voices.isNotEmpty) ChatInfoTab.voices,
      if (files.isNotEmpty) ChatInfoTab.files,
      if (links.isNotEmpty) ChatInfoTab.links,
      if (sharedGroups.isNotEmpty) ChatInfoTab.sharedGroups,
    ];
  }
}

class ChatSelectionNotifier extends Notifier<Set<UuidValue>> {
  @override
  Set<UuidValue> build() {
    ref.watch(authSessionKeyProvider);
    return const <UuidValue>{};
  }

  void toggle(UuidValue chatId) {
    final next = Set<UuidValue>.from(state);
    if (!next.add(chatId)) {
      next.remove(chatId);
    }
    state = next;
  }

  void selectAll(Iterable<UuidValue> chatIds) {
    state = Set<UuidValue>.from(chatIds);
  }

  void clear() {
    if (state.isNotEmpty) {
      state = const <UuidValue>{};
    }
  }

  // Массовое включение/выключение ИИ-двойника для выбранных чатов
  Future<void> setTwinForSelected(bool enabled) async {
    if (state.isEmpty) return;
    await ref.read(chatsProvider.notifier).setTwinEnabled(
          chatIds: state.toList(),
          enabled: enabled,
        );
    clear();
  }
}

final chatSelectionProvider =
    NotifierProvider<ChatSelectionNotifier, Set<UuidValue>>(
  ChatSelectionNotifier.new,
);


class WsConnectionNotifier extends Notifier<ConnectionState> {
  ConnectionState? _previous;

  @override
  ConnectionState build() {
    ref.listen<AsyncValue<ServerEvent>>(serverEventsStreamProvider, (_, next) {
      next.whenData((event) {
        if (event case ServerEvent_ConnectionStateChanged(:final state)) {
          final prev = _previous;
          _previous = state;
          this.state = state;

          final recovered = state == ConnectionState.connected &&
              (prev == ConnectionState.reconnecting ||
                  prev == ConnectionState.disconnected);
          if (recovered) {
            Future<void>.microtask(() async {
              await ref.read(chatsProvider.notifier).refresh();
              ref.invalidate(chatMessagesProvider);
            });
          }
        }
      });
    });
    return ConnectionState.connecting;
  }
}

final wsConnectionStateProvider =
    NotifierProvider<WsConnectionNotifier, ConnectionState>(
  WsConnectionNotifier.new,
);

class UserPresenceInfo {
  const UserPresenceInfo({
    required this.isOnline,
    this.lastSeenAt,
  });

  final bool isOnline;
  final DateTime? lastSeenAt;
}

class PresenceAndTypingState {
  const PresenceAndTypingState({
    this.presenceByUserId = const <String, UserPresenceInfo>{},
    this.typingUsersByChat = const <String, Set<String>>{},
  });

  final Map<String, UserPresenceInfo> presenceByUserId;
  final Map<String, Set<String>> typingUsersByChat;

  UserPresenceInfo? presenceForUser(UuidValue? userId) {
    if (userId == null) return null;
    return presenceByUserId[userId.uuid.toLowerCase()];
  }

  bool isAnyoneTyping(UuidValue chatId, {UuidValue? excludeUserId}) {
    final users = typingUsersByChat[chatId.uuid.toLowerCase()];
    if (users == null || users.isEmpty) return false;
    final excluded = excludeUserId?.uuid.toLowerCase();
    if (excluded == null) return true;
    return users.any((u) => u != excluded);
  }

  PresenceAndTypingState copyWith({
    Map<String, UserPresenceInfo>? presenceByUserId,
    Map<String, Set<String>>? typingUsersByChat,
  }) {
    return PresenceAndTypingState(
      presenceByUserId: presenceByUserId ?? this.presenceByUserId,
      typingUsersByChat: typingUsersByChat ?? this.typingUsersByChat,
    );
  }
}

class PresenceAndTypingNotifier extends Notifier<PresenceAndTypingState> {
  final Map<String, Timer> _typingExpiryTimers = <String, Timer>{};

  @override
  PresenceAndTypingState build() {
    final (isAuthenticated, _, _) = ref.watch(authSessionKeyProvider);
    ref.onDispose(() {
      for (final timer in _typingExpiryTimers.values) {
        timer.cancel();
      }
      _typingExpiryTimers.clear();
    });
    if (!isAuthenticated) {
      return const PresenceAndTypingState();
    }
    ref.listen<AsyncValue<ServerEvent>>(serverEventsStreamProvider, (_, next) {
      next.whenData(_onEvent);
    });
    return const PresenceAndTypingState();
  }

  static DateTime? _newerTimestamp(DateTime? a, DateTime? b) {
    if (a == null) return b;
    if (b == null) return a;
    return a.toUtc().isAfter(b.toUtc()) ? a : b;
  }

  void _onEvent(ServerEvent event) {
    if (event case ServerEvent_PresenceChanged(
      :final userId,
      :final isOnline,
      :final lastSeenAt,
    )) {
      final key = userId.uuid.toLowerCase();
      final existing = state.presenceByUserId[key];
      final nextPresence =
          Map<String, UserPresenceInfo>.from(state.presenceByUserId);
      nextPresence[key] = UserPresenceInfo(
        isOnline: isOnline,
        lastSeenAt: _newerTimestamp(lastSeenAt, existing?.lastSeenAt),
      );
      state = state.copyWith(presenceByUserId: nextPresence);
    } else if (event case ServerEvent_TypingChanged(
      :final chatId,
      :final userId,
      :final isTyping,
    )) {
      _setTyping(
        chatKey: chatId.uuid.toLowerCase(),
        userKey: userId.uuid.toLowerCase(),
        isTyping: isTyping,
      );
    } else if (event case ServerEvent_MessageReceived(:final message)) {
      final senderKey = message.senderId.uuid.toLowerCase();
      _setTyping(
        chatKey: message.chatId.uuid.toLowerCase(),
        userKey: senderKey,
        isTyping: false,
      );
      if (!message.sentByTwin) {
        final existing = state.presenceByUserId[senderKey];
        final updatedLastSeen =
            _newerTimestamp(message.createdAt, existing?.lastSeenAt);
        if (updatedLastSeen != existing?.lastSeenAt) {
          final nextPresence =
              Map<String, UserPresenceInfo>.from(state.presenceByUserId);
          nextPresence[senderKey] = UserPresenceInfo(
            isOnline: existing?.isOnline ?? false,
            lastSeenAt: updatedLastSeen,
          );
          state = state.copyWith(presenceByUserId: nextPresence);
        }
      }
    }
  }

  void _setTyping({
    required String chatKey,
    required String userKey,
    required bool isTyping,
  }) {
    final timerKey = '$chatKey:$userKey';
    _typingExpiryTimers.remove(timerKey)?.cancel();

    final nextTyping = <String, Set<String>>{
      for (final e in state.typingUsersByChat.entries)
        e.key: Set<String>.from(e.value),
    };
    final users = nextTyping.putIfAbsent(chatKey, () => <String>{});
    final changed = isTyping ? users.add(userKey) : users.remove(userKey);
    if (users.isEmpty) {
      nextTyping.remove(chatKey);
    }
    if (isTyping) {
      _typingExpiryTimers[timerKey] = Timer(const Duration(seconds: 6), () {
        _setTyping(chatKey: chatKey, userKey: userKey, isTyping: false);
      });
    }
    if (changed) {
      state = state.copyWith(typingUsersByChat: nextTyping);
    }
  }
}

final presenceAndTypingProvider =
    NotifierProvider<PresenceAndTypingNotifier, PresenceAndTypingState>(
  PresenceAndTypingNotifier.new,
);

class VoiceTranscriptionState {
  const VoiceTranscriptionState({
    this.inProgressIds = const <String>{},
    this.errorByMessageId = const <String, String>{},
  });

  final Set<String> inProgressIds;
  final Map<String, String> errorByMessageId;

  VoiceTranscriptionState copyWith({
    Set<String>? inProgressIds,
    Map<String, String>? errorByMessageId,
  }) {
    return VoiceTranscriptionState(
      inProgressIds: inProgressIds ?? this.inProgressIds,
      errorByMessageId: errorByMessageId ?? this.errorByMessageId,
    );
  }
}

class VoiceTranscriptionNotifier extends Notifier<VoiceTranscriptionState> {
  final Map<String, Timer> _timeouts = <String, Timer>{};

  @override
  VoiceTranscriptionState build() {
    final (isAuthenticated, _, _) = ref.watch(authSessionKeyProvider);
    ref.onDispose(() {
      for (final timer in _timeouts.values) {
        timer.cancel();
      }
      _timeouts.clear();
    });
    if (!isAuthenticated) {
      return const VoiceTranscriptionState();
    }
    ref.listen<AsyncValue<ServerEvent>>(serverEventsStreamProvider, (_, next) {
      next.whenData(_onEvent);
    });
    return const VoiceTranscriptionState();
  }

  void _onEvent(ServerEvent event) {
    if (event case ServerEvent_MessageUpdated(:final message)) {
      if (message.transcript?.trim().isNotEmpty == true) {
        clearStatus(message.id.uuid);
      }
    } else if (event case ServerEvent_TranscriptionFailed(:final messageId)) {
      markFailed(messageId.uuid);
    }
  }

  void startTracking(
    String messageId, {
    Duration timeout = const Duration(seconds: 25),
  }) {
    _timeouts.remove(messageId)?.cancel();
    final nextInProgress = Set<String>.from(state.inProgressIds)
      ..add(messageId);
    final nextErrors = Map<String, String>.from(state.errorByMessageId)
      ..remove(messageId);
    state = state.copyWith(
      inProgressIds: nextInProgress,
      errorByMessageId: nextErrors,
    );
    _timeouts[messageId] = Timer(timeout, () {
      markFailed(messageId);
    });
  }

  void markFailed(
    String messageId, {
    String message = 'Не удалось распознать аудио',
  }) {
    _timeouts.remove(messageId)?.cancel();
    final nextInProgress = Set<String>.from(state.inProgressIds)
      ..remove(messageId);
    final nextErrors = Map<String, String>.from(state.errorByMessageId);
    nextErrors[messageId] = message;
    state = state.copyWith(
      inProgressIds: nextInProgress,
      errorByMessageId: nextErrors,
    );
  }

  void clearStatus(String messageId) {
    _timeouts.remove(messageId)?.cancel();
    if (!state.inProgressIds.contains(messageId) &&
        !state.errorByMessageId.containsKey(messageId)) {
      return;
    }
    final nextInProgress = Set<String>.from(state.inProgressIds)
      ..remove(messageId);
    final nextErrors = Map<String, String>.from(state.errorByMessageId)
      ..remove(messageId);
    state = state.copyWith(
      inProgressIds: nextInProgress,
      errorByMessageId: nextErrors,
    );
  }
}

final voiceTranscriptionProvider =
    NotifierProvider<VoiceTranscriptionNotifier, VoiceTranscriptionState>(
  VoiceTranscriptionNotifier.new,
);
