import 'dart:async';

import 'package:app/data/mock_rust_lib_api.dart';
import 'package:app/models/ui_models.dart'
    show ChatListItemModel, ChatMessageItemModel, VoiceAttachmentModel;
import 'package:app/screens/chat/chat_profile_screen.dart';
import 'package:app/screens/chat/chat_screen.dart';
import 'package:app/screens/connected/ui_mappers.dart';
import 'package:app/screens/home/chats_tab.dart';
import 'package:app/screens/home/contacts_tab.dart';
import 'package:app/screens/profile/digital_twin_settings_screen.dart';
import 'package:app/screens/search/search_screen.dart';
import 'package:app/src/rust/api.dart';
import 'package:app/src/rust/api/events.dart';
import 'package:app/src/rust/third_party/contexta_common/models.dart';
import 'package:app/services/biometric_and_push_service.dart';
import 'package:app/state/app_providers.dart';
import 'package:app/state/auth_controller.dart';
import 'package:app/state/chat_controller.dart';
import 'package:app/state/notifications_controller.dart';
import 'package:app/state/twin_memory_controller.dart';
import 'package:app/theme/app_theme.dart';
import 'package:app/utils/formatters.dart';
import 'package:app/widgets/chat_input_bar.dart';
import 'package:app/widgets/context_whisper_helper.dart';
import 'package:app/widgets/ghost_text_helper.dart';
import 'package:app/widgets/voice_message_player.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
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
      isOnline: false,
      lastSeenAt: null,
      needsOwnerReason: null,
      needsOwnerMessageId: null,
      isBlocked: false,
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
        isOnline: false,
        lastSeenAt: null,
        needsOwnerReason: null,
        needsOwnerMessageId: null,
        isBlocked: false,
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

  test('TwinAndFraudNotifier stores TwinDraftSuggested immediately and clears on consume', () async {
    final mockApi = _TestMockRustLibApi();
    final container = ProviderContainer(
      overrides: [rustLibApiProvider.overrideWithValue(mockApi)],
    );
    addTearDown(() async {
      container.dispose();
      await mockApi.closeExtra();
      await mockApi.dispose();
    });

    final sub = container.listen(twinAndFraudProvider, (_, _) {});
    addTearDown(sub.close);

    final chatId = UuidValue.fromString(uuid.v4());
    mockApi.emitGhostText(chatId: chatId, suggestedText: 'Да, буду к 18:00');
    await Future<void>.delayed(const Duration(milliseconds: 20));

    final state = container.read(twinAndFraudProvider);
    expect(state.draftForChat(chatId), 'Да, буду к 18:00');
    // Case-insensitive UUID lookup works too
    expect(
      state.draftForChat(UuidValue.fromString(chatId.uuid.toUpperCase())),
      'Да, буду к 18:00',
    );

    container.read(twinAndFraudProvider.notifier).consumeDraft(chatId);
    expect(container.read(twinAndFraudProvider).draftForChat(chatId), isNull);
  });

  testWidgets('ChatInputBar shows ghost-text chip, accepts on tap/Tab, dismisses on X', (tester) async {
    String? accepted;
    var dismissedCount = 0;
    String? sentText;

    await tester.pumpWidget(
      MaterialApp(
        theme: AppTheme.buildTheme(variant: AppThemeVariant.light),
        home: Scaffold(
          body: ChatInputBar(
            ghostText: 'Ок, скоро буду',
            onSendText: (t) => sentText = t,
            onVoiceRecorded: (_) {},
            onGhostTextAccepted: (t) => accepted = t,
            onGhostTextDismissed: () => dismissedCount++,
          ),
        ),
      ),
    );

    expect(find.byKey(const Key('ghost_text_chip')), findsOneWidget);
    expect(find.text('Ок, скоро буду'), findsWidgets);

    // Tap suggestion chip -> accepts into input without firing dismiss
    await tester.tap(find.byKey(const Key('ghost_text_chip')));
    await tester.pump();
    expect(accepted, 'Ок, скоро буду');
    expect(dismissedCount, 0);
    expect(find.byKey(const Key('ghost_text_chip')), findsNothing);

    // Send accepted text -> clears input
    await tester.tap(find.byIcon(Icons.arrow_upward_rounded));
    await tester.pump();
    expect(sentText, 'Ок, скоро буду');

    // Re-pump with a new ghost suggestion and test X dismiss + Tab accept
    await tester.pumpWidget(
      MaterialApp(
        theme: AppTheme.buildTheme(variant: AppThemeVariant.light),
        home: Scaffold(
          body: ChatInputBar(
            ghostText: 'Договорились!',
            onSendText: (t) => sentText = t,
            onVoiceRecorded: (_) {},
            onGhostTextAccepted: (t) => accepted = t,
            onGhostTextDismissed: () => dismissedCount++,
          ),
        ),
      ),
    );
    expect(find.byKey(const Key('ghost_text_chip')), findsOneWidget);

    await tester.tap(find.byKey(const Key('ghost_text_dismiss')));
    await tester.pump();
    expect(dismissedCount, 1);
    expect(find.byKey(const Key('ghost_text_chip')), findsNothing);

    // New suggestion accepted via Tab key
    await tester.pumpWidget(
      MaterialApp(
        theme: AppTheme.buildTheme(variant: AppThemeVariant.light),
        home: Scaffold(
          body: ChatInputBar(
            ghostText: 'Увидимся завтра',
            onSendText: (t) => sentText = t,
            onVoiceRecorded: (_) {},
            onGhostTextAccepted: (t) => accepted = t,
            onGhostTextDismissed: () => dismissedCount++,
          ),
        ),
      ),
    );
    await tester.tap(find.byType(TextField));
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.tab);
    await tester.pump();
    expect(accepted, 'Увидимся завтра');
  });

  testWidgets('ChatsTab selection bar shows single stateful Digital Twin toggle', (tester) async {
    ChatsBulkAction? firedAction;
    const chatOff = ChatListItemModel(
      id: 'chat-1',
      title: 'Алиса',
      initials: 'А',
      lastMessagePreview: 'Привет',
      timeLabel: '12:00',
      isTwinActive: false,
    );
    const chatOn = ChatListItemModel(
      id: 'chat-1',
      title: 'Алиса',
      initials: 'А',
      lastMessagePreview: 'Привет',
      timeLabel: '12:00',
      isTwinActive: true,
    );

    await tester.pumpWidget(
      MaterialApp(
        theme: AppTheme.buildTheme(variant: AppThemeVariant.light),
        home: ChatsTab(
          headerTitle: 'Чаты',
          chats: const [chatOff],
          selectedChatIds: const {'chat-1'},
          onChatTap: (_) {},
          onChatLongPress: (_) {},
          onBulkAction: (a) => firedAction = a,
          onExitSelection: () {},
        ),
      ),
    );

    expect(find.byKey(const Key('chats_bulk_twin_toggle')), findsOneWidget);
    expect(find.byTooltip('Включить цифрового двойника'), findsOneWidget);
    expect(find.byTooltip('Выключить цифрового двойника'), findsNothing);

    await tester.tap(find.byKey(const Key('chats_bulk_twin_toggle')));
    expect(firedAction, ChatsBulkAction.enableTwin);

    // When twin is already enabled on selected chat -> single toggle switches to disable
    await tester.pumpWidget(
      MaterialApp(
        theme: AppTheme.buildTheme(variant: AppThemeVariant.light),
        home: ChatsTab(
          headerTitle: 'Чаты',
          chats: const [chatOn],
          selectedChatIds: const {'chat-1'},
          onChatTap: (_) {},
          onChatLongPress: (_) {},
          onBulkAction: (a) => firedAction = a,
          onExitSelection: () {},
        ),
      ),
    );

    expect(find.byKey(const Key('chats_bulk_twin_toggle')), findsOneWidget);
    expect(find.byTooltip('Выключить цифрового двойника'), findsOneWidget);
    expect(find.byTooltip('Включить цифрового двойника'), findsNothing);

    await tester.tap(find.byKey(const Key('chats_bulk_twin_toggle')));
    expect(firedAction, ChatsBulkAction.disableTwin);
  });

  testWidgets('ChatScreen menu shows single stateful Digital Twin toggle', (tester) async {
    ChatHeaderMenuAction? selectedAction;

    await tester.pumpWidget(
      MaterialApp(
        theme: AppTheme.buildTheme(variant: AppThemeVariant.light),
        home: ChatScreen(
          chatTitle: 'Алиса',
          messages: const [],
          threads: const [],
          isTwinActive: false,
          onSendText: (_) {},
          onVoiceRecorded: (_) {},
          onMenuAction: (a) => selectedAction = a,
        ),
      ),
    );

    await tester.tap(find.byTooltip('Меню чата'));
    await tester.pumpAndSettle();
    expect(find.text('Включить цифрового двойника'), findsOneWidget);
    expect(find.text('Выключить цифрового двойника'), findsNothing);

    await tester.tap(find.text('Включить цифрового двойника'));
    await tester.pumpAndSettle();
    expect(selectedAction, ChatHeaderMenuAction.toggleTwin);

    await tester.pumpWidget(
      MaterialApp(
        theme: AppTheme.buildTheme(variant: AppThemeVariant.light),
        home: ChatScreen(
          chatTitle: 'Алиса',
          messages: const [],
          threads: const [],
          isTwinActive: true,
          onSendText: (_) {},
          onVoiceRecorded: (_) {},
          onMenuAction: (a) => selectedAction = a,
        ),
      ),
    );

    await tester.tap(find.byTooltip('Меню чата'));
    await tester.pumpAndSettle();
    expect(find.text('Выключить цифрового двойника'), findsOneWidget);
    expect(find.text('Включить цифрового двойника'), findsNothing);
  });

  testWidgets('ChatInputBar retains focus on TextField after Enter submit', (tester) async {
    final sent = <String>[];

    await tester.pumpWidget(
      MaterialApp(
        theme: AppTheme.buildTheme(variant: AppThemeVariant.light),
        home: Scaffold(
          body: ChatInputBar(
            onSendText: sent.add,
            onVoiceRecorded: (_) {},
          ),
        ),
      ),
    );

    expect(find.byIcon(Icons.attach_file_rounded), findsNothing);

    final fieldFinder = find.byType(TextField);
    await tester.tap(fieldFinder);
    await tester.enterText(fieldFinder, 'Привет!');
    await tester.testTextInput.receiveAction(TextInputAction.send);
    await tester.pump();

    expect(sent, ['Привет!']);
    final textField = tester.widget<TextField>(fieldFinder);
    expect(textField.controller?.text, isEmpty);
    expect(textField.focusNode?.hasFocus, isTrue);
  });

  test('ChatMessagesNotifier inserts optimistic sending message before RPC completes', () async {
    final completer = Completer<MessageDto>();
    final api = _DelayedSendMockApi(completer);
    final container = ProviderContainer(
      overrides: [rustLibApiProvider.overrideWithValue(api)],
    );
    addTearDown(container.dispose);

    final query = ChatMessagesQuery(chatId: api.sprintChatId);
    final initial = await container.read(chatMessagesProvider(query).future);
    final sendFuture = container
        .read(chatMessagesProvider(query).notifier)
        .sendText(text: 'Мгновенное сообщение');

    final optimisticList = container.read(chatMessagesProvider(query)).asData!.value;
    expect(optimisticList.length, initial.length + 1);
    expect(optimisticList.last.text, 'Мгновенное сообщение');
    expect(optimisticList.last.deliveryStatus, DeliveryStatus.sending);

    final confirmed = MessageDto(
      id: UuidValue.fromString(const Uuid().v4()),
      chatId: api.sprintChatId,
      senderId: api.currentUserId,
      threadId: null,
      replyToId: null,
      kind: MessageKind.text,
      text: 'Мгновенное сообщение',
      transcript: null,
      sentByTwin: false,
      deliveryStatus: DeliveryStatus.sent,
      attachment: null,
      createdAt: DateTime.now().toUtc(),
      editedAt: null,
    );
    completer.complete(confirmed);
    await sendFuture;

    final settled = container.read(chatMessagesProvider(query)).asData!.value;
    expect(settled.length, initial.length + 1);
    expect(settled.last.id, confirmed.id);
    expect(settled.last.deliveryStatus, DeliveryStatus.sent);
  });

  testWidgets('SearchScreen is submit-only and displays sender name without duplicates', (tester) async {
    final submitted = <String>[];
    var cleared = 0;

    final m1 = SearchMatchItemModel(
      id: 'c1:m1',
      title: 'Мирон',
      chatTitle: 'Амир',
      snippet: 'Встретимся в 18:00',
      timeLabel: '14:10',
    );
    final m2 = SearchMatchItemModel(
      id: 'c1:m2',
      title: 'Амир',
      chatTitle: 'Амир',
      snippet: 'Хорошо, договорились',
      timeLabel: '14:11',
    );

    await tester.pumpWidget(
      MaterialApp(
        theme: AppTheme.buildTheme(variant: AppThemeVariant.light),
        home: SearchScreen(
          hasSubmitted: true,
          matches: [m1, m2],
          onSearchSubmitted: submitted.add,
          onClear: () => cleared++,
          onSelectMatch: (_) {},
        ),
      ),
    );

    final field = find.byType(TextField);
    await tester.enterText(field, 'когда встреча');
    await tester.pump();
    expect(submitted, isEmpty);

    await tester.tap(find.byKey(const Key('search_submit_button')));
    await tester.pump();
    expect(submitted, ['когда встреча']);

    await tester.testTextInput.receiveAction(TextInputAction.search);
    await tester.pump();
    expect(submitted, ['когда встреча', 'когда встреча']);

    expect(find.text('Мирон · Амир'), findsOneWidget);
    expect(find.text('Амир'), findsOneWidget);
    expect(find.text('Амир · Амир'), findsNothing);

    await tester.tap(find.byKey(const Key('search_clear_button')));
    await tester.pump();
    expect(cleared, 1);
  });

  test('mapSearchResult and mapSearchCitation prefer senderName over chatTitle', () {
    final msg = MessageDto(
      id: UuidValue.fromString(const Uuid().v4()),
      chatId: UuidValue.fromString(const Uuid().v4()),
      senderId: UuidValue.fromString(const Uuid().v4()),
      kind: MessageKind.text,
      text: 'Докладываю по проекту',
      sentByTwin: false,
      deliveryStatus: DeliveryStatus.read,
      createdAt: DateTime(2026, 12, 19, 12, 30),
    );
    final hit = SearchResultDto(
      message: msg,
      chatTitle: 'Амир',
      senderName: 'Мирон',
      score: 0.92,
      mode: SearchQueryMode.semantic,
      snippet: 'Докладываю по проекту',
    );

    final mapped = mapSearchResult(hit);
    expect(mapped.title, 'Мирон');
    expect(mapped.chatTitle, 'Амир');

    final cit = mapSearchCitation(hit);
    expect(cit.label.startsWith('Мирон · '), isTrue);
  });

  test('formatMessagePreview formats voice messages cleanly without UUIDs', () {
    final baseVoice = MessageDto(
      id: UuidValue.fromString(const Uuid().v4()),
      chatId: UuidValue.fromString(const Uuid().v4()),
      senderId: UuidValue.fromString(const Uuid().v4()),
      kind: MessageKind.voice,
      text: null,
      transcript: null,
      sentByTwin: false,
      deliveryStatus: DeliveryStatus.sent,
      attachment: AttachmentDto(
        url: '/api/v1/attachments/raw-uuid',
        mimeType: 'audio/wav',
        fileName: '550e8400-e29b-41d4-a716-446655440000.wav',
        sizeBytes: BigInt.from(2048),
        durationMs: 4200,
      ),
      createdAt: DateTime.now().toUtc(),
    );

    expect(formatMessagePreview(baseVoice), '🎤 Голосовое сообщение');

    final withTranscript = MessageDto(
      id: baseVoice.id,
      chatId: baseVoice.chatId,
      senderId: baseVoice.senderId,
      kind: MessageKind.voice,
      transcript: 'Очень длинное голосовое сообщение о плане встречи на пятницу',
      sentByTwin: false,
      deliveryStatus: DeliveryStatus.sent,
      attachment: baseVoice.attachment,
      createdAt: baseVoice.createdAt,
    );
    expect(
      formatMessagePreview(withTranscript),
      '🎤 Очень длинное голосовое сообщение о план…',
    );
  });

  testWidgets('ChatInputBar recording timer ticks every second while recording', (tester) async {
    await tester.pumpWidget(
      MaterialApp(
        theme: AppTheme.buildTheme(variant: AppThemeVariant.light),
        home: Scaffold(
          body: ChatInputBar(
            onSendText: (_) {},
            onVoiceRecorded: (_) {},
            onStartVoiceRecording: () async => true,
            onStopVoiceRecording: (_) async {},
          ),
        ),
      ),
    );

    await tester.tap(find.byIcon(Icons.mic_none_rounded));
    await tester.pump();
    expect(find.textContaining('0:00'), findsOneWidget);

    await tester.pump(const Duration(seconds: 2));
    expect(find.textContaining('0:02'), findsOneWidget);

    await tester.tap(find.byIcon(Icons.stop_rounded));
    await tester.pump();
    expect(find.byIcon(Icons.mic_none_rounded), findsOneWidget);
  });

  testWidgets('VoiceMessagePlayer shows Transcribe button when transcript is null', (tester) async {
    var tapped = 0;

    await tester.pumpWidget(
      MaterialApp(
        theme: AppTheme.buildTheme(variant: AppThemeVariant.light),
        home: Scaffold(
          body: VoiceMessagePlayer(
            voice: const VoiceAttachmentModel(
              duration: Duration(seconds: 12),
              position: Duration.zero,
              waveform: [0.4, 0.7, 0.5],
              transcript: null,
            ),
            accentColor: Colors.blue,
            onAccentColor: Colors.white,
            secondaryColor: Colors.black87,
            onTogglePlay: () {},
            onTranscribe: () => tapped++,
          ),
        ),
      ),
    );

    expect(find.byKey(const Key('voice_transcribe_button')), findsOneWidget);
    expect(find.text('Транскрибировать'), findsOneWidget);

    await tester.tap(find.byKey(const Key('voice_transcribe_button')));
    expect(tapped, 1);

    await tester.pumpWidget(
      MaterialApp(
        theme: AppTheme.buildTheme(variant: AppThemeVariant.light),
        home: Scaffold(
          body: VoiceMessagePlayer(
            voice: const VoiceAttachmentModel(
              duration: Duration(seconds: 12),
              position: Duration.zero,
              waveform: [0.4, 0.7, 0.5],
              transcript: 'Встреча перенесена на 17:00',
            ),
            accentColor: Colors.blue,
            onAccentColor: Colors.white,
            secondaryColor: Colors.black87,
            onTogglePlay: () {},
            onTranscribe: () => tapped++,
          ),
        ),
      ),
    );

    expect(find.byKey(const Key('voice_transcribe_button')), findsNothing);
    expect(find.text('Встреча перенесена на 17:00'), findsOneWidget);
  });

  test('computeGhostSuggestion handles empty, prefix match, and local fallback', () {
    final empty = computeGhostSuggestion(
      typed: '',
      serverDraft: 'Да, буду к 18:00',
      localSuggestion: 'Да, уже выезжаю',
    );
    expect(empty, isNotNull);
    expect(empty!.fullText, 'Да, буду к 18:00');
    expect(empty.inlineSuffix, 'Да, буду к 18:00');
    expect(empty.isFromServer, isTrue);

    final prefix = computeGhostSuggestion(
      typed: 'да, б',
      serverDraft: 'Да, буду к 18:00',
      localSuggestion: 'Да, уже выезжаю',
    );
    expect(prefix, isNotNull);
    expect(prefix!.fullText, 'да, буду к 18:00');
    expect(prefix.inlineSuffix, 'уду к 18:00');
    expect(prefix.isFromServer, isTrue);

    final diverged = computeGhostSuggestion(
      typed: 'да, у',
      serverDraft: 'Да, буду к 18:00',
      localSuggestion: 'Да, уже выезжаю',
    );
    expect(diverged, isNotNull);
    expect(diverged!.fullText, 'да, уже выезжаю');
    expect(diverged.inlineSuffix, 'же выезжаю');
    expect(diverged.isFromServer, isFalse);

    final exact = computeGhostSuggestion(
      typed: 'Да, буду к 18:00',
      serverDraft: 'Да, буду к 18:00',
    );
    expect(exact, isNull);
  });

  test('classifyTwinFeedback distinguishes accepted vs edited/ignored drafts', () {
    expect(
      classifyTwinFeedback(
        serverDraft: 'Ок, скоро буду',
        sentText: '  Ок, скоро буду  ',
        wasAccepted: true,
      ),
      TwinFeedbackOutcome.accepted,
    );
    expect(
      classifyTwinFeedback(
        serverDraft: 'Ок, скоро буду',
        sentText: 'Ок, скоро буду, минут через 10',
        wasAccepted: true,
      ),
      TwinFeedbackOutcome.edited,
    );
    expect(
      classifyTwinFeedback(
        serverDraft: 'Ок, скоро буду',
        sentText: 'Извини, сегодня не смогу',
        wasAccepted: false,
      ),
      TwinFeedbackOutcome.edited,
    );
  });

  testWidgets(
    'ChatInputBar renders inline suffix, switches to Level 0 local completion, handles Esc and ✨',
    (tester) async {
      var dismissed = 0;
      String? requestedPrefix;
      final localPrefixes = <String>[];

      await tester.pumpWidget(
        MaterialApp(
          theme: AppTheme.buildTheme(variant: AppThemeVariant.light),
          home: Scaffold(
            body: ChatInputBar(
              ghostText: 'Привет, скоро буду',
              onSendText: (_) {},
              onVoiceRecorded: (_) {},
              onGhostTextDismissed: () => dismissed++,
              onRequestLocalCompletion: (prefix) async {
                localPrefixes.add(prefix);
                if (prefix.toLowerCase().startsWith('дого')) {
                  return 'Договорились, увидимся в офисе';
                }
                return null;
              },
              onRequestServerSuggestion: (prefix) async {
                requestedPrefix = prefix;
                return null;
              },
            ),
          ),
        ),
      );

      final field = find.byType(TextField);
      await tester.tap(field);
      await tester.enterText(field, 'прив');
      await tester.pump();

      // Still matches server draft -> inline ghost overlay visible, 0 local lookups
      expect(find.byKey(const Key('ghost_text_inline_overlay')), findsOneWidget);
      expect(localPrefixes, isEmpty);

      // Escape dismisses server suggestion
      await tester.sendKeyEvent(LogicalKeyboardKey.escape);
      await tester.pump();
      expect(dismissed, 1);
      expect(find.byKey(const Key('ghost_text_inline_overlay')), findsNothing);

      // Diverged text triggers debounced Level 0 local phrase completer
      await tester.enterText(field, 'дого');
      await tester.pump(const Duration(milliseconds: 100));
      expect(localPrefixes, contains('дого'));
      expect(find.byKey(const Key('ghost_text_inline_overlay')), findsOneWidget);

      // Tab accepts local completion into TextField
      await tester.sendKeyEvent(LogicalKeyboardKey.tab);
      await tester.pump();
      final textField = tester.widget<TextField>(field);
      expect(textField.controller?.text, 'договорились, увидимся в офисе');

      // On-demand ✨ button invokes callback with current text
      await tester.tap(find.byKey(const Key('twin_suggest_button')));
      await tester.pump();
      expect(requestedPrefix, 'договорились, увидимся в офисе');
    },
  );

  testWidgets(
    'DigitalTwinSettingsScreen exposes independent Ghost-Text and Offline AutoReply switches',
    (tester) async {
      bool? toggledGhost;
      bool? toggledAutoReply;

      await tester.pumpWidget(
        MaterialApp(
          theme: AppTheme.buildTheme(variant: AppThemeVariant.light),
          home: DigitalTwinSettingsScreen(
            isEnabled: true,
            ghostTextEnabled: true,
            autoReplyWhenOffline: false,
            whitelistChats: const [],
            onToggleEnabled: (_) {},
            onToggleGhostText: (v) => toggledGhost = v,
            onToggleAutoReplyWhenOffline: (v) => toggledAutoReply = v,
            onToggleChatWhitelist: (_, _) {},
          ),
        ),
      );

      final ghostSwitch = find.text('Подсказки Ghost-Text (когда вы в сети)');
      final autoReplySwitch = find.text('Автоответчик (когда вы не в сети)');
      expect(ghostSwitch, findsOneWidget);
      expect(autoReplySwitch, findsOneWidget);

      await tester.tap(autoReplySwitch);
      await tester.pump();
      expect(toggledAutoReply, isTrue);

      await tester.tap(ghostSwitch);
      await tester.pump();
      expect(toggledGhost, isFalse);
    },
  );

  test('PresenceAndTypingNotifier tracks PresenceChanged and TypingChanged events', () async {
    final mockApi = _TestMockRustLibApi();
    final container = ProviderContainer(
      overrides: [rustLibApiProvider.overrideWithValue(mockApi)],
    );
    addTearDown(() async {
      container.dispose();
      await mockApi.closeExtra();
      await mockApi.dispose();
    });

    final sub = container.listen(presenceAndTypingProvider, (_, _) {});
    addTearDown(sub.close);

    final peerId = UuidValue.fromString(uuid.v4());
    final meId = UuidValue.fromString(uuid.v4());
    final chatId = UuidValue.fromString(uuid.v4());
    final seenAt = DateTime.utc(2026, 12, 19, 15, 45);

    mockApi.extraEvents.add(
      ServerEvent.presenceChanged(
        userId: peerId,
        isOnline: true,
        lastSeenAt: null,
      ),
    );
    mockApi.extraEvents.add(
      ServerEvent.typingChanged(
        chatId: chatId,
        userId: peerId,
        isTyping: true,
      ),
    );
    await Future<void>.delayed(const Duration(milliseconds: 20));

    var state = container.read(presenceAndTypingProvider);
    expect(state.presenceForUser(peerId)?.isOnline, isTrue);
    expect(state.isAnyoneTyping(chatId, excludeUserId: meId), isTrue);
    expect(state.isAnyoneTyping(chatId, excludeUserId: peerId), isFalse);

    mockApi.extraEvents.add(
      ServerEvent.presenceChanged(
        userId: peerId,
        isOnline: false,
        lastSeenAt: seenAt,
      ),
    );
    mockApi.extraEvents.add(
      ServerEvent.typingChanged(
        chatId: chatId,
        userId: peerId,
        isTyping: false,
      ),
    );
    await Future<void>.delayed(const Duration(milliseconds: 20));

    state = container.read(presenceAndTypingProvider);
    expect(state.presenceForUser(peerId)?.isOnline, isFalse);
    expect(state.presenceForUser(peerId)?.lastSeenAt, seenAt);
    expect(state.isAnyoneTyping(chatId, excludeUserId: meId), isFalse);
  });

  testWidgets('ContactsTab sorts alphabetically, filters by @username, and shows presence', (tester) async {
    ContactItemModel? tapped;
    const contacts = [
      ContactItemModel(
        id: 'u-2',
        displayName: 'Мирон',
        username: '@miron_dev',
        statusText: 'был(а) в 14:20',
        isOnline: false,
      ),
      ContactItemModel(
        id: 'u-1',
        displayName: 'Алина',
        username: '@alina_pm',
        statusText: 'в сети',
        isOnline: true,
      ),
    ];

    await tester.pumpWidget(
      MaterialApp(
        theme: AppTheme.buildTheme(variant: AppThemeVariant.light),
        home: ContactsTab(
          contacts: contacts,
          onContactTap: (c) => tapped = c,
        ),
      ),
    );

    // Alphabetical order: Алина appears before Мирон
    final alinaDy = tester.getTopLeft(find.text('Алина')).dy;
    final mironDy = tester.getTopLeft(find.text('Мирон')).dy;
    expect(alinaDy, lessThan(mironDy));
    expect(find.text('в сети'), findsOneWidget);
    expect(find.text('был(а) в 14:20'), findsOneWidget);

    // Filter by @username
    await tester.enterText(find.byType(TextField), 'miron_dev');
    await tester.pump();
    expect(find.text('Мирон'), findsOneWidget);
    expect(find.text('Алина'), findsNothing);

    await tester.tap(find.text('Мирон'));
    expect(tapped?.id, 'u-2');
  });

  testWidgets('VoiceMessagePlayer cycles 1x/1.5x/2x speed and collapses long transcripts', (tester) async {
    final longTranscript = List.filled(18, 'Длинная расшифровка голосового').join(' ');

    await tester.pumpWidget(
      MaterialApp(
        theme: AppTheme.buildTheme(variant: AppThemeVariant.light),
        home: Scaffold(
          body: VoiceMessagePlayer(
            voice: VoiceAttachmentModel(
              duration: const Duration(seconds: 25),
              position: Duration.zero,
              waveform: const [0.3, 0.7, 0.5, 0.9],
              transcript: longTranscript,
            ),
            accentColor: Colors.blue,
            onAccentColor: Colors.white,
            secondaryColor: Colors.black87,
            onTogglePlay: () {},
          ),
        ),
      ),
    );

    expect(find.text('1x'), findsOneWidget);
    await tester.tap(find.byKey(const Key('voice_speed_button')));
    await tester.pump();
    expect(find.text('1.5x'), findsOneWidget);

    await tester.tap(find.byKey(const Key('voice_speed_button')));
    await tester.pump();
    expect(find.text('2x'), findsOneWidget);

    await tester.tap(find.byKey(const Key('voice_speed_button')));
    await tester.pump();
    expect(find.text('1x'), findsOneWidget);

    expect(find.text('Показать полностью'), findsOneWidget);
    await tester.tap(find.byKey(const Key('voice_transcript_toggle')));
    await tester.pump();
    expect(find.text('Свернуть'), findsOneWidget);
  });

  testWidgets('ChatScreen supports context menu reply/edit/pin/unlink and multi-select', (tester) async {
    String? repliedText;
    String? repliedToId;
    String? editedId;
    String? editedText;
    String? pinnedId;
    String? unlinkedId;

    const msg = ChatMessageItemModel(
      id: 'm-1',
      isOutgoing: true,
      timeLabel: '15:00',
      text: 'Сдаём презентацию в пятницу',
      threadId: 't-1',
      threadTitle: 'Презентация',
      threadColorIdx: 1,
    );

    await tester.pumpWidget(
      MaterialApp(
        theme: AppTheme.buildTheme(variant: AppThemeVariant.light),
        home: ChatScreen(
          chatTitle: 'Алиса',
          messages: const [msg],
          threads: const [],
          onSendText: (_) {},
          onSendTextWithReply: (text, replyId) {
            repliedText = text;
            repliedToId = replyId;
          },
          onEditMessage: (id, text) {
            editedId = id;
            editedText = text;
          },
          onPinMessageToMemory: (id, _) => pinnedId = id,
          onClearMessageThread: (id) => unlinkedId = id,
          onVoiceRecorded: (_) {},
        ),
      ),
    );

    // Long-press -> Reply flow
    await tester.longPress(find.text('Сдаём презентацию в пятницу'));
    await tester.pumpAndSettle();
    expect(find.text('Ответить'), findsOneWidget);
    expect(find.text('Редактировать'), findsOneWidget);
    expect(find.text('Сохранить в Память чата'), findsOneWidget);
    expect(find.text('Убрать тег темы'), findsOneWidget);

    await tester.tap(find.text('Ответить'));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('reply_preview_banner')), findsOneWidget);

    await tester.enterText(find.byType(TextField), 'Отлично, успеем!');
    await tester.testTextInput.receiveAction(TextInputAction.send);
    await tester.pump();
    expect(repliedText, 'Отлично, успеем!');
    expect(repliedToId, 'm-1');

    // Long-press -> Edit flow
    await tester.longPress(find.text('Сдаём презентацию в пятницу'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Редактировать'));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('editing_banner')), findsOneWidget);

    await tester.enterText(find.byType(TextField), 'Сдаём презентацию в субботу');
    await tester.testTextInput.receiveAction(TextInputAction.send);
    await tester.pump();
    expect(editedId, 'm-1');
    expect(editedText, 'Сдаём презентацию в субботу');

    // Long-press -> Pin memory & Clear thread
    await tester.longPress(find.text('Сдаём презентацию в пятницу'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Сохранить в Память чата'));
    await tester.pumpAndSettle();
    expect(pinnedId, 'm-1');

    await tester.longPress(find.text('Сдаём презентацию в пятницу'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Убрать тег темы'));
    await tester.pumpAndSettle();
    expect(unlinkedId, 'm-1');

    // Long-press -> Multi-select contextual AppBar
    await tester.longPress(find.text('Сдаём презентацию в пятницу'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Выделить'));
    await tester.pumpAndSettle();
    expect(find.text('Выбрано: 1'), findsOneWidget);
    await tester.tap(find.byKey(const Key('message_selection_cancel')));
    await tester.pump();
    expect(find.text('Выбрано: 1'), findsNothing);
  });

  test('matchContextWhisper matches meaningful words locally with zero API calls', () {
    final chatId = UuidValue.fromString(uuid.v4());
    final m1 = MemoryItemDto(
      id: UuidValue.fromString(uuid.v4()),
      chatId: chatId,
      kind: MemoryKind.deadline,
      content: 'Презентация проекта в пятницу в 18:00',
      visibility: MemoryVisibility.chatOnly,
      isDone: false,
      createdAt: DateTime.now().toUtc(),
    );
    final m2 = MemoryItemDto(
      id: UuidValue.fromString(uuid.v4()),
      chatId: chatId,
      kind: MemoryKind.fact,
      content: 'Встречаемся в кофейне на Чуйской',
      visibility: MemoryVisibility.chatOnly,
      isDone: false,
      createdAt: DateTime.now().toUtc(),
    );

    // Russian inflection overlap ("презентацию" <-> "презентация")
    final hit = matchContextWhisper(
      latestIncomingText: 'Когда мы сдаем презентацию?',
      memories: [m1, m2],
    );
    expect(hit?.id, m1.id);

    // Dismissed memory is skipped
    final afterDismiss = matchContextWhisper(
      latestIncomingText: 'Когда мы сдаем презентацию?',
      memories: [m1, m2],
      dismissedMemoryIds: {m1.id.uuid},
    );
    expect(afterDismiss, isNull);

    // Pure stop words / short words do not falsely match
    final stopOnly = matchContextWhisper(
      latestIncomingText: 'Привет, как дела, когда можно просто поговорить?',
      memories: [m1, m2],
    );
    expect(stopOnly, isNull);
  });

  testWidgets('ChatScreen renders TwinNeedsOwner banner, Context Whisper pill, and Catch-Up card', (tester) async {
    var catchupDismissed = 0;
    var whisperDismissed = 0;

    await tester.pumpWidget(
      MaterialApp(
        theme: AppTheme.buildTheme(variant: AppThemeVariant.light),
        home: ChatScreen(
          chatTitle: 'Алиса',
          messages: const [],
          threads: const [],
          onSendText: (_) {},
          onVoiceRecorded: (_) {},
          twinNeedsOwnerReason: 'Собеседник спросил название кафе',
          onDismissNeedsOwner: () {},
          contextWhisperText: 'Презентация в пятницу в 18:00',
          onDismissContextWhisper: () => whisperDismissed++,
          catchupBullets: const [
            'Перенесли встречу на пятницу.',
            'Нужно проверить слайды.',
          ],
          onDismissCatchup: () => catchupDismissed++,
        ),
      ),
    );

    expect(find.byKey(const Key('twin_needs_owner_banner')), findsOneWidget);
    expect(find.textContaining('Двойник передал вам вопрос:'), findsOneWidget);
    expect(find.byKey(const Key('context_whisper_pill')), findsOneWidget);
    expect(find.textContaining('💡 Память: Презентация в пятницу'), findsOneWidget);
    expect(find.byKey(const Key('chat_catchup_card')), findsOneWidget);
    expect(find.text('• Перенесли встречу на пятницу.'), findsOneWidget);

    await tester.tap(find.byKey(const Key('context_whisper_dismiss')));
    await tester.tap(find.byKey(const Key('chat_catchup_dismiss')));
    expect(whisperDismissed, 1);
    expect(catchupDismissed, 1);
  });

  test('normalizeBirthdayToIso and formatUserError handle formats cleanly', () {
    expect(normalizeBirthdayToIso('05.08.2007'), '2007-08-05');
    expect(normalizeBirthdayToIso('2007.08.05'), '2007-08-05');
    expect(normalizeBirthdayToIso('2007-08-05'), '2007-08-05');
    expect(normalizeBirthdayToIso('31.02.2007'), isNull);
    expect(formatBirthdayForDisplay('2007-08-05'), '05.08.2007');

    final birthdayErr = formatUserError(
      const ContextaError.validation('birthday must be formatted as YYYY-MM-DD'),
    );
    expect(birthdayErr, contains('ДД.ММ.ГГГГ'));
    expect(birthdayErr, isNot(contains('field0')));

    final rawStringErr = formatUserError(
      'ContextaError.validation(field0: username is already taken)',
    );
    expect(rawStringErr, contains('занят'));
    expect(rawStringErr, isNot(contains('ContextaError')));
  });

  test('formatInlineOverlaySpans preserves boundary spaces without gluing words', () {
    final res1 = formatInlineOverlaySpans('What will', ' you do?');
    expect(res1.typedOverlay, 'What\u00A0will');
    expect(res1.suffixOverlay, '\u00A0you do?');

    final res2 = formatInlineOverlaySpans('I wanna try ', 'BBC?');
    expect(res2.typedOverlay, 'I\u00A0wanna\u00A0try\u00A0');
    expect(res2.suffixOverlay, 'BBC?');
  });

  test('VoiceTranscriptionNotifier handles TranscriptionFailed and MessageUpdated', () async {
    final mockApi = _TestMockRustLibApi();
    final container = ProviderContainer(
      overrides: [rustLibApiProvider.overrideWithValue(mockApi)],
    );
    addTearDown(() async {
      await mockApi.extraEvents.close();
      container.dispose();
    });

    final chatId = UuidValue.fromString('00000000-0000-0000-0000-000000000101');
    final msgId = UuidValue.fromString('00000000-0000-0000-0000-000000000999');

    // Keep provider and event stream alive in Riverpod 3.
    final sub = container.listen(voiceTranscriptionProvider, (_, _) {});
    addTearDown(sub.close);
    await Future<void>.delayed(const Duration(milliseconds: 20));

    container.read(voiceTranscriptionProvider.notifier).startTracking(msgId.uuid);
    expect(
      container.read(voiceTranscriptionProvider).inProgressIds,
      contains(msgId.uuid),
    );

    mockApi.extraEvents.add(
      ServerEvent.transcriptionFailed(
        chatId: chatId,
        messageId: msgId,
        reason: 'unsupported audio format',
      ),
    );
    await Future<void>.delayed(const Duration(milliseconds: 20));

    final failedState = container.read(voiceTranscriptionProvider);
    expect(failedState.inProgressIds, isNot(contains(msgId.uuid)));
    expect(failedState.errorByMessageId[msgId.uuid], isNotNull);

    // Retry and receive transcript via MessageUpdated.
    container.read(voiceTranscriptionProvider.notifier).startTracking(msgId.uuid);
    mockApi.extraEvents.add(
      ServerEvent.messageUpdated(
        message: MessageDto(
          id: msgId,
          chatId: chatId,
          senderId: UuidValue.fromString('00000000-0000-0000-0000-000000000001'),
          kind: MessageKind.voice,
          transcript: 'Привет, это тест',
          sentByTwin: false,
          deliveryStatus: DeliveryStatus.sent,
          createdAt: DateTime.now().toUtc(),
        ),
      ),
    );
    await Future<void>.delayed(const Duration(milliseconds: 20));

    final resolvedState = container.read(voiceTranscriptionProvider);
    expect(resolvedState.inProgressIds, isNot(contains(msgId.uuid)));
    expect(resolvedState.errorByMessageId[msgId.uuid], isNull);
  });

  test('latestTimestamp picks newest UTC timestamp and logout resets providers', () async {
    final older = DateTime.utc(2026, 4, 1, 10, 0);
    final newer = DateTime.utc(2026, 4, 1, 14, 30);
    expect(latestTimestamp([null, older, newer]), newer);

    final mockApi = _TestMockRustLibApi();
    final container = ProviderContainer(
      overrides: [rustLibApiProvider.overrideWithValue(mockApi)],
    );
    addTearDown(() async {
      await mockApi.extraEvents.close();
      container.dispose();
    });

    final chatId = UuidValue.fromString('00000000-0000-0000-0000-000000000101');
    final peerId = UuidValue.fromString('00000000-0000-0000-0000-000000000002');
    final presenceSub = container.listen(presenceAndTypingProvider, (_, _) {});
    final twinSub = container.listen(twinAndFraudProvider, (_, _) {});
    addTearDown(presenceSub.close);
    addTearDown(twinSub.close);
    await Future<void>.delayed(const Duration(milliseconds: 20));

    container.read(twinAndFraudProvider.notifier).setDraft(chatId, 'Черновик');

    mockApi.extraEvents.add(
      ServerEvent.presenceChanged(
        userId: peerId,
        isOnline: true,
        lastSeenAt: newer,
      ),
    );
    await Future<void>.delayed(const Duration(milliseconds: 20));

    expect(
      container.read(presenceAndTypingProvider).presenceForUser(peerId)?.isOnline,
      isTrue,
    );
    expect(
      container.read(twinAndFraudProvider).draftForChat(chatId),
      'Черновик',
    );

    container.read(authControllerProvider.notifier).logout();

    expect(container.read(authControllerProvider).isAuthenticated, isFalse);
    expect(
      container.read(presenceAndTypingProvider).presenceByUserId,
      isEmpty,
    );
    expect(container.read(twinAndFraudProvider).draftByChat, isEmpty);
  });

  testWidgets(
      'ChatProfileScreen renders dedicated Голосовые tab separately from Файлы',
      (tester) async {
    VoiceEntryModel? playedVoice;

    await tester.pumpWidget(
      MaterialApp(
        theme: AppTheme.buildTheme(variant: AppThemeVariant.light),
        home: ChatProfileScreen(
          title: 'Ангелина',
          voices: const [
            VoiceEntryModel(
              messageId: 'voice-msg-1',
              senderName: 'Ангелина',
              dateLabel: '20.12.2026 14:05',
              url: '/api/v1/attachments/voice-1',
              mimeType: 'audio/wav',
              voice: VoiceAttachmentModel(
                duration: Duration(seconds: 7),
                position: Duration.zero,
                waveform: [0.3, 0.7, 0.5, 0.9],
                transcript: 'Привет, созвонимся вечером',
              ),
            ),
          ],
          files: const [
            FileEntryModel(
              id: 'file-1',
              fileName: 'quarterly_report.pdf',
              sizeLabel: '128.0 КБ',
            ),
          ],
          onTogglePlayVoice: (v) => playedVoice = v,
        ),
      ),
    );

    // Both chips exist and are cleanly separated.
    expect(find.text('Голосовые'), findsOneWidget);
    expect(find.text('Файлы'), findsOneWidget);

    // Default active tab is Голосовые (first non-empty tab): renders playable VoiceMessagePlayer,
    // sender/date, transcript, and NOT the PDF file.
    expect(find.byType(VoiceMessagePlayer), findsOneWidget);
    expect(find.textContaining('Ангелина · 20.12.2026 14:05'), findsOneWidget);
    expect(find.textContaining('Привет, созвонимся вечером'), findsOneWidget);
    expect(find.text('quarterly_report.pdf'), findsNothing);

    await tester.tap(find.byIcon(Icons.play_arrow_rounded));
    await tester.pump();
    expect(playedVoice?.messageId, 'voice-msg-1');

    // Switch to Файлы tab: shows ONLY the PDF file and NO voice player.
    await tester.tap(find.text('Файлы'));
    await tester.pumpAndSettle();
    expect(find.text('quarterly_report.pdf'), findsOneWidget);
    expect(find.byType(VoiceMessagePlayer), findsNothing);
  });

  test('logout and account switch reset chats/contacts without CircularDependencyError', () async {
    final mockApi = _TestMockRustLibApi();
    final container = ProviderContainer(
      overrides: [rustLibApiProvider.overrideWithValue(mockApi)],
    );
    addTearDown(() async {
      await mockApi.extraEvents.close();
      container.dispose();
    });

    // Actively listen to all account-scoped providers simultaneously (the exact topology
    // that previously triggered Riverpod CircularDependencyError during logout).
    final chatsSub = container.listen(chatsProvider, (_, _) {});
    final contactsSub = container.listen(contactsProvider, (_, _) {});
    final presenceSub = container.listen(presenceAndTypingProvider, (_, _) {});
    final twinSub = container.listen(twinAndFraudProvider, (_, _) {});
    final settingsSub = container.listen(twinSettingsProvider, (_, _) {});
    final eventsSub = container.listen(serverEventsStreamProvider, (_, _) {});
    addTearDown(() {
      chatsSub.close();
      contactsSub.close();
      presenceSub.close();
      twinSub.close();
      settingsSub.close();
      eventsSub.close();
    });

    final initialChats = await container.read(chatsProvider.future);
    final initialContacts = await container.read(contactsProvider.future);
    expect(initialChats, isNotEmpty);
    expect(initialContacts, isNotEmpty);

    // Logout must NOT throw CircularDependencyError and must reset chats/contacts/presence cleanly.
    expect(
      () => container.read(authControllerProvider.notifier).logout(),
      returnsNormally,
    );
    expect(container.read(authControllerProvider).isAuthenticated, isFalse);
    expect(container.read(authControllerProvider).error, isNull);

    final afterLogoutChats = await container.read(chatsProvider.future);
    final afterLogoutContacts = await container.read(contactsProvider.future);
    expect(afterLogoutChats, isEmpty);
    expect(afterLogoutContacts, isEmpty);

    // Logging back in reloads chats cleanly for the new session.
    final authRes = await container
        .read(authControllerProvider.notifier)
        .verifyOtp(phone: '+996700000001', code: '123456');
    expect(authRes, isNotNull);
    expect(container.read(authControllerProvider).isAuthenticated, isTrue);

    final reloadedChats = await container.read(chatsProvider.future);
    expect(reloadedChats, isNotEmpty);
  });

  test('TwinAndFraudNotifier hydrates persisted fraud alerts on chat open and dismisses them', () async {
    final mockApi = _TestMockRustLibApi();
    final persistedAlert = FraudAlertDto(
      id: UuidValue.fromString(uuid.v4()),
      chatId: mockApi.supportChatId,
      messageId: UuidValue.fromString(uuid.v4()),
      severity: FraudSeverity.critical,
      category: 'otp_theft',
      reason: 'Неизвестный отправитель просит продиктовать SMS-код подтверждения',
      confidence: 0.96,
      isDismissed: false,
      createdAt: DateTime.now(),
    );
    mockApi.seedPersistedFraudAlert(persistedAlert);

    final container = ProviderContainer(
      overrides: [rustLibApiProvider.overrideWithValue(mockApi)],
    );
    addTearDown(() async {
      await mockApi.extraEvents.close();
      container.dispose();
    });

    final sub = container.listen(twinAndFraudProvider, (_, _) {});
    addTearDown(sub.close);

    // Load persisted alerts for the seeded phishing chat (simulating opening the chat).
    await container
        .read(twinAndFraudProvider.notifier)
        .loadAlertsForChat(mockApi.supportChatId);

    final loaded = container
        .read(twinAndFraudProvider)
        .alertForChat(mockApi.supportChatId);
    expect(loaded, isNotNull);
    expect(loaded!.id, persistedAlert.id);
    expect(loaded.severity, FraudSeverity.critical);
    expect(loaded.reason, contains('SMS-код'));

    // Dismiss removes the alert from active state and persists dismissal in mock backend.
    await container
        .read(twinAndFraudProvider.notifier)
        .dismissAlert(persistedAlert.id);
    expect(
      container.read(twinAndFraudProvider).alertForChat(mockApi.supportChatId),
      isNull,
    );

    // Reloading after dismiss stays empty.
    await container
        .read(twinAndFraudProvider.notifier)
        .loadAlertsForChat(mockApi.supportChatId);
    expect(
      container.read(twinAndFraudProvider).alertForChat(mockApi.supportChatId),
      isNull,
    );
  });

  testWidgets('ChatScreen replaces composer with blocked-user bar and unblock button when isBlocked is true', (tester) async {
    var unblocked = false;
    await tester.pumpWidget(
      MaterialApp(
        theme: AppTheme.buildTheme(variant: AppThemeVariant.light),
        home: ChatScreen(
          chatTitle: 'Bank Security',
          initials: 'BS',
          messages: const [],
          threads: const [],
          isBlocked: true,
          onUnblockUser: () => unblocked = true,
          onSendText: (_) {},
          onVoiceRecorded: (_) {},
        ),
      ),
    );

    expect(find.byKey(const Key('blocked_user_bar')), findsOneWidget);
    expect(find.byType(ChatInputBar), findsNothing);
    await tester.tap(find.byKey(const Key('unblock_user_button')));
    await tester.pump();
    expect(unblocked, isTrue);
  });

  testWidgets('ChatProfileScreen shows visibility badges and delete button on memory rows', (tester) async {
    String? deletedId;
    await tester.pumpWidget(
      MaterialApp(
        theme: AppTheme.buildTheme(variant: AppThemeVariant.light),
        home: ChatProfileScreen(
          title: 'Amir',
          initials: 'AM',
          memories: const [
            MemoryEntryModel(
              id: 'mem-secret',
              kind: MemoryEntryKind.fact,
              title: 'Card PIN is 8492',
              visibility: MemoryEntryVisibility.secret,
            ),
            MemoryEntryModel(
              id: 'mem-share',
              kind: MemoryEntryKind.task,
              title: 'AI defense on Monday 13:00',
              visibility: MemoryEntryVisibility.shareable,
            ),
            MemoryEntryModel(
              id: 'mem-chat',
              kind: MemoryEntryKind.decision,
              title: 'Meet at 12:20 near main hall',
              visibility: MemoryEntryVisibility.chatOnly,
            ),
          ],
          onDeleteMemory: (id) => deletedId = id,
        ),
      ),
    );

    expect(find.text('🔒 Secret'), findsOneWidget);
    expect(find.text('🌐 Shareable'), findsOneWidget);
    expect(find.text('💬 Chat only'), findsOneWidget);

    await tester.tap(find.byKey(const Key('delete_memory_mem-secret')));
    await tester.pump();
    expect(deletedId, 'mem-secret');
  });

  testWidgets('ChatProfileScreen shows group Участники (N) tab and opens direct chat on member tap', (tester) async {
    GroupMemberEntryModel? tappedMember;
    await tester.pumpWidget(
      MaterialApp(
        theme: AppTheme.buildTheme(variant: AppThemeVariant.light),
        home: ChatProfileScreen(
          title: 'Contexta Team',
          initials: 'CT',
          subtitle: '3 участн.',
          members: const [
            GroupMemberEntryModel(
              userId: 'u-1',
              displayName: 'Amir',
              username: 'amir',
              role: 'owner',
              isOnline: true,
            ),
            GroupMemberEntryModel(
              userId: 'u-2',
              displayName: 'Angelina',
              username: 'angelina',
              role: 'member',
              isOnline: false,
              statusLabel: 'был(а) в 12:15',
            ),
          ],
          onTapMember: (m) => tappedMember = m,
        ),
      ),
    );

    expect(find.text('Участники (2)'), findsOneWidget);
    expect(find.text('Amir'), findsOneWidget);
    expect(find.text('Angelina'), findsOneWidget);
    expect(find.text('создатель'), findsOneWidget);

    await tester.tap(find.byKey(const Key('group_member_u-2')));
    await tester.pump();
    expect(tappedMember?.userId, 'u-2');
  });

  test('LocalNotificationsBridge emits alerts for TwinNeedsOwner, FraudAlertRaised, and inactive-chat messages', () async {
    final mockApi = _TestMockRustLibApi();
    final container = ProviderContainer(
      overrides: [rustLibApiProvider.overrideWithValue(mockApi)],
    );
    addTearDown(() async {
      await mockApi.extraEvents.close();
      container.dispose();
    });

    final received = <PushNotificationPayload>[];
    final pushSub = container
        .read(pushNotificationsServiceProvider)
        .incomingNotifications
        .listen(received.add);
    final bridgeSub = container.listen(localNotificationsBridgeProvider, (_, _) {});
    final chatsSub = container.listen(chatsProvider, (_, _) {});
    addTearDown(() async {
      await pushSub.cancel();
      bridgeSub.close();
      chatsSub.close();
    });

    await container.read(chatsProvider.future);

    // 1. TwinNeedsOwner emits handoff notification
    mockApi.extraEvents.add(
      ServerEvent.twinNeedsOwner(
        chatId: mockApi.sprintChatId,
        messageId: UuidValue.fromString(uuid.v4()),
        reason: 'Peer asked how the dog bite happened',
      ),
    );
    await Future<void>.delayed(const Duration(milliseconds: 20));
    expect(
      received.any((n) =>
          n.title.startsWith('Digital Twin needs your reply') &&
          n.body == 'Peer asked how the dog bite happened'),
      isTrue,
    );

    // 2. FraudAlertRaised emits security warning notification
    mockApi.extraEvents.add(
      ServerEvent.fraudAlertRaised(
        alert: FraudAlertDto(
          id: UuidValue.fromString(uuid.v4()),
          chatId: mockApi.supportChatId,
          messageId: null,
          severity: FraudSeverity.critical,
          category: 'malware',
          reason: 'Do not install unknown APK files',
          confidence: 0.96,
          isDismissed: false,
          createdAt: DateTime.now(),
        ),
      ),
    );
    await Future<void>.delayed(const Duration(milliseconds: 20));
    expect(
      received.any((n) =>
          n.title.startsWith('⚠️ Security Warning') &&
          n.body == 'Do not install unknown APK files'),
      isTrue,
    );

    // 3. Incoming message suppresses notification when that chat is open in foreground,
    //    and fires when another chat is open (or app is backgrounded).
    container
        .read(activeOpenChatIdProvider.notifier)
        .setOpenChat(mockApi.sprintChatId);
    final beforeCount = received.length;
    final peerId = UuidValue.fromString(uuid.v4());
    mockApi.extraEvents.add(
      ServerEvent.messageReceived(
        message: MessageDto(
          id: UuidValue.fromString(uuid.v4()),
          chatId: mockApi.sprintChatId,
          senderId: peerId,
          threadId: null,
          replyToId: null,
          kind: MessageKind.text,
          text: 'Silent while open',
          transcript: null,
          sentByTwin: false,
          deliveryStatus: DeliveryStatus.sent,
          attachment: null,
          createdAt: DateTime.now(),
          editedAt: null,
        ),
      ),
    );
    await Future<void>.delayed(const Duration(milliseconds: 20));
    expect(received.length, beforeCount);

    // Backgrounding the app triggers notification even for the active chat.
    container.read(appResumedProvider.notifier).setResumed(false);
    mockApi.extraEvents.add(
      ServerEvent.messageReceived(
        message: MessageDto(
          id: UuidValue.fromString(uuid.v4()),
          chatId: mockApi.sprintChatId,
          senderId: peerId,
          threadId: null,
          replyToId: null,
          kind: MessageKind.text,
          text: 'Ping while backgrounded',
          transcript: null,
          sentByTwin: false,
          deliveryStatus: DeliveryStatus.sent,
          attachment: null,
          createdAt: DateTime.now(),
          editedAt: null,
        ),
      ),
    );
    await Future<void>.delayed(const Duration(milliseconds: 20));
    expect(
      received.any((n) => n.body == 'Ping while backgrounded'),
      isTrue,
    );
  });
}

class _DelayedSendMockApi extends MockRustLibApi {
  _DelayedSendMockApi(this._completer);
  final Completer<MessageDto> _completer;

  @override
  Future<MessageDto> crateApiMessagesSendMessage({
    required UuidValue chatId,
    required String text,
    UuidValue? replyToId,
    UuidValue? threadId,
  }) =>
      _completer.future;
}
