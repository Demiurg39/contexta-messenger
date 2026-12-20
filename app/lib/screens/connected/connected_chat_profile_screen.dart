import 'dart:typed_data';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:uuid/uuid.dart';

import '../../router/app_router.dart';
import '../../services/platform_services.dart';
import '../../services/voice_media_service.dart';
import '../../src/rust/third_party/contexta_common/models.dart' as rust;
import '../../state/app_providers.dart';
import '../../state/auth_controller.dart';
import '../../state/chat_controller.dart';
import '../../state/twin_memory_controller.dart';
import '../../utils/formatters.dart';
import '../chat/chat_profile_screen.dart';
import 'ui_mappers.dart';

class ConnectedChatProfileScreen extends ConsumerWidget {
  const ConnectedChatProfileScreen({
    super.key,
    required this.chatId,
  });

  final UuidValue chatId;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final infoAsync = ref.watch(chatInfoProvider(chatId));

    return infoAsync.when(
      loading: () => const Scaffold(
        body: Center(child: CircularProgressIndicator()),
      ),
      error: (err, _) => Scaffold(
        appBar: AppBar(title: const Text('Информация о чате')),
        body: Center(child: Text('Ошибка загрузки: ${formatUserError(err)}')),
      ),
      data: (info) {
        final peer = info.peerProfile;
        final voiceState = ref.watch(voiceMediaProvider);
        final memories = info.memories.map(mapMemoryItem).toList();
        final media = [
          for (var i = 0; i < info.media.length; i++)
            mapMediaAttachment(info.media[i], i),
        ];
        final voices = [
          for (final v in info.voices)
            mapVoiceMessageInfo(
              v,
              playingMessageId: voiceState.playingMessageId,
              isAudioPlaying: voiceState.isPlaying,
              playbackPosition: voiceState.playbackPosition,
              playbackDuration: voiceState.playbackDuration,
            ),
        ];
        final files = [
          for (var i = 0; i < info.files.length; i++)
            mapFileAttachment(info.files[i], i),
        ];
        final links = [
          for (var i = 0; i < info.links.length; i++)
            mapSharedLink(info.links[i], i),
        ];
        final groups = info.sharedGroups.map(mapSharedGroup).toList();

        final rawUsername = peer?.username;
        final formattedUsername = rawUsername != null && rawUsername.isNotEmpty
            ? (rawUsername.startsWith('@') ? rawUsername : '@$rawUsername')
            : null;

        final presenceState = ref.watch(presenceAndTypingProvider);
        final currentUserId = ref.watch(
          authControllerProvider.select((s) => s.profile?.id),
        );
        final livePresence = presenceState.presenceForUser(peer?.id);
        final isOnline = livePresence?.isOnline ?? peer?.isOnline ?? false;
        final lastSeenAt = latestTimestamp([
          livePresence?.lastSeenAt,
          info.chat.lastSeenAt,
          peer?.lastSeenAt,
        ]);
        final members = info.chat.kind == rust.ChatKind.group
            ? [
                for (final m in info.members)
                  () {
                    final memberLive = presenceState.presenceForUser(m.userId);
                    final memberOnline = memberLive?.isOnline ?? m.isOnline;
                    final memberLastSeen = latestTimestamp([
                      memberLive?.lastSeenAt,
                      m.lastSeenAt,
                    ]);
                    return GroupMemberEntryModel(
                      userId: m.userId.uuid,
                      displayName: m.displayName,
                      username: m.username,
                      avatarUrl: m.avatarUrl,
                      role: m.role,
                      isOnline: memberOnline,
                      statusLabel: memberLastSeen != null
                          ? 'был(а) в ${formatShortTime(memberLastSeen)}'
                          : 'не в сети',
                    );
                  }(),
              ]
            : const <GroupMemberEntryModel>[];
        final subtitle = peer != null
            ? (isOnline
                ? 'в сети'
                : (lastSeenAt != null
                    ? 'был(а) в ${formatShortTime(lastSeenAt)}'
                    : 'не в сети'))
            : '${info.memberCount} участн.';

        return ChatProfileScreen(
          title: info.chat.title,
          subtitle: subtitle,
          avatarUrl: info.chat.avatarUrl ?? peer?.avatarUrl,
          initials: computeInitials(info.chat.title),
          phone: peer?.phone,
          username: formattedUsername,
          bio: info.description ?? peer?.bio,
          birthDate: peer?.birthday == null || peer!.birthday!.trim().isEmpty
              ? null
              : formatBirthdayForDisplay(peer.birthday),
          members: members,
          memories: memories,
          media: media,
          voices: voices,
          files: files,
          links: links,
          groups: groups,
          onTapMember: (member) async {
            final targetId = UuidValue.fromString(member.userId);
            if (currentUserId != null &&
                targetId.uuid.toLowerCase() ==
                    currentUserId.uuid.toLowerCase()) {
              return;
            }
            try {
              final created = await ref
                  .read(chatsProvider.notifier)
                  .createChat(
                    kind: rust.ChatKind.direct,
                    memberIds: [targetId],
                  );
              if (context.mounted) {
                context.push(AppRoutes.chatDetailPath(created.id.uuid));
              }
            } catch (e) {
              if (context.mounted) {
                ScaffoldMessenger.of(context)
                  ..hideCurrentSnackBar()
                  ..showSnackBar(
                    SnackBar(
                      content: Text(
                        'Не удалось открыть чат: ${formatUserError(e)}',
                      ),
                    ),
                  );
              }
            }
          },
          onTogglePlayVoice: (entry) async {
            final voiceNotifier = ref.read(voiceMediaProvider.notifier);
            final currentVoice = ref.read(voiceMediaProvider);
            if (currentVoice.isPlaying &&
                currentVoice.playingMessageId == entry.messageId) {
              await voiceNotifier.stopPlayback();
              return;
            }
            Uint8List bytes = Uint8List(0);
            final segments =
                entry.url.split('/').where((s) => s.isNotEmpty).toList();
            if (segments.isNotEmpty) {
              try {
                final attUuid = UuidValue.fromString(segments.last);
                bytes = await ref
                    .read(platformServicesProvider)
                    .downloadAttachment(attUuid);
              } catch (e) {
                if (context.mounted) {
                  ScaffoldMessenger.of(context)
                    ..hideCurrentSnackBar()
                    ..showSnackBar(
                      SnackBar(
                        content: Text(
                          'Не удалось загрузить голосовое: ${formatUserError(e)}',
                        ),
                      ),
                    );
                }
                return;
              }
            }
            if (bytes.isEmpty) {
              if (context.mounted) {
                ScaffoldMessenger.of(context)
                  ..hideCurrentSnackBar()
                  ..showSnackBar(
                    const SnackBar(
                      content: Text('Голосовое сообщение пустое или недоступно.'),
                    ),
                  );
              }
              return;
            }
            final playErr = await voiceNotifier.togglePlayVoice(
              messageId: entry.messageId,
              audioBytes: bytes,
              mimeType: entry.mimeType,
              estimatedDurationMs: entry.voice.duration.inMilliseconds,
            );
            if (playErr != null && context.mounted) {
              ScaffoldMessenger.of(context)
                ..hideCurrentSnackBar()
                ..showSnackBar(SnackBar(content: Text(playErr)));
            }
          },
          onToggleMemoryDone: (memoryId, isDone) async {
            final toggle = ref.read(memoryToggleProvider);
            await toggle(
              memoryId: UuidValue.fromString(memoryId),
              isDone: isDone,
            );
            await ref.read(chatInfoProvider(chatId).notifier).refresh();
          },
          onDeleteMemory: (memoryId) async {
            try {
              await ref
                  .read(searchAndMemoryRepositoryProvider)
                  .deleteMemory(memoryId: UuidValue.fromString(memoryId));
              await ref.read(chatInfoProvider(chatId).notifier).refresh();
              if (context.mounted) {
                ScaffoldMessenger.of(context)
                  ..hideCurrentSnackBar()
                  ..showSnackBar(
                    const SnackBar(content: Text('Запись удалена из памяти')),
                  );
              }
            } catch (e) {
              if (context.mounted) {
                ScaffoldMessenger.of(context)
                  ..hideCurrentSnackBar()
                  ..showSnackBar(
                    SnackBar(
                      content: Text(
                        'Не удалось удалить запись: ${formatUserError(e)}',
                      ),
                    ),
                  );
              }
            }
          },
          onJumpToMessage: (messageId) {
            ref
                .read(
                  chatMessagesProvider(ChatMessagesQuery(chatId: chatId))
                      .notifier,
                )
                .requestScrollToMessage(UuidValue.fromString(messageId));
            if (context.canPop()) {
              context.pop();
            }
          },
        );
      },
    );
  }
}
