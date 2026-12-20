import 'dart:typed_data';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:uuid/uuid.dart';

import '../src/rust/api/events.dart';
import '../src/rust/third_party/contexta_common/models.dart';

abstract class AuthRepository {
  Future<void> requestOtp({required String phone});

  Future<AuthResultDto> verifyOtp({
    required String phone,
    required String code,
  });

  Future<UserProfile> completeProfile({
    required String firstName,
    String? lastName,
    String? username,
    String? bio,
    String? birthday,
    String? avatarUrl,
    UserGender? gender,
  });

  Future<UserProfile> getMyProfile();

  Future<UserProfile> lookupUser({required String query});

  Future<UserProfile> updateProfile({
    String? firstName,
    String? lastName,
    String? username,
    String? bio,
    String? birthday,
    String? avatarUrl,
    UserGender? gender,
  });
}

abstract class ChatRepository {
  Future<List<ChatSummary>> getChats();

  Future<ChatSummary> createChat({
    required ChatKind kind,
    required List<UuidValue> memberIds,
    String? title,
    String? description,
  });

  Future<ChatInfoDto> getChatInfo({required UuidValue chatId});

  Future<void> deleteChat({required UuidValue chatId});

  Future<void> clearChatHistory({required UuidValue chatId});

  Future<List<ContactDto>> getContacts();

  Future<void> addContact({
    required UuidValue contactUserId,
    String? nickname,
  });

  Future<void> setTwinForChats({
    required List<UuidValue> chatIds,
    required bool enabled,
  });

  Future<List<ThreadDto>> getChatThreads({required UuidValue chatId});

  Future<ChatCatchupDto> getChatCatchup({required UuidValue chatId});

  Future<void> dismissChatHandoff({required UuidValue chatId});
}

abstract class MessageRepository {
  Future<List<MessageDto>> getMessages({
    required UuidValue chatId,
    UuidValue? threadId,
    UuidValue? beforeId,
    required int limit,
  });

  Future<MessageDto> sendMessage({
    required UuidValue chatId,
    required String text,
    UuidValue? replyToId,
    UuidValue? threadId,
  });

  Future<MessageDto> sendVoice({
    required UuidValue chatId,
    required List<int> audioBytes,
    required String mimeType,
    required int durationMs,
    UuidValue? replyToId,
    UuidValue? threadId,
  });

  Future<MessageDto> sendAttachment({
    required UuidValue chatId,
    required List<int> fileBytes,
    required String fileName,
    required String mimeType,
    String? caption,
    UuidValue? replyToId,
    UuidValue? threadId,
  });

  Future<Uint8List> downloadAttachment({required UuidValue attachmentId});

  Future<MessageDto> transcribeMessage({required UuidValue messageId});

  Future<MessageDto> editMessage({
    required UuidValue messageId,
    required String text,
  });

  Future<void> deleteMessage({required UuidValue messageId});

  Future<MessageDto> setMessageThread({
    required UuidValue messageId,
    UuidValue? threadId,
  });
}

abstract class SearchAndMemoryRepository {
  Future<ParsedSearchQuery> parseQuery({required String raw});

  Future<SearchResponseDto> search({
    required String query,
    UuidValue? chatId,
  });

  Future<MemoryItemDto> toggleMemoryDone({
    required UuidValue memoryId,
    required bool isDone,
  });

  Future<MemoryItemDto> pinMemory({
    required UuidValue chatId,
    required String content,
    MemoryKind? kind,
    UuidValue? sourceMessageId,
    MemoryVisibility? visibility,
  });

  Future<void> deleteMemory({required UuidValue memoryId});
}

abstract class TwinAndEventsRepository {
  Future<TwinSettingsDto> getTwinSettings();

  Future<TwinSettingsDto> updateTwinSettings({
    required bool enabled,
    required TwinMode mode,
    bool? ghostTextEnabled,
    bool? autoReplyWhenOffline,
    required String personaPrompt,
    String? activeFrom,
    String? activeUntil,
    required int autoReplyDelaySecs,
  });

  Future<void> submitTwinFeedback({
    required String chatId,
    required String suggestedText,
    String? actualText,
    required TwinFeedbackOutcome outcome,
  });

  Future<String?> requestTwinSuggestion({
    required String chatId,
    String? draftPrefix,
  });

  Future<String?> suggestLocalCompletion({
    required String chatId,
    required String prefix,
  });

  Future<List<FraudAlertDto>> getFraudAlerts({UuidValue? chatId});

  Future<void> dismissFraudAlert({required UuidValue alertId});

  Future<void> blockUser({required UuidValue userId});

  Future<void> unblockUser({required UuidValue userId});

  Future<void> registerDevice({
    required String platform,
    required String token,
  });

  Stream<ServerEvent> subscribeEvents();

  Future<void> disconnectEvents();

  Future<void> sendTyping({required String chatId, required bool isTyping});
}