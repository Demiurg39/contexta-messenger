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
  if (!AppConfig.useMock) {
    final auth = ref.watch(authControllerProvider);
    if (!auth.isAuthenticated || auth.accessToken == null) {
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

class ChatsNotifier extends AsyncNotifier<List<ChatSummary>> {
  @override
  Future<List<ChatSummary>> build() async {
    ref.listen<AsyncValue<ServerEvent>>(serverEventsStreamProvider, (_, next) {
      next.whenData(_handleServerEvent);
    });

    final repo = ref.read(chatRepositoryProvider);
    return repo.getChats();
  }

  void _handleServerEvent(ServerEvent event) {
    final current = state.asData?.value;
    if (current == null) return;

    if (event case ServerEvent_MessageReceived(:final message)) {
      final updated = current.map((chat) {
        if (chat.id != message.chatId) return chat;
        final preview = message.text ??
            message.transcript ??
            message.attachment?.fileName ??
            'Вложение';
        return ChatSummary(
          id: chat.id,
          kind: chat.kind,
          title: chat.title,
          avatarUrl: chat.avatarUrl,
          lastMessagePreview: preview,
          lastMessageAt: message.createdAt,
          unreadCount: chat.unreadCount + 1,
          twinEnabled: chat.twinEnabled,
          isMuted: chat.isMuted,
          isArchived: chat.isArchived,
        );
      }).toList();
      state = AsyncData(updated);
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
    state = AsyncData([created, ...current]);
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

  Future<void> setTwinEnabled({
    required List<UuidValue> chatIds,
    required bool enabled,
  }) async {
    await ref.read(chatRepositoryProvider).setTwinForChats(
          chatIds: chatIds,
          enabled: enabled,
        );
    final current = state.asData?.value;
    if (current == null) return;
    final setIds = chatIds.toSet();
    state = AsyncData(
      current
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
                  )
                : chat,
          )
          .toList(),
    );
  }
}

final chatsProvider = AsyncNotifierProvider<ChatsNotifier, List<ChatSummary>>(
  ChatsNotifier.new,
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

  @override
  Future<List<MessageDto>> build() async {
    ref.listen<AsyncValue<ServerEvent>>(serverEventsStreamProvider, (_, next) {
      next.whenData((event) {
        if (event case ServerEvent_MessageReceived(:final message)) {
          if (message.chatId != _query.chatId) return;
          if (_query.threadId != null && message.threadId != _query.threadId) {
            return;
          }
          final current = state.asData?.value;
          if (current == null) return;
          final alreadyExists = current.any((m) => m.id == message.id);
          if (!alreadyExists) {
            state = AsyncData([...current, message]);
          }
        }
      });
    });

    return ref.read(messageRepositoryProvider).getMessages(
          chatId: _query.chatId,
          threadId: _query.threadId,
          beforeId: null,
          limit: _query.limit,
        );
  }

  Future<void> sendText({
    required String text,
    UuidValue? replyToId,
  }) async {
    final trimmed = text.trim();
    if (trimmed.isEmpty) return;

    final sent = await ref.read(messageRepositoryProvider).sendMessage(
          chatId: _query.chatId,
          text: trimmed,
          replyToId: replyToId,
          threadId: _query.threadId,
        );

    final current = state.asData?.value ?? const <MessageDto>[];
    if (!current.any((m) => m.id == sent.id)) {
      state = AsyncData([...current, sent]);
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
      state = AsyncData([...current, sent]);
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
      state = AsyncData([...current, sent]);
    }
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
      state = AsyncData([...uniqueOlder, ...current]);
    }
  }
}

final chatMessagesProvider = AsyncNotifierProvider.family<
    ChatMessagesNotifier, List<MessageDto>, ChatMessagesQuery>(
  ChatMessagesNotifier.new,
);

class ChatInfoNotifier extends AsyncNotifier<ChatInfoDto> {
  ChatInfoNotifier(this._chatId);

  final UuidValue _chatId;

  @override
  Future<ChatInfoDto> build() async {
    ref.listen<AsyncValue<ServerEvent>>(serverEventsStreamProvider, (_, next) {
      next.whenData((event) {
        if (event case ServerEvent_MemoryUpdated(:final memory)) {
          if (memory.chatId != _chatId) return;
          final current = state.asData?.value;
          if (current == null) return;
          final updatedMemories = current.memories.map((m) {
            return m.id == memory.id ? memory : m;
          }).toList();
          state = AsyncData(
            ChatInfoDto(
              chat: current.chat,
              peerProfile: current.peerProfile,
              description: current.description,
              memberCount: current.memberCount,
              memories: updatedMemories,
              media: current.media,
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


enum ChatInfoTab { memories, media, files, links, sharedGroups }

extension ChatInfoDtoTabs on ChatInfoDto {
  // Вычисляет только непустые вкладки карточки чата
  List<ChatInfoTab> get nonEmptyTabs {
    return [
      if (memories.isNotEmpty) ChatInfoTab.memories,
      if (media.isNotEmpty) ChatInfoTab.media,
      if (files.isNotEmpty) ChatInfoTab.files,
      if (links.isNotEmpty) ChatInfoTab.links,
      if (sharedGroups.isNotEmpty) ChatInfoTab.sharedGroups,
    ];
  }
}

class ChatSelectionNotifier extends Notifier<Set<UuidValue>> {
  @override
  Set<UuidValue> build() => const <UuidValue>{};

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
