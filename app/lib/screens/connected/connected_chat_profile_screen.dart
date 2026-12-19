import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:uuid/uuid.dart';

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
        final memories = info.memories.map(mapMemoryItem).toList();
        final media = [
          for (var i = 0; i < info.media.length; i++)
            mapMediaAttachment(info.media[i], i),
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
        final livePresence = presenceState.presenceForUser(peer?.id);
        final isOnline = livePresence?.isOnline ?? peer?.isOnline ?? false;
        final lastSeenAt = latestTimestamp([
          livePresence?.lastSeenAt,
          info.chat.lastSeenAt,
          peer?.lastSeenAt,
        ]);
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
          memories: memories,
          media: media,
          files: files,
          links: links,
          groups: groups,
          onToggleMemoryDone: (memoryId, isDone) async {
            final toggle = ref.read(memoryToggleProvider);
            await toggle(
              memoryId: UuidValue.fromString(memoryId),
              isDone: isDone,
            );
            await ref.read(chatInfoProvider(chatId).notifier).refresh();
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
