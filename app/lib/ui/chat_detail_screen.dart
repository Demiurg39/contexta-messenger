import 'dart:async' show unawaited;
import 'dart:typed_data';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart' as mui;
import 'package:uuid/uuid.dart';

import '../router/app_router.dart';
import '../services/voice_media_service.dart';
import '../state/app_providers.dart';
import '../state/chat_controller.dart';
import '../state/twin_memory_controller.dart';

class ChatDetailScreen extends ConsumerStatefulWidget {
  const ChatDetailScreen({super.key, required this.chatId});

  final UuidValue chatId;

  @override
  ConsumerState<ChatDetailScreen> createState() => _ChatDetailScreenState();
}

class _ChatDetailScreenState extends ConsumerState<ChatDetailScreen> {
  final _textController = mui.TextEditingController();
  final _scrollController = mui.ScrollController();
  final Map<String, mui.GlobalKey> _itemKeys = <String, mui.GlobalKey>{};

  bool _sending = false;
  bool _sendingVoice = false;
  String? _lastScrolledMessageId;

  @override
  void dispose() {
    _textController.dispose();
    _scrollController.dispose();
    super.dispose();
  }

  mui.GlobalKey _keyForMessage(String messageId) {
    return _itemKeys.putIfAbsent(messageId, () => mui.GlobalKey());
  }

