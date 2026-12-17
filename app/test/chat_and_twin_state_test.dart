import 'dart:async';

import 'package:app/data/mock_rust_lib_api.dart';
import 'package:app/src/rust/api/events.dart';
import 'package:app/src/rust/third_party/contexta_common/models.dart';
import 'package:app/state/app_providers.dart';
import 'package:app/state/chat_controller.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:uuid/uuid.dart';

class _TestMockRustLibApi extends MockRustLibApi {
  final StreamController<ServerEvent> extraEvents =
      StreamController<ServerEvent>.broadcast();
  final List<ChatSummary> extraChats = [];
  int getChatsCalls = 0;

  @override
  Stream<ServerEvent> crateApiEventsSubscribeEvents() {
    final controller = StreamController<ServerEvent>.broadcast();
    final sub1 = super.crateApiEventsSubscribeEvents().listen(controller.add);
    final sub2 = extraEvents.stream.listen(controller.add);
    controller.onCancel = () async {
      await sub1.cancel();
      await sub2.cancel();
    };
    return controller.stream;
  }

  @override
  Future<List<ChatSummary>> crateApiChatsGetChats() async {
    getChatsCalls++;
    final base = await super.crateApiChatsGetChats();
    return [...extraChats, ...base];
  }

  Future<void> closeExtra() => extraEvents.close();
}

void main() {
  const uuid = Uuid();

  test('ChatsNotifier prepends ChatCreated without duplicates', () async {
    final mockApi = _TestMockRustLibApi();
    final container = ProviderContainer(
      overrides: [rustLibApiProvider.overrideWithValue(mockApi)],
    );
    addTearDown(() async {
      container.dispose();
      await mockApi.closeExtra();
      await mockApi.dispose();
    });

    final sub = container.listen(chatsProvider, (_, _) {});
    addTearDown(sub.close);
    final initial = await container.read(chatsProvider.future);
    final initialCount = initial.length;

    final newChat = ChatSummary(
      id: UuidValue.fromString(uuid.v4()),
      kind: ChatKind.direct,
      title: 'Алиса',
      avatarUrl: null,
      lastMessagePreview: null,
      lastMessageAt: null,
      unreadCount: 0,
      twinEnabled: false,
      isMuted: false,
      isArchived: false,
    );

    mockApi.extraEvents.add(ServerEvent.chatCreated(chat: newChat));
    await Future<void>.delayed(const Duration(milliseconds: 20));

    var chats = container.read(chatsProvider).asData!.value;
    expect(chats.length, initialCount + 1);
    expect(chats.first.id, newChat.id);
    expect(chats.first.title, 'Алиса');

    // Duplicate ChatCreated replaces in-place without duplicating
    mockApi.extraEvents.add(ServerEvent.chatCreated(chat: newChat));
    await Future<void>.delayed(const Duration(milliseconds: 20));
    chats = container.read(chatsProvider).asData!.value;
    expect(chats.length, initialCount + 1);
  });

  test('ChatsNotifier auto-refreshes when MessageReceived arrives for unknown chat', () async {
    final mockApi = _TestMockRustLibApi();
    final container = ProviderContainer(
      overrides: [rustLibApiProvider.overrideWithValue(mockApi)],
    );
    addTearDown(() async {
      container.dispose();
      await mockApi.closeExtra();
      await mockApi.dispose();
    });

    final sub = container.listen(chatsProvider, (_, _) {});
    addTearDown(sub.close);
    await container.read(chatsProvider.future);
    expect(mockApi.getChatsCalls, 1);

    final unknownChatId = UuidValue.fromString(uuid.v4());
    mockApi.extraChats.add(
      ChatSummary(
        id: unknownChatId,
        kind: ChatKind.direct,
        title: 'Новый собеседник',
        avatarUrl: null,
        lastMessagePreview: 'Привет!',
        lastMessageAt: DateTime.now(),
        unreadCount: 1,
        twinEnabled: false,
        isMuted: false,
        isArchived: false,
      ),
    );

    mockApi.extraEvents.add(
      ServerEvent.messageReceived(
        message: MessageDto(
          id: UuidValue.fromString(uuid.v4()),
          chatId: unknownChatId,
          senderId: UuidValue.fromString(uuid.v4()),
          threadId: null,
          replyToId: null,
          kind: MessageKind.text,
          text: 'Привет!',
          transcript: null,
          sentByTwin: false,
          deliveryStatus: DeliveryStatus.sent,
          attachment: null,
          createdAt: DateTime.now(),
          editedAt: null,
        ),
      ),
    );
    await Future<void>.delayed(const Duration(milliseconds: 30));

    expect(mockApi.getChatsCalls, 2);
    final chats = container.read(chatsProvider).asData!.value;
    expect(chats.any((c) => c.id == unknownChatId), isTrue);
  });
}
