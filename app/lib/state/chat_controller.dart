import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:uuid/uuid.dart';

import '../src/rust/api/events.dart';
import '../src/rust/third_party/contexta_common/models.dart';
import 'app_providers.dart';

final serverEventsStreamProvider = StreamProvider<ServerEvent>((ref) {
  final repo = ref.watch(twinAndEventsRepositoryProvider);
  final controller = StreamController<ServerEvent>();
  StreamSubscription<ServerEvent>? sub;

  sub = repo.subscribeEvents().listen(
    controller.add,
    onError: controller.addError,
    onDone: controller.close,
  );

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
}

final chatMessagesProvider = AsyncNotifierProvider.family<
    ChatMessagesNotifier, List<MessageDto>, ChatMessagesQuery>(
  ChatMessagesNotifier.new,
);
