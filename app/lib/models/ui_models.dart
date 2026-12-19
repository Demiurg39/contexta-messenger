import 'package:material_ui/material_ui.dart';

enum MainNavTab {
  chats,
  contacts,
  settings,
  profile,
}

enum DeliveryStatus {
  sending,
  sent,
  delivered,
  read,
}

enum FraudSeverity {
  warning,
  danger,
}

@immutable
class ChatThreadChip {
  const ChatThreadChip({
    required this.id,
    required this.title,
    required this.colorIdx,
    this.messageCount,
  });

  final String id;
  final String title;
  final int colorIdx;
  final int? messageCount;
}

@immutable
class ChatListItemModel {
  const ChatListItemModel({
    required this.id,
    required this.title,
    required this.lastMessagePreview,
    required this.timeLabel,
    this.avatarUrl,
    this.initials = '',
    this.unreadCount = 0,
    this.isMuted = false,
    this.isPinned = false,
    this.isTwinActive = false,
    this.isOutgoingLast = false,
    this.deliveryStatus = DeliveryStatus.read,
    this.isOnline = false,
    this.isTyping = false,
    this.needsOwnerAttention = false,
  });

  final String id;
  final String title;
  final String lastMessagePreview;
  final String timeLabel;
  final String? avatarUrl;
  final String initials;
  final int unreadCount;
  final bool isMuted;
  final bool isPinned;
  final bool isTwinActive;
  final bool isOutgoingLast;
  final DeliveryStatus deliveryStatus;
  final bool isOnline;
  final bool isTyping;
  final bool needsOwnerAttention;
}

@immutable
class VoiceAttachmentModel {
  const VoiceAttachmentModel({
    required this.duration,
    required this.position,
    required this.waveform,
    this.isPlaying = false,
    this.transcript,
  });

  final Duration duration;
  final Duration position;
  final List<double> waveform;
  final bool isPlaying;
  final String? transcript;
}

@immutable
class ReplyPreviewModel {
  const ReplyPreviewModel({
    required this.messageId,
    required this.senderLabel,
    required this.snippet,
  });

  final String messageId;
  final String senderLabel;
  final String snippet;
}

@immutable
class EditingMessageModel {
  const EditingMessageModel({
    required this.messageId,
    required this.originalText,
  });

  final String messageId;
  final String originalText;
}

@immutable
class ChatMessageItemModel {
  const ChatMessageItemModel({
    required this.id,
    required this.isOutgoing,
    required this.timeLabel,
    this.text,
    this.senderName,
    this.threadId,
    this.threadTitle,
    this.threadColorIdx,
    this.isAutoTwinReply = false,
    this.isEdited = false,
    this.replyToId,
    this.replyToSenderName,
    this.replyToSnippet,
    this.deliveryStatus = DeliveryStatus.sent,
    this.groupWithPrevious = false,
    this.groupWithNext = false,
    this.voice,
    this.attachmentName,
  });

  final String id;
  final bool isOutgoing;
  final String timeLabel;
  final String? text;
  final String? senderName;
  final String? threadId;
  final String? threadTitle;
  final int? threadColorIdx;
  final bool isAutoTwinReply;
  final bool isEdited;
  final String? replyToId;
  final String? replyToSenderName;
  final String? replyToSnippet;
  final DeliveryStatus deliveryStatus;
  final bool groupWithPrevious;
  final bool groupWithNext;
  final VoiceAttachmentModel? voice;
  final String? attachmentName;
}

@immutable
class FraudAlertModel {
  const FraudAlertModel({
    required this.id,
    required this.title,
    required this.description,
    this.severity = FraudSeverity.warning,
  });

  final String id;
  final String title;
  final String description;
  final FraudSeverity severity;
}