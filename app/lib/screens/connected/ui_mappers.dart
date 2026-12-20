import 'package:uuid/uuid.dart';

import '../../models/ui_models.dart' as ui;
import '../../src/rust/third_party/contexta_common/models.dart' as rust;
import '../chat/chat_profile_screen.dart';
import '../profile/digital_twin_settings_screen.dart';
import '../profile/edit_profile_screen.dart';
import '../search/search_screen.dart';

String formatShortTime(DateTime? dt) {
  if (dt == null) return '';
  final local = dt.toLocal();
  final hh = local.hour.toString().padLeft(2, '0');
  final mm = local.minute.toString().padLeft(2, '0');
  return '$hh:$mm';
}

/// Returns the most recent non-null [DateTime] among [candidates], comparing in UTC.
DateTime? latestTimestamp(Iterable<DateTime?> candidates) {
  DateTime? best;
  for (final candidate in candidates) {
    if (candidate == null) continue;
    if (best == null || candidate.toUtc().isAfter(best.toUtc())) {
      best = candidate;
    }
  }
  return best;
}

String formatBytesLabel(BigInt sizeBytes) {
  final bytes = sizeBytes.toInt();
  if (bytes < 1024) return '$bytes Б';
  final kb = bytes / 1024;
  if (kb < 1024) return '${kb.toStringAsFixed(1)} КБ';
  final mb = kb / 1024;
  return '${mb.toStringAsFixed(1)} МБ';
}

String computeInitials(String title) {
  final parts = title
      .trim()
      .split(RegExp(r'\s+'))
      .where((p) => p.isNotEmpty)
      .toList();
  if (parts.isEmpty) return '?';
  if (parts.length == 1) {
    final first = parts.first;
    return first.length >= 2
        ? first.substring(0, 2).toUpperCase()
        : first.toUpperCase();
  }
  return '${parts.first[0]}${parts.last[0]}'.toUpperCase();
}

ui.DeliveryStatus mapDeliveryStatus(rust.DeliveryStatus status) {
  return switch (status) {
    rust.DeliveryStatus.sending => ui.DeliveryStatus.sending,
    rust.DeliveryStatus.sent => ui.DeliveryStatus.sent,
    rust.DeliveryStatus.delivered => ui.DeliveryStatus.delivered,
    rust.DeliveryStatus.read => ui.DeliveryStatus.read,
    rust.DeliveryStatus.failed => ui.DeliveryStatus.sent,
  };
}

ui.FraudSeverity mapFraudSeverity(rust.FraudSeverity severity) {
  return switch (severity) {
    rust.FraudSeverity.low || rust.FraudSeverity.medium =>
      ui.FraudSeverity.warning,
    rust.FraudSeverity.high || rust.FraudSeverity.critical =>
      ui.FraudSeverity.danger,
  };
}

ui.FraudAlertModel mapFraudAlert(rust.FraudAlertDto alert) {
  final title = switch (alert.severity) {
    rust.FraudSeverity.critical || rust.FraudSeverity.high =>
      'Высокий риск мошенничества',
    rust.FraudSeverity.medium || rust.FraudSeverity.low =>
      'Подозрительное сообщение',
  };
  return ui.FraudAlertModel(
    id: alert.id.uuid,
    title: title,
    description: alert.reason,
    severity: mapFraudSeverity(alert.severity),
  );
}

ui.ChatListItemModel mapChatSummary(
  rust.ChatSummary chat, {
  bool isTyping = false,
  bool needsOwnerAttention = false,
}) {
  return ui.ChatListItemModel(
    id: chat.id.uuid,
    title: chat.title,
    initials: computeInitials(chat.title),
    avatarUrl: chat.avatarUrl,
    lastMessagePreview: chat.lastMessagePreview ?? 'Нет сообщений',
    timeLabel: formatShortTime(chat.lastMessageAt),
    unreadCount: chat.unreadCount,
    isMuted: chat.isMuted,
    isTwinActive: chat.twinEnabled,
    isOnline: chat.kind == rust.ChatKind.direct && chat.isOnline,
    isTyping: isTyping,
    needsOwnerAttention: needsOwnerAttention,
  );
}

