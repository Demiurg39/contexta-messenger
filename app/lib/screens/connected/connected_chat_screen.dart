import 'dart:async';
import 'dart:convert';
import 'dart:typed_data';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:uuid/uuid.dart';

import '../../router/app_router.dart';
import '../../services/platform_services.dart';
import '../../services/voice_media_service.dart';
import '../../src/rust/third_party/contexta_common/models.dart' as rust;
import '../../state/auth_controller.dart';
import '../../state/chat_controller.dart';
import '../../state/twin_memory_controller.dart';
import '../chat/chat_screen.dart';
import 'ui_mappers.dart';

class ConnectedChatScreen extends ConsumerStatefulWidget {
  const ConnectedChatScreen({
    super.key,
    required this.chatId,
    this.showBackButton = true,
  });

  final UuidValue chatId;
  final bool showBackButton;

  @override
  ConsumerState<ConnectedChatScreen> createState() =>
      _ConnectedChatScreenState();
}

class _ConnectedChatScreenState extends ConsumerState<ConnectedChatScreen> {
  String? _selectedThreadId;

  Future<void> _sendAttachmentDialog(BuildContext context) async {
    final nameCtrl = TextEditingController(text: 'notes.txt');
    final bodyCtrl = TextEditingController();
    final submitted = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Отправить вложение'),
        content: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            TextField(
              controller: nameCtrl,
              decoration: const InputDecoration(labelText: 'Имя файла'),
            ),
            const SizedBox(height: 12),
            TextField(
              controller: bodyCtrl,
              maxLines: 3,
              decoration: const InputDecoration(
                labelText: 'Содержимое / подпись',
              ),
            ),
          ],
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(false),
            child: const Text('Отмена'),
          ),
          FilledButton(
            onPressed: () => Navigator.of(ctx).pop(true),
            child: const Text('Отправить'),
          ),
        ],
      ),
    );
    if (submitted != true || !mounted) return;

    final fileName =
        nameCtrl.text.trim().isEmpty ? 'attachment.txt' : nameCtrl.text.trim();
    final bytes = utf8.encode(
      bodyCtrl.text.trim().isEmpty ? 'Contexta attachment' : bodyCtrl.text,
    );
    await ref
        .read(
          chatMessagesProvider(ChatMessagesQuery(chatId: widget.chatId))
              .notifier,
        )
        .sendAttachment(
          fileBytes: bytes,
          fileName: fileName,
          mimeType: 'text/plain',
          caption: bodyCtrl.text.trim().isEmpty ? null : bodyCtrl.text.trim(),
        );
  }

  Future<void> _handleToggleVoicePlay(
    List<rust.MessageDto> messages,
    String messageId,
  ) async {
    final voiceNotifier = ref.read(voiceMediaProvider.notifier);
    final voiceState = ref.read(voiceMediaProvider);
    if (voiceState.isPlaying && voiceState.playingMessageId == messageId) {
      await voiceNotifier.stopPlayback();
      return;
    }

    rust.MessageDto? target;
    for (final m in messages) {
      if (m.id.uuid == messageId) {
        target = m;
        break;
      }
    }
    if (target == null) return;

    Uint8List bytes = Uint8List(0);
    final url = target.attachment?.url ?? '';
    final segments = url.split('/').where((s) => s.isNotEmpty).toList();
    if (segments.isNotEmpty) {
      try {
        final attUuid = UuidValue.fromString(segments.last);
        bytes = await ref.read(platformServicesProvider).downloadAttachment(
              attUuid,
            );
      } catch (_) {
        bytes = Uint8List(0);
      }
    }

    if (bytes.isNotEmpty) {
      await voiceNotifier.togglePlayVoice(
        messageId: messageId,
        audioBytes: bytes,
        mimeType: target.attachment?.mimeType ?? 'audio/ogg',
        estimatedDurationMs: target.attachment?.durationMs ?? 5000,
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    final chat = ref.watch(
      chatsProvider.select((async) {
        final list = async.asData?.value;
        if (list == null) return null;
        for (final c in list) {
          if (c.id == widget.chatId) return c;
        }
        return null;
      }),
    );

    final query = ChatMessagesQuery(chatId: widget.chatId);
    final messagesAsync = ref.watch(chatMessagesProvider(query));
    final knownThreads = ref.watch(
      chatThreadsProvider.select((m) => m[widget.chatId] ?? const <rust.ThreadDto>[]),
    );
    final activeAlert = ref.watch(
      twinAndFraudProvider.select((s) {
        for (final alert in s.fraudAlerts) {
          if (alert.chatId == widget.chatId && !alert.isDismissed) {
            return alert;
          }
        }
        return null;
      }),
    );
    final ghostText = ref.watch(
      twinAndFraudProvider.select((s) => s.draftForChat(widget.chatId)),
    );
    final voiceState = ref.watch(voiceMediaProvider);
    final currentUserId = ref.watch(
      authControllerProvider.select((s) => s.profile?.id),
    );

    final rawMessages = messagesAsync.asData?.value ?? const <rust.MessageDto>[];
    final threadChips = buildThreadChips(
      knownThreads: knownThreads,
      messages: rawMessages,
    );
    final uiMessages = mapMessagesForChatScreen(
      chronologicalMessages: rawMessages,
      currentUserId: currentUserId,
      threads: threadChips,
      playingMessageId: voiceState.playingMessageId,
      isAudioPlaying: voiceState.isPlaying,
    );

    final chatTitle = chat?.title ?? 'Чат';
    final isTwinActive = chat?.twinEnabled ?? false;

    return ChatScreen(
      chatTitle: chatTitle,
      chatSubtitle: isTwinActive ? 'Цифровой двойник активен' : null,
      avatarUrl: chat?.avatarUrl,
      initials: computeInitials(chatTitle),
      messages: uiMessages,
      threads: threadChips,
      isTwinActive: isTwinActive,
      isMuted: chat?.isMuted ?? false,
      selectedThreadId: _selectedThreadId,
      onSelectThread: (tid) => setState(() => _selectedThreadId = tid),
      fraudAlert: activeAlert != null ? mapFraudAlert(activeAlert) : null,
      onDismissFraud: activeAlert == null
          ? null
          : () => ref
              .read(twinAndFraudProvider.notifier)
              .dismissAlert(activeAlert.id),
      onBlockFraud: activeAlert == null
          ? null
          : () async {
              final info =
                  await ref.read(chatInfoProvider(widget.chatId).future);
              final peerId = info.peerProfile?.id;
              if (peerId != null) {
                await ref.read(twinAndFraudProvider.notifier).blockUser(peerId);
              }
              await ref
                  .read(twinAndFraudProvider.notifier)
                  .dismissAlert(activeAlert.id);
            },
      ghostText: ghostText,
      onGhostTextAccepted: (_) =>
          ref.read(twinAndFraudProvider.notifier).consumeDraft(widget.chatId),
      onGhostTextDismissed: () =>
          ref.read(twinAndFraudProvider.notifier).consumeDraft(widget.chatId),
      onSendText: (text) {
        ref.read(twinAndFraudProvider.notifier).consumeDraft(widget.chatId);
        unawaited(
          ref
              .read(chatMessagesProvider(query).notifier)
              .sendText(text: text)
              .catchError((_) {}),
        );
      },
      onVoiceRecorded: (duration) async {
        final durationMs = duration.inMilliseconds.clamp(500, 600000);
        await ref.read(chatMessagesProvider(query).notifier).sendVoice(
              audioBytes: Uint8List.fromList(utf8.encode('voice_note')),
              mimeType: 'audio/ogg',
              durationMs: durationMs,
            );
      },
      onAttachPressed: () => _sendAttachmentDialog(context),
      onToggleVoicePlay: (messageId) =>
          _handleToggleVoicePlay(rawMessages, messageId),
      onOpenProfile: () =>
          context.push(AppRoutes.chatInfoPath(widget.chatId.uuid)),
      showBackButton: widget.showBackButton,
      onBack: widget.showBackButton
          ? () {
              if (context.canPop()) {
                context.pop();
              } else {
                context.go(AppRoutes.chats);
              }
            }
          : null,
      onMenuAction: (action) async {
        switch (action) {
          case ChatHeaderMenuAction.search:
            context.push(
              '${AppRoutes.search}?chatId=${widget.chatId.uuid}&title=${Uri.encodeComponent(chatTitle)}',
            );
          case ChatHeaderMenuAction.toggleTwin:
            await ref.read(chatsProvider.notifier).setTwinEnabled(
              chatIds: [widget.chatId],
              enabled: !isTwinActive,
            );
          case ChatHeaderMenuAction.clearHistory:
            await ref
                .read(chatsProvider.notifier)
                .clearChatHistory(widget.chatId);
          case ChatHeaderMenuAction.deleteChat:
            await ref.read(chatsProvider.notifier).deleteChat(widget.chatId);
            if (context.mounted && context.canPop()) {
              context.pop();
            }
          case ChatHeaderMenuAction.notifications:
            break;
        }
      },
    );
  }
}