  void _scheduleScrollIfNeeded(List<dynamic> messages) {
    final query = ChatMessagesQuery(chatId: widget.chatId);
    final notifier = ref.read(chatMessagesProvider(query).notifier);
    final targetId = notifier.targetMessageId;
    if (targetId == null) return;

    final targetStr = targetId.uuid;
    if (_lastScrolledMessageId == targetStr) return;

    final index = messages.indexWhere((m) => m.id == targetId);
    if (index < 0) return;

    _lastScrolledMessageId = targetStr;
    mui.WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      final key = _itemKeys[targetStr];
      final itemCtx = key?.currentContext;
      if (itemCtx != null) {
        unawaited(
          mui.Scrollable.ensureVisible(
            itemCtx,
            duration: const Duration(milliseconds: 280),
            curve: mui.Curves.easeOutCubic,
            alignment: 0.2,
          ),
        );
      } else if (_scrollController.hasClients) {
        final maxExtent = _scrollController.position.maxScrollExtent;
        final ratio = messages.length <= 1
            ? 0.0
            : (index / (messages.length - 1)).clamp(0.0, 1.0);
        unawaited(
          _scrollController.animateTo(
            maxExtent * ratio,
            duration: const Duration(milliseconds: 280),
            curve: mui.Curves.easeOutCubic,
          ),
        );
      }
      notifier.clearTargetMessage();
    });
  }

  Future<void> _send() async {
    final text = _textController.text.trim();
    if (text.isEmpty || _sending) return;

    setState(() => _sending = true);
    try {
      final query = ChatMessagesQuery(chatId: widget.chatId);
      await ref.read(chatMessagesProvider(query).notifier).sendText(text: text);
      _textController.clear();
    } finally {
      if (mounted) setState(() => _sending = false);
    }
  }

  Future<void> _toggleVoiceRecording() async {
    if (_sendingVoice) return;
    final voiceNotifier = ref.read(voiceMediaProvider.notifier);
    final voiceState = ref.read(voiceMediaProvider);

    if (!voiceState.isRecording) {
      await voiceNotifier.startRecording();
      return;
    }

    setState(() => _sendingVoice = true);
    try {
      final result = await voiceNotifier.stopRecording();
      if (result == null) return;
      final query = ChatMessagesQuery(chatId: widget.chatId);
      await ref.read(chatMessagesProvider(query).notifier).sendVoice(
            audioBytes: result.bytes,
            mimeType: result.mimeType,
            durationMs: result.durationMs,
          );
    } finally {
      if (mounted) setState(() => _sendingVoice = false);
    }
  }

  Future<void> _playAudioMessage(String messageId, Uint8List bytes, String? mime) async {
    if (bytes.isEmpty) return;
    await ref.read(voiceMediaProvider.notifier).togglePlayVoice(
          messageId: messageId,
          audioBytes: bytes,
          mimeType: mime ?? 'audio/mp4',
        );
  }

  @override
  mui.Widget build(mui.BuildContext context) {
    final query = ChatMessagesQuery(chatId: widget.chatId);
    final messagesAsync = ref.watch(chatMessagesProvider(query));
    final twinFraudState = ref.watch(twinAndFraudProvider);
    final voiceState = ref.watch(voiceMediaProvider);
    final suggestedDraft = twinFraudState.draftByChat[widget.chatId];

    final activeIds = messagesAsync.asData?.value.map((m) => m.id.uuid).toSet();
    if (activeIds != null) {
      _itemKeys.removeWhere((id, _) => !activeIds.contains(id));
    }

    return mui.Scaffold(
      appBar: mui.AppBar(
        title: mui.Text('Чат ${widget.chatId.uuid.substring(0, 8)}'),
        actions: [
          mui.IconButton(
            tooltip: 'Информация о чате',
            icon: const mui.Icon(mui.Icons.info_outline),
            onPressed: () =>
                context.push(AppRoutes.chatInfoPath(widget.chatId.uuid)),
          ),
        ],
      ),
      body: mui.Column(
        children: [
          if (suggestedDraft != null && suggestedDraft.isNotEmpty)
            mui.Container(
              width: double.infinity,
              margin: const mui.EdgeInsets.fromLTRB(12, 8, 12, 0),
              padding: const mui.EdgeInsets.all(10),
              decoration: mui.BoxDecoration(
                color: mui.Theme.of(context).colorScheme.secondaryContainer,
                borderRadius: mui.BorderRadius.circular(12),
              ),
              child: mui.Row(
                children: [
                  const mui.Icon(mui.Icons.auto_awesome, size: 18),
                  const mui.SizedBox(width: 8),
                  mui.Expanded(
                    child: mui.Text(
                      'Черновик двойника: $suggestedDraft',
                      maxLines: 2,
                      overflow: mui.TextOverflow.ellipsis,
                    ),
                  ),
                  mui.TextButton(
                    onPressed: () {
                      _textController.text = suggestedDraft;
                      ref
                          .read(twinAndFraudProvider.notifier)
                          .consumeDraft(widget.chatId);
                    },
                    child: const mui.Text('Вставить'),
                  ),
                ],
              ),
            ),
          mui.Expanded(
            child: messagesAsync.when(
              loading: () =>
                  const mui.Center(child: mui.CircularProgressIndicator()),
              error: (err, _) => mui.Center(child: mui.Text('Ошибка: $err')),
              data: (messages) {
                if (messages.isEmpty) {
                  return const mui.Center(child: mui.Text('Сообщений пока нет'));
                }
                _scheduleScrollIfNeeded(messages);

                return mui.ListView.builder(
                  controller: _scrollController,
                  padding: const mui.EdgeInsets.all(12),
                  itemCount: messages.length,
                  itemBuilder: (context, index) {
                    final msg = messages[index];
                    final msgIdStr = msg.id.uuid;
                    final body = msg.text ??
                        msg.transcript ??
                        msg.attachment?.fileName ??
                        '[Вложение]';
                    final isPlayingThis = voiceState.isPlaying &&
                        voiceState.playingMessageId == msgIdStr;
                    final attachment = msg.attachment;
                    final isAudio = attachment != null &&
                        attachment.mimeType.toLowerCase().startsWith('audio/');

                    return mui.Card(
                      key: _keyForMessage(msgIdStr),
                      margin: const mui.EdgeInsets.symmetric(vertical: 4),
                      child: mui.ListTile(
                        title: mui.Text(body),
                        subtitle: mui.Text(
                          msg.sentByTwin
                              ? 'Двойник • ${msg.createdAt}'
                              : '${msg.createdAt}',
                        ),
                        trailing: isAudio
                            ? mui.IconButton(
                                icon: mui.Icon(
                                  isPlayingThis
                                      ? mui.Icons.stop
                                      : mui.Icons.play_arrow,
                                ),
                                onPressed: () async {
                                  if (isPlayingThis) {
                                    await ref
                                        .read(voiceMediaProvider.notifier)
                                        .stopPlayback();
                                    return;
                                  }
                                  Uint8List bytes = Uint8List(0);
                                  try {
                                    final parsedId = UuidValue.fromString(attachment.url);
                                    bytes = await ref
                                        .read(messageRepositoryProvider)
                                        .downloadAttachment(
                                          attachmentId: parsedId,
                                        );
                                  } catch (_) {
                                    bytes = Uint8List(0);
                                  }
                                  await _playAudioMessage(
                                    msgIdStr,
                                    bytes,
                                    attachment.mimeType,
                                  );
                                },
                              )
                            : null,
                      ),
                    );
                  },
                );
              },
            ),
          ),
          mui.SafeArea(
            child: mui.Padding(
              padding: const mui.EdgeInsets.all(8),
              child: mui.Row(
                children: [
                  mui.IconButton(
                    tooltip: voiceState.isRecording
                        ? 'Остановить и отправить голосовое'
                        : 'Записать голосовое',
                    onPressed: _sendingVoice ? null : _toggleVoiceRecording,
                    icon: mui.Icon(
                      voiceState.isRecording
                          ? mui.Icons.stop_circle
                          : mui.Icons.mic,
                    ),
                  ),
                  const mui.SizedBox(width: 4),
                  mui.Expanded(
                    child: mui.TextField(
                      controller: _textController,
                      decoration: mui.InputDecoration(
                        hintText: voiceState.isRecording
                            ? 'Запись... ${(voiceState.recordingDurationMs / 1000).toStringAsFixed(1)} с'
                            : 'Введите сообщение...',
                        border: const mui.OutlineInputBorder(),
                      ),
                      onSubmitted: (_) => _send(),
                    ),
                  ),
                  const mui.SizedBox(width: 8),
                  mui.IconButton.filled(
                    onPressed: _sending ? null : _send,
                    icon: const mui.Icon(mui.Icons.send),
                  ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}