List<ui.ChatThreadChip> buildThreadChips({
  required List<rust.ThreadDto> knownThreads,
  required List<rust.MessageDto> messages,
}) {
  final byId = <String, ui.ChatThreadChip>{};
  for (final thread in knownThreads) {
    if (thread.messageCount <= 0) continue;
    byId[thread.id.uuid] = ui.ChatThreadChip(
      id: thread.id.uuid,
      title: thread.title,
      colorIdx: thread.colorIdx,
      messageCount: thread.messageCount,
    );
  }

  final counts = <String, int>{};
  for (final msg in messages) {
    final tid = msg.threadId?.uuid;
    if (tid == null) continue;
    counts[tid] = (counts[tid] ?? 0) + 1;
  }

  var fallbackColorIdx = byId.length;
  for (final entry in counts.entries) {
    final existing = byId[entry.key];
    if (existing != null) {
      byId[entry.key] = ui.ChatThreadChip(
        id: existing.id,
        title: existing.title,
        colorIdx: existing.colorIdx,
        messageCount: entry.value,
      );
    } else {
      byId[entry.key] = ui.ChatThreadChip(
        id: entry.key,
        title: 'Тред #${fallbackColorIdx + 1}',
        colorIdx: fallbackColorIdx % 8,
        messageCount: entry.value,
      );
      fallbackColorIdx++;
    }
  }

  return byId.values.toList();
}

/// Maps chronological (oldest-first) FRB messages into newest-first UI models
/// expected by `ChatScreen`'s `ListView.builder(reverse: true)`.
List<ui.ChatMessageItemModel> mapMessagesForChatScreen({
  required List<rust.MessageDto> chronologicalMessages,
  required UuidValue? currentUserId,
  required List<ui.ChatThreadChip> threads,
  String? peerDisplayName,
  String? playingMessageId,
  bool isAudioPlaying = false,
  Duration playbackPosition = Duration.zero,
  Duration playbackDuration = Duration.zero,
}) {
  final threadById = <String, ui.ChatThreadChip>{
    for (final t in threads) t.id: t,
  };
  final messageById = <String, rust.MessageDto>{
    for (final m in chronologicalMessages) m.id.uuid: m,
  };

  final newestFirst = chronologicalMessages.reversed.toList();
  final result = <ui.ChatMessageItemModel>[];

  for (var i = 0; i < newestFirst.length; i++) {
    final msg = newestFirst[i];
    final prevNewer = i > 0 ? newestFirst[i - 1] : null;
    final nextOlder = i + 1 < newestFirst.length ? newestFirst[i + 1] : null;

    final isOutgoing = currentUserId != null && msg.senderId == currentUserId;
    final tid = msg.threadId?.uuid;
    final threadChip = tid != null ? threadById[tid] : null;
    final replyId = msg.replyToId?.uuid;
    final replyTarget = replyId != null ? messageById[replyId] : null;
    String? replySender;
    String? replySnippet;
    if (replyTarget != null) {
      replySender = (currentUserId != null && replyTarget.senderId == currentUserId)
          ? 'Вы'
          : (peerDisplayName?.trim().isNotEmpty == true
              ? peerDisplayName!.trim()
              : 'Собеседник');
      if (replyTarget.kind == rust.MessageKind.voice) {
        final tr = replyTarget.transcript?.trim();
        replySnippet =
            (tr != null && tr.isNotEmpty) ? '🎤 $tr' : '🎤 Голосовое сообщение';
      } else {
        replySnippet = replyTarget.text?.trim().isNotEmpty == true
            ? replyTarget.text!.trim()
            : (replyTarget.attachment?.fileName ?? 'Сообщение');
      }
    } else if (replyId != null) {
      replySender = 'Сообщение';
      replySnippet = 'Исходное сообщение';
    }

    ui.VoiceAttachmentModel? voice;
    if (msg.kind == rust.MessageKind.voice) {
      final durationMs = msg.attachment?.durationMs ?? 5000;
      final isThisMessage = playingMessageId == msg.id.uuid;
      final isThisPlaying = isAudioPlaying && isThisMessage;
      final effectiveDuration =
          isThisMessage && playbackDuration > Duration.zero
              ? playbackDuration
              : Duration(milliseconds: durationMs > 0 ? durationMs : 5000);
      voice = ui.VoiceAttachmentModel(
        duration: effectiveDuration,
        position: isThisMessage ? playbackPosition : Duration.zero,
        waveform: const [
          0.25,
          0.55,
          0.85,
          0.45,
          0.70,
          0.95,
          0.60,
          0.40,
          0.80,
          0.50,
          0.65,
          0.35,
          0.75,
          0.90,
          0.50,
          0.30,
        ],
        isPlaying: isThisPlaying,
        transcript: msg.transcript,
      );
    }

    result.add(
      ui.ChatMessageItemModel(
        id: msg.id.uuid,
        isOutgoing: isOutgoing,
        timeLabel: formatShortTime(msg.createdAt),
        text: msg.kind == rust.MessageKind.voice ? null : msg.text,
        threadId: tid,
        threadTitle: threadChip?.title,
        threadColorIdx: threadChip?.colorIdx,
        isAutoTwinReply: msg.sentByTwin,
        isEdited: msg.editedAt != null,
        replyToId: replyId,
        replyToSenderName: replySender,
        replyToSnippet: replySnippet,
        deliveryStatus: mapDeliveryStatus(msg.deliveryStatus),
        groupWithPrevious: nextOlder != null &&
            nextOlder.senderId == msg.senderId &&
            nextOlder.threadId == msg.threadId,
        groupWithNext: prevNewer != null &&
            prevNewer.senderId == msg.senderId &&
            prevNewer.threadId == msg.threadId,
        voice: voice,
        attachmentName:
            msg.kind == rust.MessageKind.voice ? null : msg.attachment?.fileName,
      ),
    );
  }

  return result;
}

