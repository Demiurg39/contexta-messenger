import 'dart:async';
import 'dart:typed_data';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:uuid/uuid.dart';

import '../src/rust/api/events.dart';
import '../src/rust/frb_generated.dart';
import '../src/rust/third_party/contexta_common/models.dart';

class MockRustLibApi implements RustLibApi {
  static const _uuid = Uuid();

  final UuidValue currentUserId = UuidValue.fromString(_uuid.v4());
  final UuidValue supportChatId = UuidValue.fromString(_uuid.v4());
  final UuidValue sprintChatId = UuidValue.fromString(_uuid.v4());
  final UuidValue threadReleaseId = UuidValue.fromString(_uuid.v4());

  final StreamController<ServerEvent> _eventsController =
      StreamController<ServerEvent>.broadcast();

  final List<FraudAlertDto> _fraudAlerts = [];
  final Set<UuidValue> _blockedUserIds = {};
  late final List<ContactDto> _contacts = [
    ContactDto(
      contactUserId: UuidValue.fromString(_uuid.v4()),
      nickname: null,
      isBlocked: false,
      profile: UserProfile(
        id: UuidValue.fromString(_uuid.v4()),
        phone: '+996555000222',
        firstName: 'Алина',
        lastName: 'Садыкова',
        displayName: 'Алина Садыкова',
        username: 'alina_pm',
        bio: 'Product Manager',
        birthday: null,
        avatarUrl: null,
        gender: UserGender.female,
        isProfileComplete: true,
        isOnline: true,
        lastSeenAt: DateTime.now(),
      ),
    ),
    ContactDto(
      contactUserId: UuidValue.fromString(_uuid.v4()),
      nickname: null,
      isBlocked: false,
      profile: UserProfile(
        id: UuidValue.fromString(_uuid.v4()),
        phone: '+996555000333',
        firstName: 'Мирон',
        lastName: null,
        displayName: 'Мирон',
        username: 'miron_dev',
        bio: 'Rust & Systems',
        birthday: null,
        avatarUrl: null,
        gender: UserGender.male,
        isProfileComplete: true,
        isOnline: false,
        lastSeenAt: DateTime.now().subtract(const Duration(minutes: 18)),
      ),
    ),
  ];

  late UserProfile _me = UserProfile(
    id: currentUserId,
    phone: '+996555000111',
    firstName: 'Данияр',
    lastName: 'Тест',
    displayName: 'Данияр',
    username: 'daniyar_dev',
    bio: 'Flutter & Backend',
    birthday: '2006-08-08',
    avatarUrl: null,
    gender: UserGender.male,
    isProfileComplete: true,
    isOnline: true,
    lastSeenAt: DateTime.now(),
  );

  late TwinSettingsDto _twinSettings = TwinSettingsDto(
    enabled: true,
    mode: TwinMode.suggest,
    ghostTextEnabled: true,
    autoReplyWhenOffline: false,
    personaPrompt: 'Отвечай кратко и по делу.',
    activeFrom: '22:00',
    activeUntil: '08:00',
    autoReplyDelaySecs: 15,
    updatedAt: DateTime.now(),
  );

