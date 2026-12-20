import 'dart:typed_data';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:uuid/uuid.dart';

import '../domain/repositories.dart';
import '../src/rust/api/events.dart';
import '../src/rust/frb_generated.dart';
import '../src/rust/third_party/contexta_common/models.dart';

class RustLibRepositories
    implements
        AuthRepository,
        ChatRepository,
        MessageRepository,
        SearchAndMemoryRepository,
        TwinAndEventsRepository {
  RustLibRepositories(this._api);

  final RustLibApi _api;

  @override
  Future<void> requestOtp({required String phone}) =>
      _api.crateApiAuthRequestOtp(phone: phone);

  @override
  Future<AuthResultDto> verifyOtp({
    required String phone,
    required String code,
  }) =>
      _api.crateApiAuthVerifyOtp(phone: phone, code: code);

  @override
  Future<UserProfile> completeProfile({
    required String firstName,
    String? lastName,
    String? username,
    String? bio,
    String? birthday,
    String? avatarUrl,
    UserGender? gender,
  }) =>
      _api.crateApiAuthCompleteProfile(
        firstName: firstName,
        lastName: lastName,
        username: username,
        bio: bio,
        birthday: birthday,
        avatarUrl: avatarUrl,
        gender: gender,
      );

  @override
  Future<UserProfile> getMyProfile() => _api.crateApiAuthGetMyProfile();

  @override
  Future<UserProfile> lookupUser({required String query}) =>
      _api.crateApiAuthLookupUser(query: query);

  @override
  Future<UserProfile> updateProfile({
    String? firstName,
    String? lastName,
    String? username,
    String? bio,
    String? birthday,
    String? avatarUrl,
    UserGender? gender,
  }) =>
      _api.crateApiAuthUpdateProfile(
        firstName: firstName,
        lastName: lastName,
        username: username,
        bio: bio,
        birthday: birthday,
        avatarUrl: avatarUrl,
        gender: gender,
      );

  @override
  Future<List<ChatSummary>> getChats() => _api.crateApiChatsGetChats();

  @override
  Future<ChatSummary> createChat({
    required ChatKind kind,
    required List<UuidValue> memberIds,
    String? title,
    String? description,
  }) =>
      _api.crateApiChatsCreateChat(
        kind: kind,
        memberIds: memberIds,
        title: title,
        description: description,
      );

  @override
  Future<ChatInfoDto> getChatInfo({required UuidValue chatId}) =>
      _api.crateApiChatsGetChatInfo(chatId: chatId);

  @override
  Future<void> deleteChat({required UuidValue chatId}) =>
      _api.crateApiChatsDeleteChat(chatId: chatId);

  @override
  Future<void> clearChatHistory({required UuidValue chatId}) =>
      _api.crateApiChatsClearChatHistory(chatId: chatId);

  @override
  Future<List<ContactDto>> getContacts() => _api.crateApiChatsGetContacts();

  @override
  Future<void> addContact({
    required UuidValue contactUserId,
    String? nickname,
  }) =>
      _api.crateApiChatsAddContact(
        contactUserId: contactUserId,
        nickname: nickname,
      );

  @override
  Future<void> setTwinForChats({
    required List<UuidValue> chatIds,
    required bool enabled,
  }) =>
      _api.crateApiChatsSetTwinForChats(chatIds: chatIds, enabled: enabled);

  @override
  Future<List<ThreadDto>> getChatThreads({required UuidValue chatId}) =>
      _api.crateApiChatsGetChatThreads(chatId: chatId);

  @override
  Future<ChatCatchupDto> getChatCatchup({required UuidValue chatId}) =>
      _api.crateApiChatsGetChatCatchup(chatId: chatId);

  @override
  Future<void> dismissChatHandoff({required UuidValue chatId}) =>
      _api.crateApiChatsDismissChatHandoff(chatId: chatId);

  @override
  Future<List<MessageDto>> getMessages({
    required UuidValue chatId,
    UuidValue? threadId,
    UuidValue? beforeId,
    required int limit,
  }) =>
      _api.crateApiMessagesGetMessages(
        chatId: chatId,
        threadId: threadId,
        beforeId: beforeId,
        limit: limit,
      );

  @override
  Future<MessageDto> sendMessage({
    required UuidValue chatId,
    required String text,
    UuidValue? replyToId,
    UuidValue? threadId,
  }) =>
      _api.crateApiMessagesSendMessage(
        chatId: chatId,
        text: text,
        replyToId: replyToId,
        threadId: threadId,
      );

  @override
  Future<MessageDto> sendVoice({
    required UuidValue chatId,
    required List<int> audioBytes,
    required String mimeType,
    required int durationMs,
    UuidValue? replyToId,
    UuidValue? threadId,
  }) =>
      _api.crateApiMessagesSendVoice(
        chatId: chatId,
        audioBytes: audioBytes,
        mimeType: mimeType,
        durationMs: durationMs,
        replyToId: replyToId,
        threadId: threadId,
      );

  @override
  Future<MessageDto> sendAttachment({
    required UuidValue chatId,
    required List<int> fileBytes,
    required String fileName,
    required String mimeType,
    String? caption,
    UuidValue? replyToId,
    UuidValue? threadId,
  }) =>
      _api.crateApiMessagesSendAttachment(
        chatId: chatId,
        fileBytes: fileBytes,
        fileName: fileName,
        mimeType: mimeType,
        caption: caption,
        replyToId: replyToId,
        threadId: threadId,
      );

  @override
  Future<Uint8List> downloadAttachment({required UuidValue attachmentId}) =>
      _api.crateApiMessagesDownloadAttachment(attachmentId: attachmentId);

  @override
  Future<MessageDto> transcribeMessage({required UuidValue messageId}) =>
      _api.crateApiMessagesTranscribeMessage(messageId: messageId);

  @override
  Future<MessageDto> editMessage({
    required UuidValue messageId,
    required String text,
  }) =>
      _api.crateApiMessagesEditMessage(messageId: messageId, text: text);

  @override
  Future<void> deleteMessage({required UuidValue messageId}) =>
      _api.crateApiMessagesDeleteMessage(messageId: messageId);

  @override
  Future<MessageDto> setMessageThread({
    required UuidValue messageId,
    UuidValue? threadId,
  }) =>
      _api.crateApiMessagesSetMessageThread(
        messageId: messageId,
        threadId: threadId,
      );

  @override
  Future<ParsedSearchQuery> parseQuery({required String raw}) =>
      _api.contextaCommonModelsSearchQueryModeParse(raw: raw);

  @override
  Future<SearchResponseDto> search({
    required String query,
    UuidValue? chatId,
  }) =>
      _api.crateApiSearchSearch(query: query, chatId: chatId);

  @override
  Future<MemoryItemDto> toggleMemoryDone({
    required UuidValue memoryId,
    required bool isDone,
  }) =>
      _api.crateApiSearchToggleMemoryDone(memoryId: memoryId, isDone: isDone);

  @override
  Future<MemoryItemDto> pinMemory({
    required UuidValue chatId,
    required String content,
    MemoryKind? kind,
    UuidValue? sourceMessageId,
    MemoryVisibility? visibility,
  }) =>
      _api.crateApiSearchPinMemory(
        chatId: chatId,
        content: content,
        kind: kind,
        sourceMessageId: sourceMessageId,
        visibility: visibility,
      );

  @override
  Future<void> deleteMemory({required UuidValue memoryId}) =>
      _api.crateApiSearchDeleteMemory(memoryId: memoryId);

  @override
  Future<TwinSettingsDto> getTwinSettings() =>
      _api.crateApiTwinGetTwinSettings();

  @override
  Future<TwinSettingsDto> updateTwinSettings({
    required bool enabled,
    required TwinMode mode,
    bool? ghostTextEnabled,
    bool? autoReplyWhenOffline,
    required String personaPrompt,
    String? activeFrom,
    String? activeUntil,
    required int autoReplyDelaySecs,
  }) =>
      _api.crateApiTwinUpdateTwinSettings(
        enabled: enabled,
        mode: mode,
        ghostTextEnabled: ghostTextEnabled,
        autoReplyWhenOffline: autoReplyWhenOffline,
        personaPrompt: personaPrompt,
        activeFrom: activeFrom,
        activeUntil: activeUntil,
        autoReplyDelaySecs: autoReplyDelaySecs,
      );

  @override
  Future<void> submitTwinFeedback({
    required String chatId,
    required String suggestedText,
    String? actualText,
    required TwinFeedbackOutcome outcome,
  }) =>
      _api.crateApiTwinSubmitTwinFeedback(
        chatId: chatId,
        suggestedText: suggestedText,
        actualText: actualText,
        outcome: outcome,
      );

  @override
  Future<String?> requestTwinSuggestion({
    required String chatId,
    String? draftPrefix,
  }) =>
      _api.crateApiTwinRequestTwinSuggestion(
        chatId: chatId,
        draftPrefix: draftPrefix,
      );

  @override
  Future<String?> suggestLocalCompletion({
    required String chatId,
    required String prefix,
  }) =>
      _api.crateApiTwinSuggestLocalCompletion(chatId: chatId, prefix: prefix);

  @override
  Future<List<FraudAlertDto>> getFraudAlerts({UuidValue? chatId}) =>
      _api.crateApiTwinGetFraudAlerts(chatId: chatId);

  @override
  Future<void> dismissFraudAlert({required UuidValue alertId}) =>
      _api.crateApiTwinDismissFraudAlert(alertId: alertId);

  @override
  Future<void> blockUser({required UuidValue userId}) =>
      _api.crateApiTwinBlockUser(userId: userId);

  @override
  Future<void> unblockUser({required UuidValue userId}) =>
      _api.crateApiTwinUnblockUser(userId: userId);

  @override
  Future<void> registerDevice({
    required String platform,
    required String token,
  }) =>
      _api.crateApiTwinRegisterDevice(platform: platform, token: token);

  @override
  Stream<ServerEvent> subscribeEvents() => _api.crateApiEventsSubscribeEvents();

  @override
  Future<void> disconnectEvents() => _api.crateApiEventsDisconnectEvents();

  @override
  Future<void> sendTyping({required String chatId, required bool isTyping}) =>
      _api.crateApiEventsSendTyping(chatId: chatId, isTyping: isTyping);
}