MemoryEntryKind mapMemoryKind(rust.MemoryKind kind) {
  return switch (kind) {
    rust.MemoryKind.task || rust.MemoryKind.deadline => MemoryEntryKind.task,
    rust.MemoryKind.decision || rust.MemoryKind.agreement =>
      MemoryEntryKind.decision,
    rust.MemoryKind.fact => MemoryEntryKind.fact,
  };
}

MemoryEntryVisibility mapMemoryVisibility(rust.MemoryVisibility visibility) {
  return switch (visibility) {
    rust.MemoryVisibility.shareable => MemoryEntryVisibility.shareable,
    rust.MemoryVisibility.secret => MemoryEntryVisibility.secret,
    rust.MemoryVisibility.chatOnly => MemoryEntryVisibility.chatOnly,
  };
}

MemoryEntryModel mapMemoryItem(rust.MemoryItemDto item) {
  final due = item.dueAt;
  final subtitle = due != null
      ? 'Срок: ${due.toLocal().day.toString().padLeft(2, '0')}.${due.toLocal().month.toString().padLeft(2, '0')}.${due.toLocal().year}'
      : null;
  return MemoryEntryModel(
    id: item.id.uuid,
    kind: mapMemoryKind(item.kind),
    title: item.content,
    subtitle: subtitle,
    visibility: mapMemoryVisibility(item.visibility),
    isCompleted: item.isDone,
    sourceMessageId: item.sourceMessageId?.uuid,
  );
}

MediaEntryModel mapMediaAttachment(rust.AttachmentDto att, int index) {
  return MediaEntryModel(
    id: '${att.url}_$index',
    label: att.fileName ?? 'Медиа ${index + 1}',
    isVideo: att.mimeType.startsWith('video/'),
    previewUrl: att.url,
  );
}

FileEntryModel mapFileAttachment(rust.AttachmentDto att, int index) {
  return FileEntryModel(
    id: '${att.url}_$index',
    fileName: att.fileName ?? 'Файл ${index + 1}',
    sizeLabel: formatBytesLabel(att.sizeBytes),
  );
}