  late final List<ChatSummary> _chats = [
    ChatSummary(
      id: sprintChatId,
      kind: ChatKind.group,
      title: 'Команда релиза',
      avatarUrl: null,
      lastMessagePreview: 'Голосовое: проверили сборку на Linux',
      lastMessageAt: DateTime.now().subtract(const Duration(minutes: 5)),
      unreadCount: 2,
      twinEnabled: true,
      isMuted: false,
      isArchived: false,
      isOnline: false,
      lastSeenAt: null,
      needsOwnerReason: null,
      needsOwnerMessageId: null,
      isBlocked: false,
    ),
    ChatSummary(
      id: supportChatId,
      kind: ChatKind.direct,
      title: 'Антифрод / Проверка',
      avatarUrl: null,
      lastMessagePreview: 'Переведите код из SMS для подтверждения',
      lastMessageAt: DateTime.now().subtract(const Duration(minutes: 18)),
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
  ];

  late final List<MemoryItemDto> _memories = [
    MemoryItemDto(
      id: UuidValue.fromString(_uuid.v4()),
      chatId: sprintChatId,
      sourceMessageId: null,
      kind: MemoryKind.task,
      content: 'Завершить мок-слой и подключить USE_MOCK',
      visibility: MemoryVisibility.chatOnly,
      isDone: false,
      dueAt: DateTime.now().add(const Duration(days: 1)),
      createdAt: DateTime.now().subtract(const Duration(hours: 2)),
    ),
    MemoryItemDto(
      id: UuidValue.fromString(_uuid.v4()),
      chatId: sprintChatId,
      sourceMessageId: null,
      kind: MemoryKind.decision,
      content: 'Файлы в lib/src/rust/ вручную не правим',
      visibility: MemoryVisibility.shareable,
      isDone: true,
      dueAt: null,
      createdAt: DateTime.now().subtract(const Duration(days: 1)),
    ),
  ];

  late final List<MessageDto> _messages = [
    MessageDto(
      id: UuidValue.fromString(_uuid.v4()),
      chatId: sprintChatId,
      senderId: UuidValue.fromString(_uuid.v4()),
      threadId: threadReleaseId,
      replyToId: null,
      kind: MessageKind.text,
      text: 'Обсуждаем ветку feat/flutter-logic в треде релиза.',
      transcript: null,
      sentByTwin: false,
      deliveryStatus: DeliveryStatus.read,
      attachment: null,
      createdAt: DateTime.now().subtract(const Duration(minutes: 12)),
      editedAt: null,
    ),
    MessageDto(
      id: UuidValue.fromString(_uuid.v4()),
      chatId: sprintChatId,
      senderId: UuidValue.fromString(_uuid.v4()),
      threadId: threadReleaseId,
      replyToId: null,
      kind: MessageKind.voice,
      text: null,
      transcript: 'Голосовое: проверили сборку на Linux, всё ок.',
      sentByTwin: false,
      deliveryStatus: DeliveryStatus.delivered,
      attachment: AttachmentDto(
        url: 'mock://voice/1.m4a',
        mimeType: 'audio/mp4',
        fileName: 'voice_1.m4a',
        sizeBytes: BigInt.from(48200),
        durationMs: 6400,
      ),
      createdAt: DateTime.now().subtract(const Duration(minutes: 5)),
      editedAt: null,
    ),
  ];

  List<FraudAlertDto> get activeFraudAlerts =>
      _fraudAlerts.where((a) => !a.isDismissed).toList(growable: false);

  Set<UuidValue> get blockedUserIds => Set.unmodifiable(_blockedUserIds);

  void emitGhostText({required UuidValue chatId, required String suggestedText}) {
    _eventsController.add(
      ServerEvent.twinDraftSuggested(
        chatId: chatId,
        suggestedText: suggestedText,
      ),
    );
  }

  void emitFraudAlert({required UuidValue chatId, String? messageId}) {
    final alert = FraudAlertDto(
      id: UuidValue.fromString(_uuid.v4()),
      chatId: chatId,
      messageId: messageId != null ? UuidValue.fromString(messageId) : null,
      severity: FraudSeverity.high,
      category: 'phishing',
      reason: 'Запрос кодов подтверждения или подозрительная ссылка',
      confidence: 0.94,
      isDismissed: false,
      createdAt: DateTime.now(),
    );
    _fraudAlerts.add(alert);
    _eventsController.add(ServerEvent.fraudAlertRaised(alert: alert));
  }

  Future<void> dispose() async {
    await _eventsController.close();
  }

  @override
  Future<void> crateApiSimpleInitApp() async {}

  @override
  String crateApiSimpleGreet({required String name}) => 'Mock hello, $name';

  @override
  Future<void> crateApiClientInitClient({
    required String serverUrl,
    required String dbPath,
    String? authToken,
  }) async {}

  @override
  Future<void> crateApiClientClearLocalCache() async {}

  @override
  Future<void> crateApiClientLogout() async {}

  @override
  Future<void> crateApiClientSetAuthToken({String? token}) async {}

  @override
  Future<void> crateApiAuthRequestOtp({required String phone}) async {}

  @override
  Future<AuthResultDto> crateApiAuthVerifyOtp({
    required String phone,
    required String code,
  }) async {
    return AuthResultDto(
      accessToken: 'mock_access_token',
      isNewUser: false,
      user: _me,
    );
  }

  @override
  Future<UserProfile> crateApiAuthCompleteProfile({
    required String firstName,
    String? lastName,
    String? username,
    String? bio,
    String? birthday,
    String? avatarUrl,
    UserGender? gender,
  }) async {
    _me = UserProfile(
      id: _me.id,
      phone: _me.phone,
      firstName: firstName,
      lastName: lastName,
      displayName: lastName == null || lastName.isEmpty
          ? firstName
          : '$firstName $lastName',
      username: username,
      bio: bio,
      birthday: birthday,
      avatarUrl: avatarUrl,
      gender: gender ?? _me.gender,
      isProfileComplete: true,
      isOnline: true,
      lastSeenAt: DateTime.now(),
    );
    return _me;
  }

  @override
  Future<UserProfile> crateApiAuthGetMyProfile() async => _me;

  @override
  Future<UserProfile> crateApiAuthLookupUser({required String query}) async {
    final normalized = query.trim().toLowerCase();
    if (normalized.isEmpty ||
        normalized == _me.username?.toLowerCase() ||
        normalized == _me.phone.toLowerCase()) {
      return _me;
    }
    return UserProfile(
      id: UuidValue.fromString(_uuid.v4()),
      phone: query.startsWith('+') ? query.trim() : '+996555000199',
      firstName: query,
      lastName: null,
      displayName: query,
      username: query.startsWith('@') ? query.substring(1) : query,
      bio: 'Найденный пользователь (mock)',
      birthday: null,
      avatarUrl: null,
      gender: UserGender.unspecified,
      isProfileComplete: true,
      isOnline: false,
      lastSeenAt: DateTime.now().subtract(const Duration(minutes: 10)),
    );
  }
  @override
  Future<UserProfile> crateApiAuthUpdateProfile({
    String? firstName,
    String? lastName,
    String? username,
    String? bio,
    String? birthday,
    String? avatarUrl,
    UserGender? gender,
  }) async {
    return crateApiAuthCompleteProfile(
      firstName: firstName ?? _me.firstName ?? 'Данияр',
      lastName: lastName ?? _me.lastName,
      username: username ?? _me.username,
      bio: bio ?? _me.bio,
      birthday: birthday ?? _me.birthday,
      avatarUrl: avatarUrl ?? _me.avatarUrl,
      gender: gender ?? _me.gender,
    );
  }

  @override
  Future<List<ChatSummary>> crateApiChatsGetChats() async =>
      List.unmodifiable(_chats);

  @override
  Future<ChatSummary> crateApiChatsCreateChat({
    required ChatKind kind,
    required List<UuidValue> memberIds,
    String? title,
    String? description,
  }) async {
    final chat = ChatSummary(
      id: UuidValue.fromString(_uuid.v4()),
      kind: kind,
      title: title ?? 'Новый чат',
      avatarUrl: null,
      lastMessagePreview: description,
      lastMessageAt: DateTime.now(),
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
    _chats.insert(0, chat);
    _eventsController.add(ServerEvent.chatCreated(chat: chat));
    return chat;
  }

  @override
  Future<ChatInfoDto> crateApiChatsGetChatInfo({
    required UuidValue chatId,
  }) async {
    final chat = _chats.firstWhere(
      (c) => c.id == chatId,
      orElse: () => _chats.first,
    );
    final voiceItems = _messages
        .where(
          (m) =>
              m.chatId == chat.id &&
              m.kind == MessageKind.voice &&
              m.attachment != null,
        )
        .map(
          (m) => VoiceMessageInfoDto(
            messageId: m.id,
            senderId: m.senderId,
            senderName: m.senderId == _me.id
                ? (_me.displayName ?? 'Вы')
                : chat.title,
            url: m.attachment!.url,
            mimeType: m.attachment!.mimeType,
            durationMs: m.attachment!.durationMs,
            sizeBytes: m.attachment!.sizeBytes,
            transcript: m.transcript,
            createdAt: m.createdAt,
          ),
        )
        .toList();
    final groupMembers = chat.kind == ChatKind.group
        ? <ChatMemberInfoDto>[
            ChatMemberInfoDto(
              userId: _me.id,
              displayName: _me.displayName ?? _me.firstName ?? 'Вы',
              username: _me.username,
              avatarUrl: _me.avatarUrl,
              role: 'owner',
              isOnline: true,
              lastSeenAt: DateTime.now(),
            ),
            for (final c in _contacts)
              ChatMemberInfoDto(
                userId: c.profile.id,
                displayName:
                    c.profile.displayName ?? c.profile.firstName ?? c.profile.phone,
                username: c.profile.username,
                avatarUrl: c.profile.avatarUrl,
                role: 'member',
                isOnline: c.profile.isOnline,
                lastSeenAt: c.profile.lastSeenAt,
              ),
          ]
        : const <ChatMemberInfoDto>[];
    return ChatInfoDto(
      chat: chat,
      peerProfile: chat.kind == ChatKind.direct ? _me : null,
      description: 'Мок-описание чата',
      memberCount:
          chat.kind == ChatKind.group ? groupMembers.length : 2,
      members: groupMembers,
      memories: _memories.where((m) => m.chatId == chat.id).toList(),
      media: const [],
      voices: voiceItems,
      files: const [],
      links: const [],
      sharedGroups: const [],
    );
  }

  @override
  Future<void> crateApiChatsDeleteChat({required UuidValue chatId}) async {
    _chats.removeWhere((c) => c.id == chatId);
  }

  @override
  Future<void> crateApiChatsClearChatHistory({
    required UuidValue chatId,
  }) async {
    _messages.removeWhere((m) => m.chatId == chatId);
  }

  @override
  Future<void> crateApiChatsAddContact({
    required UuidValue contactUserId,
    String? nickname,
  }) async {}

  @override
  Future<void> crateApiChatsSetTwinForChats({
    required List<UuidValue> chatIds,
    required bool enabled,
  }) async {
    final targetSet = chatIds.toSet();
    for (var i = 0; i < _chats.length; i++) {
      final item = _chats[i];
      if (targetSet.contains(item.id)) {
        _chats[i] = ChatSummary(
          id: item.id,
          kind: item.kind,
          title: item.title,
          avatarUrl: item.avatarUrl,
          lastMessagePreview: item.lastMessagePreview,
          lastMessageAt: item.lastMessageAt,
          unreadCount: item.unreadCount,
          twinEnabled: enabled,
          isMuted: item.isMuted,
          isArchived: item.isArchived,
          isOnline: item.isOnline,
          lastSeenAt: item.lastSeenAt,
          needsOwnerReason: item.needsOwnerReason,
          needsOwnerMessageId: item.needsOwnerMessageId,
          isBlocked: item.isBlocked,
        );
      }
    }
  }

  @override
  Future<List<MessageDto>> crateApiMessagesGetMessages({
    required UuidValue chatId,
    UuidValue? threadId,
    UuidValue? beforeId,
    required int limit,
  }) async {
    final filtered = _messages.where((m) {
      if (m.chatId != chatId) return false;
      if (threadId != null && m.threadId != threadId) return false;
      return true;
    }).toList();
    return filtered.take(limit).toList();
  }

  @override
  Future<MessageDto> crateApiMessagesSendMessage({
    required UuidValue chatId,
    required String text,
    UuidValue? replyToId,
    UuidValue? threadId,
  }) async {
    final msg = MessageDto(
      id: UuidValue.fromString(_uuid.v4()),
      chatId: chatId,
      senderId: currentUserId,
      threadId: threadId,
      replyToId: replyToId,
      kind: MessageKind.text,
      text: text,
      transcript: null,
      sentByTwin: false,
      deliveryStatus: DeliveryStatus.sent,
      attachment: null,
      createdAt: DateTime.now(),
      editedAt: null,
    );
    _messages.add(msg);
    _eventsController.add(ServerEvent.messageReceived(message: msg));
    return msg;
  }

  @override
  Future<MessageDto> crateApiMessagesSendVoice({
    required UuidValue chatId,
    required List<int> audioBytes,
    required String mimeType,
    required int durationMs,
    UuidValue? replyToId,
    UuidValue? threadId,
  }) async {
    final msg = MessageDto(
      id: UuidValue.fromString(_uuid.v4()),
      chatId: chatId,
      senderId: currentUserId,
      threadId: threadId,
      replyToId: replyToId,
      kind: MessageKind.voice,
      text: null,
      transcript: 'Авто-транскрибация голосового ($durationMs мс)',
      sentByTwin: false,
      deliveryStatus: DeliveryStatus.sent,
      attachment: AttachmentDto(
        url: 'mock://voice/recorded.m4a',
        mimeType: mimeType,
        fileName: 'recorded.m4a',
        sizeBytes: BigInt.from(audioBytes.length),
        durationMs: durationMs,
      ),
      createdAt: DateTime.now(),
      editedAt: null,
    );
    _messages.add(msg);
    _eventsController.add(ServerEvent.messageReceived(message: msg));
    return msg;
  }

  @override
  Future<MessageDto> crateApiMessagesSendAttachment({
    required UuidValue chatId,
    required List<int> fileBytes,
    required String fileName,
    required String mimeType,
    String? caption,
    UuidValue? replyToId,
    UuidValue? threadId,
  }) async {
    final msg = MessageDto(
      id: UuidValue.fromString(_uuid.v4()),
      chatId: chatId,
      senderId: currentUserId,
      threadId: threadId,
      replyToId: replyToId,
      kind: MessageKind.file,
      text: caption,
      transcript: null,
      sentByTwin: false,
      deliveryStatus: DeliveryStatus.sent,
      attachment: AttachmentDto(
        url: 'mock://files/$fileName',
        mimeType: mimeType,
        fileName: fileName,
        sizeBytes: BigInt.from(fileBytes.length),
        durationMs: null,
      ),
      createdAt: DateTime.now(),
      editedAt: null,
    );
    _messages.add(msg);
    _eventsController.add(ServerEvent.messageReceived(message: msg));
    return msg;
  }

  @override
  Future<Uint8List> crateApiMessagesDownloadAttachment({
    required UuidValue attachmentId,
  }) async {
    return Uint8List(0);
  }

  @override
  Future<MessageDto> crateApiMessagesTranscribeMessage({
    required UuidValue messageId,
  }) async {
    final idx = _messages.indexWhere((m) => m.id == messageId);
    if (idx < 0) {
      throw StateError('Message not found');
    }
    final existing = _messages[idx];
    final updated = MessageDto(
      id: existing.id,
      chatId: existing.chatId,
      senderId: existing.senderId,
      threadId: existing.threadId,
      replyToId: existing.replyToId,
      kind: existing.kind,
      text: existing.text,
      transcript: existing.transcript ?? 'Расшифровка голосового сообщения',
      sentByTwin: existing.sentByTwin,
      deliveryStatus: existing.deliveryStatus,
      attachment: existing.attachment,
      createdAt: existing.createdAt,
      editedAt: existing.editedAt,
    );
    _messages[idx] = updated;
    _eventsController.add(ServerEvent.messageUpdated(message: updated));
    return updated;
  }

  @override
  Future<ParsedSearchQuery> contextaCommonModelsSearchQueryModeParse({
    required String raw,
  }) async {
    final trimmed = raw.trim();
    final isExact =
        trimmed.length >= 2 && trimmed.startsWith('"') && trimmed.endsWith('"');
    return ParsedSearchQuery(
      mode: isExact ? SearchQueryMode.exact : SearchQueryMode.semantic,
      query: isExact ? trimmed.substring(1, trimmed.length - 1).trim() : raw,
    );
  }

  @override
  Future<SearchResponseDto> crateApiSearchSearch({
    required String query,
    UuidValue? chatId,
  }) async {
    final parsed = await contextaCommonModelsSearchQueryModeParse(raw: query);
    final hits = _messages
        .where(
          (m) =>
              (chatId == null || m.chatId == chatId) &&
              ((m.text?.toLowerCase().contains(parsed.query.toLowerCase()) ??
                      false) ||
                  (m.transcript
                          ?.toLowerCase()
                          .contains(parsed.query.toLowerCase()) ??
                      false)),
        )
        .map(
          (m) => SearchResultDto(
            message: m,
            chatTitle: 'Команда релиза',
            senderName: m.senderId == currentUserId ? _me.displayName : 'Алиса',
            score: 0.9,
            mode: parsed.mode,
            snippet: m.text ?? m.transcript,
          ),
        )
        .toList();
    return SearchResponseDto(
      mode: parsed.mode,
      aiAnswer: hits.isEmpty ? null : 'Найдено совпадений: ${hits.length}',
      citations: hits,
      results: hits,
    );
  }

  @override
  Future<MemoryItemDto> crateApiSearchToggleMemoryDone({
    required UuidValue memoryId,
    required bool isDone,
  }) async {
    final idx = _memories.indexWhere((m) => m.id == memoryId);
    if (idx == -1) {
      throw StateError('Memory item not found: $memoryId');
    }
    final old = _memories[idx];
    final updated = MemoryItemDto(
      id: old.id,
      chatId: old.chatId,
      sourceMessageId: old.sourceMessageId,
      kind: old.kind,
      content: old.content,
      visibility: old.visibility,
      isDone: isDone,
      dueAt: old.dueAt,
      createdAt: old.createdAt,
    );
    _memories[idx] = updated;
    _eventsController.add(ServerEvent.memoryUpdated(memory: updated));
    return updated;
  }

  @override
  Future<TwinSettingsDto> crateApiTwinGetTwinSettings() async => _twinSettings;

  @override
  Future<TwinSettingsDto> crateApiTwinUpdateTwinSettings({
    required bool enabled,
    required TwinMode mode,
    bool? ghostTextEnabled,
    bool? autoReplyWhenOffline,
    required String personaPrompt,
    String? activeFrom,
    String? activeUntil,
    required int autoReplyDelaySecs,
  }) async {
    _twinSettings = TwinSettingsDto(
      enabled: enabled,
      mode: mode,
      ghostTextEnabled: ghostTextEnabled ?? (mode != TwinMode.off),
      autoReplyWhenOffline: autoReplyWhenOffline ?? (mode == TwinMode.autoReply),
      personaPrompt: personaPrompt,
      activeFrom: activeFrom,
      activeUntil: activeUntil,
      autoReplyDelaySecs: autoReplyDelaySecs,
      updatedAt: DateTime.now(),
    );
    return _twinSettings;
  }

  final List<({String chatId, String suggestedText, String? actualText, TwinFeedbackOutcome outcome})>
      recordedFeedback = [];
  final List<({String chatId, bool isTyping})> sentTypingEvents = [];

  @override
  Future<void> crateApiTwinSubmitTwinFeedback({
    required String chatId,
    required String suggestedText,
    String? actualText,
    required TwinFeedbackOutcome outcome,
  }) async {
    recordedFeedback.add((
      chatId: chatId,
      suggestedText: suggestedText,
      actualText: actualText,
      outcome: outcome,
    ));
  }

  @override
  Future<String?> crateApiTwinRequestTwinSuggestion({
    required String chatId,
    String? draftPrefix,
  }) async {
    final prefix = draftPrefix?.trim() ?? '';
    if (prefix.isNotEmpty) {
      return '$prefix — скоро проверю и отвечу!';
    }
    return 'Ок, посмотрю и скоро отвечу!';
  }

  @override
  Future<String?> crateApiTwinSuggestLocalCompletion({
    required String chatId,
    required String prefix,
  }) async {
    final trimmed = prefix.trim();
    if (trimmed.length < 3) return null;
    final lower = trimmed.toLowerCase();
    for (final msg in _messages.reversed) {
      if (msg.senderId != currentUserId || msg.sentByTwin) continue;
      final text = msg.text?.trim();
      if (text == null || text.length < trimmed.length + 2) continue;
      if (text.toLowerCase().startsWith(lower)) {
        return '$trimmed${text.substring(trimmed.length)}';
      }
    }
    return null;
  }

  @override
  Future<List<ContactDto>> crateApiChatsGetContacts() async {
    return List<ContactDto>.unmodifiable(_contacts);
  }

  @override
  Future<List<ThreadDto>> crateApiChatsGetChatThreads({
    required UuidValue chatId,
  }) async {
    if (chatId != sprintChatId) return const [];
    return [
      ThreadDto(
        id: threadReleaseId,
        chatId: sprintChatId,
        title: 'Сборка релиза',
        summary: 'Финальная проверка Linux и Android сборок',
        colorIdx: 1,
        messageCount: 3,
        lastMessageAt: DateTime.now().subtract(const Duration(minutes: 5)),
      ),
    ];
  }

  @override
  Future<void> crateApiChatsDismissChatHandoff({
    required UuidValue chatId,
  }) async {
    for (var i = 0; i < _chats.length; i++) {
      final item = _chats[i];
      if (item.id == chatId) {
        _chats[i] = ChatSummary(
          id: item.id,
          kind: item.kind,
          title: item.title,
          avatarUrl: item.avatarUrl,
          lastMessagePreview: item.lastMessagePreview,
          lastMessageAt: item.lastMessageAt,
          unreadCount: item.unreadCount,
          twinEnabled: item.twinEnabled,
          isMuted: item.isMuted,
          isArchived: item.isArchived,
          isOnline: item.isOnline,
          lastSeenAt: item.lastSeenAt,
          needsOwnerReason: null,
          needsOwnerMessageId: null,
          isBlocked: item.isBlocked,
        );
      }
    }
  }

  @override
  Future<ChatCatchupDto> crateApiChatsGetChatCatchup({
    required UuidValue chatId,
  }) async {
    final recent = _messages.where((m) => m.chatId == chatId).toList();
    return ChatCatchupDto(
      chatId: chatId,
      bullets: [
        'Согласовали дизайн и презентацию к пятнице.',
        'Осталось подтвердить время финального созвона.',
      ],
      messageCount: recent.length,
    );
  }

  @override
  Future<MessageDto> crateApiMessagesEditMessage({
    required UuidValue messageId,
    required String text,
  }) async {
    final idx = _messages.indexWhere((m) => m.id == messageId);
    if (idx == -1) {
      throw StateError('Message not found');
    }
    final old = _messages[idx];
    final updated = MessageDto(
      id: old.id,
      chatId: old.chatId,
      senderId: old.senderId,
      threadId: old.threadId,
      replyToId: old.replyToId,
      kind: old.kind,
      text: text.trim(),
      transcript: old.transcript,
      sentByTwin: old.sentByTwin,
      deliveryStatus: old.deliveryStatus,
      attachment: old.attachment,
      createdAt: old.createdAt,
      editedAt: DateTime.now().toUtc(),
    );
    _messages[idx] = updated;
    _eventsController.add(ServerEvent.messageUpdated(message: updated));
    return updated;
  }

  @override
  Future<void> crateApiMessagesDeleteMessage({
    required UuidValue messageId,
  }) async {
    final idx = _messages.indexWhere((m) => m.id == messageId);
    if (idx == -1) return;
    final removed = _messages.removeAt(idx);
    _eventsController.add(
      ServerEvent.messageDeleted(
        chatId: removed.chatId,
        messageId: removed.id,
      ),
    );
  }

  @override
  Future<MessageDto> crateApiMessagesSetMessageThread({
    required UuidValue messageId,
    UuidValue? threadId,
  }) async {
    final idx = _messages.indexWhere((m) => m.id == messageId);
    if (idx == -1) {
      throw StateError('Message not found');
    }
    final old = _messages[idx];
    final updated = MessageDto(
      id: old.id,
      chatId: old.chatId,
      senderId: old.senderId,
      threadId: threadId,
      replyToId: old.replyToId,
      kind: old.kind,
      text: old.text,
      transcript: old.transcript,
      sentByTwin: old.sentByTwin,
      deliveryStatus: old.deliveryStatus,
      attachment: old.attachment,
      createdAt: old.createdAt,
      editedAt: old.editedAt,
    );
    _messages[idx] = updated;
    _eventsController.add(ServerEvent.messageUpdated(message: updated));
    return updated;
  }

  @override
  Future<MemoryItemDto> crateApiSearchPinMemory({
    required UuidValue chatId,
    required String content,
    MemoryKind? kind,
    UuidValue? sourceMessageId,
    MemoryVisibility? visibility,
  }) async {
    final created = MemoryItemDto(
      id: UuidValue.fromString(_uuid.v4()),
      chatId: chatId,
      sourceMessageId: sourceMessageId,
      kind: kind ?? MemoryKind.fact,
      content: content.trim(),
      visibility: visibility ?? MemoryVisibility.chatOnly,
      isDone: false,
      dueAt: null,
      createdAt: DateTime.now().toUtc(),
    );
    _memories.insert(0, created);
    _eventsController.add(ServerEvent.memoryExtracted(memory: created));
    return created;
  }

  @override
  Future<void> crateApiSearchDeleteMemory({
    required UuidValue memoryId,
  }) async {
    _memories.removeWhere((m) => m.id == memoryId);
  }

  @override
  Future<void> crateApiEventsSendTyping({
    required String chatId,
    required bool isTyping,
  }) async {
    sentTypingEvents.add((chatId: chatId, isTyping: isTyping));
  }

  @override
  Future<List<FraudAlertDto>> crateApiTwinGetFraudAlerts({
    UuidValue? chatId,
  }) async {
    return _fraudAlerts.where((alert) {
      if (alert.isDismissed) return false;
      if (chatId != null &&
          alert.chatId.uuid.toLowerCase() != chatId.uuid.toLowerCase()) {
        return false;
      }
      return true;
    }).toList();
  }

  /// Test/mock helper to seed a persisted fraud alert without pushing a live WS event.
  void seedPersistedFraudAlert(FraudAlertDto alert) {
    _fraudAlerts.removeWhere((a) => a.id == alert.id);
    _fraudAlerts.insert(0, alert);
  }

  @override
  Future<void> crateApiTwinDismissFraudAlert({
    required UuidValue alertId,
  }) async {
    final idx = _fraudAlerts.indexWhere((a) => a.id == alertId);
    if (idx == -1) return;
    final old = _fraudAlerts[idx];
    _fraudAlerts[idx] = FraudAlertDto(
      id: old.id,
      chatId: old.chatId,
      messageId: old.messageId,
      severity: old.severity,
      category: old.category,
      reason: old.reason,
      confidence: old.confidence,
      isDismissed: true,
      createdAt: old.createdAt,
    );
  }

  @override
  Future<void> crateApiTwinBlockUser({required UuidValue userId}) async {
    _blockedUserIds.add(userId);
  }

  @override
  Future<void> crateApiTwinUnblockUser({required UuidValue userId}) async {
    _blockedUserIds.remove(userId);
  }

  @override
  Future<void> crateApiTwinRegisterDevice({
    required String platform,
    required String token,
  }) async {}

  @override
  Stream<ServerEvent> crateApiEventsSubscribeEvents() =>
      _eventsController.stream;

  @override
  Future<void> crateApiEventsDisconnectEvents() async {}

  @override
  Future<void> contextaCommonModelsMemoryVisibilityAsStr({
    required MemoryVisibility that,
  }) async {}

  @override
  Future<MemoryVisibility> contextaCommonModelsMemoryVisibilityDefault() async =>
      MemoryVisibility.chatOnly;

  @override
  Future<MemoryVisibility> contextaCommonModelsMemoryVisibilityFromStrLossy({
    required String raw,
  }) async {
    switch (raw.trim().toLowerCase()) {
      case 'shareable':
        return MemoryVisibility.shareable;
      case 'secret':
        return MemoryVisibility.secret;
      default:
        return MemoryVisibility.chatOnly;
    }
  }

  @override
  Future<void> contextaCommonModelsTwinFeedbackOutcomeAsStr({
    required TwinFeedbackOutcome that,
  }) async {}

  @override
  Future<void> contextaCommonModelsUserGenderAsStr({
    required UserGender that,
  }) async {}

  @override
  Future<UserGender> contextaCommonModelsUserGenderDefault() async =>
      UserGender.unspecified;

  @override
  Future<UserGender> contextaCommonModelsUserGenderFromStrLossy({
    required String raw,
  }) async {
    switch (raw.trim().toLowerCase()) {
      case 'male':
        return UserGender.male;
      case 'female':
        return UserGender.female;
      case 'other':
        return UserGender.other;
      default:
        return UserGender.unspecified;
    }
  }
}