VoiceEntryModel mapVoiceMessageInfo(
  rust.VoiceMessageInfoDto info, {
  String? playingMessageId,
  bool isAudioPlaying = false,
  Duration playbackPosition = Duration.zero,
  Duration playbackDuration = Duration.zero,
}) {
  final local = info.createdAt.toLocal();
  final dateLabel =
      '${local.day.toString().padLeft(2, '0')}.${local.month.toString().padLeft(2, '0')}.${local.year} ${formatShortTime(local)}';
  final messageId = info.messageId.uuid;
  final isThisMessage = playingMessageId == messageId;
  final durationMs = info.durationMs ?? 5000;
  final effectiveDuration = isThisMessage && playbackDuration > Duration.zero
      ? playbackDuration
      : Duration(milliseconds: durationMs > 0 ? durationMs : 5000);

  return VoiceEntryModel(
    messageId: messageId,
    senderName: info.senderName,
    dateLabel: dateLabel,
    url: info.url,
    mimeType: info.mimeType,
    voice: ui.VoiceAttachmentModel(
      duration: effectiveDuration,
      position: isThisMessage ? playbackPosition : Duration.zero,
      waveform: const [
        0.25,
        0.55,
        0.85,
        0.45,
        0.70,
        0.95,
        0.60,
        0.40,
        0.80,
        0.50,
        0.65,
        0.35,
        0.75,
        0.90,
        0.50,
        0.30,
      ],
      isPlaying: isAudioPlaying && isThisMessage,
      transcript: info.transcript,
    ),
  );
}

LinkEntryModel mapSharedLink(rust.SharedLinkDto link, int index) {
  final uri = Uri.tryParse(link.url);
  return LinkEntryModel(
    id: '${link.messageId.uuid}_$index',
    url: link.url,
    title: link.title ?? link.url,
    domain: uri?.host,
  );
}

SharedGroupEntryModel mapSharedGroup(rust.ChatSummary group) {
  return SharedGroupEntryModel(
    id: group.id.uuid,
    title: group.title,
    membersCount: 2,
  );
}

TwinResponseMode mapTwinMode(rust.TwinMode mode) {
  return switch (mode) {
    rust.TwinMode.autoReply => TwinResponseMode.autoReply,
    rust.TwinMode.suggest || rust.TwinMode.off => TwinResponseMode.ghostTextOnly,
  };
}

rust.TwinMode unmapTwinMode(TwinResponseMode mode, {required bool enabled}) {
  if (!enabled) return rust.TwinMode.off;
  return switch (mode) {
    TwinResponseMode.ghostTextOnly => rust.TwinMode.suggest,
    TwinResponseMode.autoReply => rust.TwinMode.autoReply,
  };
}

ProfileFormData mapProfileToFormData(rust.UserProfile? profile) {
  if (profile == null) {
    return const ProfileFormData(firstName: '');
  }
  final username = profile.username ?? '';
  return ProfileFormData(
    firstName: profile.firstName ?? profile.displayName ?? '',
    lastName: profile.lastName ?? '',
    username: username.isEmpty
        ? ''
        : (username.startsWith('@') ? username : '@$username'),
    bio: profile.bio ?? '',
    birthDate: profile.birthday ?? '',
    avatarUrl: profile.avatarUrl,
    gender: profile.gender,
  );
}

SearchMatchItemModel mapSearchResult(rust.SearchResultDto hit) {
  final snippet =
      hit.snippet ?? hit.message.text ?? hit.message.transcript ?? '';
  final sender = hit.senderName?.trim();
  final resolvedTitle =
      (sender != null && sender.isNotEmpty) ? sender : hit.chatTitle;
  return SearchMatchItemModel(
    id: '${hit.message.chatId.uuid}:${hit.message.id.uuid}',
    title: resolvedTitle,
    chatTitle: hit.chatTitle,
    snippet: snippet,
    timeLabel: formatShortTime(hit.message.createdAt),
    messageId: hit.message.id.uuid,
  );
}

SearchCitationModel mapSearchCitation(rust.SearchResultDto hit) {
  final sender = hit.senderName?.trim();
  final authorLabel =
      (sender != null && sender.isNotEmpty) ? sender : hit.chatTitle;
  return SearchCitationModel(
    messageId: '${hit.message.chatId.uuid}:${hit.message.id.uuid}',
    label: '$authorLabel · ${formatShortTime(hit.message.createdAt)}',
    snippet: hit.snippet ?? hit.message.text ?? hit.message.transcript ?? '',
  );
}
