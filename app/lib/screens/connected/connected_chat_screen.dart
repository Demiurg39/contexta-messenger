import 'dart:async';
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
import '../../state/notifications_controller.dart';
import '../../state/twin_memory_controller.dart';
import '../../utils/formatters.dart';
import '../../widgets/context_whisper_helper.dart';
import '../../widgets/ghost_text_helper.dart';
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
  final Set<String> _dismissedWhisperMemoryIds = <String>{};
  List<String>? _catchupBullets;
  bool _isLoadingCatchup = false;
  String? _observedServerDraft;
  String? _acceptedServerDraft;
  bool _isSendingTyping = false;
  DateTime? _lastTypingSentAt;
  Timer? _typingIdleTimer;

  @override
  void initState() {
    super.initState();
    Future.microtask(() {
      ref.read(activeOpenChatIdProvider.notifier).setOpenChat(widget.chatId);
      ref.read(chatThreadsProvider.notifier).loadForChat(widget.chatId);
      ref.read(twinAndFraudProvider.notifier).loadAlertsForChat(widget.chatId);
    });
  }

  @override
  void didUpdateWidget(covariant ConnectedChatScreen oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.chatId != widget.chatId) {
      _stopTypingImmediately(chatIdOverride: oldWidget.chatId);
      _selectedThreadId = null;
      _observedServerDraft = null;
      _acceptedServerDraft = null;
      _dismissedWhisperMemoryIds.clear();
      _catchupBullets = null;
      _isLoadingCatchup = false;
      Future.microtask(() {
        ref.read(activeOpenChatIdProvider.notifier).setOpenChat(widget.chatId);
        ref.read(chatThreadsProvider.notifier).loadForChat(widget.chatId);
        ref
            .read(twinAndFraudProvider.notifier)
            .loadAlertsForChat(widget.chatId);
      });
    }
  }

  Future<void> _handleRequestCatchup() async {
    if (_isLoadingCatchup) return;
    setState(() => _isLoadingCatchup = true);
    try {
      final result = await ref
          .read(chatRepositoryProvider)
          .getChatCatchup(chatId: widget.chatId);
      if (!mounted) return;
      if (result.bullets.isEmpty) {
        setState(() => _isLoadingCatchup = false);
        _showErrorSnackBar('В этом чате пока нет сообщений для сводки.');
      } else {
        setState(() {
          _catchupBullets = result.bullets;
          _isLoadingCatchup = false;
        });
      }
    } catch (e) {
      if (!mounted) return;
      setState(() => _isLoadingCatchup = false);
      _showErrorSnackBar('Не удалось создать сводку: ${formatUserError(e)}');
    }
  }

  @override
  void dispose() {
    _stopTypingImmediately();
    final closingChatId = widget.chatId;
    Future.microtask(() {
      if (mounted) return;
      try {
        ref
            .read(activeOpenChatIdProvider.notifier)
            .clearIfMatches(closingChatId);
      } catch (_) {}
    });
    super.dispose();
  }

  void _handleComposerTextChanged(String text) {
    if (text.trim().isEmpty) {
      _stopTypingImmediately();
      return;
    }
    final now = DateTime.now();
    if (!_isSendingTyping ||
        _lastTypingSentAt == null ||
        now.difference(_lastTypingSentAt!) >= const Duration(seconds: 3)) {
      _isSendingTyping = true;
      _lastTypingSentAt = now;
      unawaited(
        ref
            .read(twinAndEventsRepositoryProvider)
            .sendTyping(chatId: widget.chatId.uuid, isTyping: true)
            .catchError((_) {}),
      );
    }
    _typingIdleTimer?.cancel();
    _typingIdleTimer = Timer(
      const Duration(seconds: 4),
      _stopTypingImmediately,
    );
  }

  void _stopTypingImmediately({UuidValue? chatIdOverride}) {
    _typingIdleTimer?.cancel();
    _typingIdleTimer = null;
    if (!_isSendingTyping) return;
    _isSendingTyping = false;
    _lastTypingSentAt = null;
    final targetChatId = (chatIdOverride ?? widget.chatId).uuid;
    unawaited(
      ref
          .read(twinAndEventsRepositoryProvider)
          .sendTyping(chatId: targetChatId, isTyping: false)
          .catchError((_) {}),
    );
  }

  Future<String?> _handleRequestLocalCompletion(String prefix) {
    return ref.read(twinAndEventsRepositoryProvider).suggestLocalCompletion(
          chatId: widget.chatId.uuid,
          prefix: prefix,
        );
  }

  Future<String?> _handleRequestServerSuggestion(
    String draftPrefix, {
    bool silent = false,
  }) async {
    final trimmed = draftPrefix.trim();
    try {
      final suggestion = await ref
          .read(twinAndEventsRepositoryProvider)
          .requestTwinSuggestion(
            chatId: widget.chatId.uuid,
            draftPrefix: trimmed.isEmpty ? null : trimmed,
          );
      final cleaned = suggestion?.trim();
      if (cleaned != null && cleaned.isNotEmpty) {
        _observedServerDraft = cleaned;
        _acceptedServerDraft = null;
        ref.read(twinAndFraudProvider.notifier).setDraft(
              widget.chatId,
              cleaned,
            );
        return cleaned;
      }
      if (!silent) {
        _showErrorSnackBar(
          'Двойник не нашёл подходящей подсказки для этого сообщения.',
        );
      }
      return null;
    } catch (e) {
      if (!silent) {
        _showErrorSnackBar(
          'Не удалось получить подсказку двойника: ${formatUserError(e)}',
        );
      }
      return null;
    }
  }

  void _showErrorSnackBar(String message) {
    if (!mounted) return;
    ScaffoldMessenger.of(context)
      ..hideCurrentSnackBar()
      ..showSnackBar(SnackBar(content: Text(message)));
  }

  Future<bool> _handleStartVoiceRecording() async {
    final err = await ref.read(voiceMediaProvider.notifier).startRecording();
    if (err != null) {
      _showErrorSnackBar(err);
      return false;
    }
    return true;
  }

  Future<void> _handleCancelVoiceRecording() async {
    await ref.read(voiceMediaProvider.notifier).cancelRecording();
  }

  Future<void> _handleStopVoiceRecording(
    ChatMessagesQuery query,
    Duration elapsed,
  ) async {
    final result = await ref.read(voiceMediaProvider.notifier).stopRecording();
    if (!result.hasAudio) {
      _showErrorSnackBar(
        result.errorMessage ?? 'Не удалось записать голосовое сообщение.',
      );
      return;
    }

    try {
      await ref.read(chatMessagesProvider(query).notifier).sendVoice(
            audioBytes: result.bytes,
            mimeType: result.mimeType,
            durationMs: result.durationMs > 0
                ? result.durationMs
                : elapsed.inMilliseconds.clamp(500, 600000),
          );
    } catch (e) {
      _showErrorSnackBar(
        'Не удалось отправить голосовое сообщение: ${formatUserError(e)}',
      );
    }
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
      } catch (e) {
        _showErrorSnackBar(
          'Не удалось загрузить голосовое сообщение: ${formatUserError(e)}',
        );
        return;
      }
    }

    if (bytes.isEmpty) {
      _showErrorSnackBar('Голосовое сообщение пустое или недоступно.');
      return;
    }

    final playErr = await voiceNotifier.togglePlayVoice(
      messageId: messageId,
      audioBytes: bytes,
      mimeType: target.attachment?.mimeType ?? 'audio/ogg',
      estimatedDurationMs: target.attachment?.durationMs ?? 5000,
    );
    if (playErr != null) {
      _showErrorSnackBar(playErr);
    }
  }

  Future<void> _handleTranscribeVoice(
    ChatMessagesQuery query,
    String messageId,
  ) async {
    final notifier = ref.read(voiceTranscriptionProvider.notifier);
    if (ref.read(voiceTranscriptionProvider).inProgressIds.contains(messageId)) {
      return;
    }
    notifier.startTracking(messageId);
    try {
      final updated = await ref
          .read(chatMessagesProvider(query).notifier)
          .transcribeMessage(UuidValue.fromString(messageId));
      if (updated.transcript?.trim().isNotEmpty == true) {
        notifier.clearStatus(messageId);
      }
    } catch (_) {
      notifier.markFailed(messageId);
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
      chatThreadsProvider
          .select((m) => m[widget.chatId] ?? const <rust.ThreadDto>[]),
    );
    final activeAlert = ref.watch(
      twinAndFraudProvider.select((s) => s.alertForChat(widget.chatId)),
    );
    final ghostText = ref.watch(
      twinAndFraudProvider.select((s) => s.draftForChat(widget.chatId)),
    );
    final liveNeedsOwnerReason = ref.watch(
      twinAndFraudProvider.select(
        (s) => s.needsOwnerReasonForChat(widget.chatId),
      ),
    );
    final persistedNeedsOwner =
        chat?.needsOwnerReason?.trim().isNotEmpty == true
            ? chat!.needsOwnerReason!.trim()
            : null;
    final twinNeedsOwnerReason = liveNeedsOwnerReason ?? persistedNeedsOwner;
    if (ghostText != null &&
        ghostText.trim().isNotEmpty &&
        _observedServerDraft != ghostText) {
      _observedServerDraft = ghostText;
      _acceptedServerDraft = null;
    }
    final voiceState = ref.watch(voiceMediaProvider);
    final voiceTranscriptionState = ref.watch(voiceTranscriptionProvider);
    final currentUserId = ref.watch(
      authControllerProvider.select((s) => s.profile?.id),
    );
    final chatInfo = ref.watch(chatInfoProvider(widget.chatId)).asData?.value;
    final presenceState = ref.watch(presenceAndTypingProvider);
    final peerProfile = chatInfo?.peerProfile;
    final livePeerPresence = presenceState.presenceForUser(peerProfile?.id);
    final isPeerTyping = presenceState.isAnyoneTyping(
      widget.chatId,
      excludeUserId: currentUserId,
    );
    final isDirect = (chat?.kind ?? chatInfo?.chat.kind) != rust.ChatKind.group;
    final isPeerOnline = isDirect &&
        (livePeerPresence?.isOnline ??
            chat?.isOnline ??
            peerProfile?.isOnline ??
            false);
    final lastSeenAt = latestTimestamp([
      livePeerPresence?.lastSeenAt,
      chat?.lastSeenAt,
      peerProfile?.lastSeenAt,
    ]);

    String? headerSubtitle;
    if (isPeerTyping) {
      headerSubtitle = 'печатает...';
    } else if (isPeerOnline) {
      headerSubtitle = 'в сети';
    } else if (isDirect && lastSeenAt != null) {
      headerSubtitle = 'был(а) в ${formatShortTime(lastSeenAt)}';
    } else if (!isDirect && chatInfo != null && chatInfo.memberCount > 0) {
      headerSubtitle = 'Участников: ${chatInfo.memberCount}';
    } else if (chat?.twinEnabled == true) {
      headerSubtitle = 'Цифровой двойник активен';
    }

    final rawMessages =
        messagesAsync.asData?.value ?? const <rust.MessageDto>[];
    String? latestIncomingText;
    for (final m in rawMessages.reversed) {
      if (currentUserId != null && m.senderId == currentUserId) continue;
      final candidate = (m.text?.trim().isNotEmpty == true)
          ? m.text!.trim()
          : m.transcript?.trim();
      if (candidate != null && candidate.isNotEmpty) {
        latestIncomingText = candidate;
        break;
      }
    }
    final contextWhisper = matchContextWhisper(
      latestIncomingText: latestIncomingText,
      memories: chatInfo?.memories ?? const <rust.MemoryItemDto>[],
      dismissedMemoryIds: _dismissedWhisperMemoryIds,
    );
    final threadChips = buildThreadChips(
      knownThreads: knownThreads,
      messages: rawMessages,
    );
    // Reset active thread filter back to "Все" if the selected thread was pruned/emptied.
    final activeSelectedThreadId = _selectedThreadId != null &&
            threadChips.any((t) => t.id == _selectedThreadId)
        ? _selectedThreadId
        : null;
    if (_selectedThreadId != null && activeSelectedThreadId == null) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted && _selectedThreadId != null) {
          setState(() => _selectedThreadId = null);
        }
      });
    }
    final chatTitle = chat?.title ?? 'Чат';
    final uiMessages = mapMessagesForChatScreen(
      chronologicalMessages: rawMessages,
      currentUserId: currentUserId,
      threads: threadChips,
      peerDisplayName: peerProfile?.displayName ?? peerProfile?.firstName ?? chatTitle,
      playingMessageId: voiceState.playingMessageId,
      isAudioPlaying: voiceState.isPlaying,
      playbackPosition: voiceState.playbackPosition,
      playbackDuration: voiceState.playbackDuration,
    );

    final twinSettings = ref.watch(twinSettingsProvider).asData?.value;
    final isTwinActive = chat?.twinEnabled ?? false;
    final enablePredictiveGhostText = isTwinActive &&
        (twinSettings?.enabled ?? false) &&
        ((twinSettings?.ghostTextEnabled ?? false) ||
            twinSettings?.mode == rust.TwinMode.suggest);

    return ChatScreen(
      chatTitle: chatTitle,
      chatSubtitle: headerSubtitle,
      isPeerOnline: isPeerOnline,
      isPeerTyping: isPeerTyping,
      avatarUrl: chat?.avatarUrl,
      initials: computeInitials(chatTitle),
      messages: uiMessages,
      threads: threadChips,
      isTwinActive: isTwinActive,
      isMuted: chat?.isMuted ?? false,
      selectedThreadId: activeSelectedThreadId,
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
              try {
                final info =
                    await ref.read(chatInfoProvider(widget.chatId).future);
                final peerId = info.peerProfile?.id;
                if (peerId != null) {
                  await ref
                      .read(twinAndFraudProvider.notifier)
                      .blockUser(peerId, chatId: widget.chatId);
                } else {
                  await ref
                      .read(twinAndFraudProvider.notifier)
                      .dismissAlert(activeAlert.id);
                }
                _showErrorSnackBar('Пользователь заблокирован');
              } catch (e) {
                _showErrorSnackBar(
                  'Не удалось заблокировать пользователя: ${formatUserError(e)}',
                );
              }
            },
      isBlocked: (chat?.isBlocked ?? false) ||
          (peerProfile != null &&
              ref.watch(
                twinAndFraudProvider.select(
                  (s) => s.blockedUserIds.any(
                    (id) =>
                        id.uuid.toLowerCase() ==
                        peerProfile.id.uuid.toLowerCase(),
                  ),
                ),
              )),
      onUnblockUser: peerProfile == null
          ? null
          : () async {
              try {
                await ref
                    .read(twinAndFraudProvider.notifier)
                    .unblockUser(peerProfile.id, chatId: widget.chatId);
                _showErrorSnackBar('Пользователь разблокирован');
              } catch (e) {
                _showErrorSnackBar(
                  'Не удалось разблокировать пользователя: ${formatUserError(e)}',
                );
              }
            },
      ghostText: ghostText,
      onGhostTextAccepted: (accepted) {
        _observedServerDraft ??= ghostText ?? accepted;
        _acceptedServerDraft = accepted;
      },
      onGhostTextDismissed: () {
        final draft = _observedServerDraft ?? ghostText;
        _observedServerDraft = null;
        _acceptedServerDraft = null;
        final notifier = ref.read(twinAndFraudProvider.notifier);
        notifier.consumeDraft(widget.chatId);
        if (draft != null && draft.trim().isNotEmpty) {
          notifier.submitFeedback(
            chatId: widget.chatId,
            suggestedText: draft,
            outcome: rust.TwinFeedbackOutcome.dismissed,
          );
        }
      },
      onTextChanged: _handleComposerTextChanged,
      onRequestLocalCompletion: _handleRequestLocalCompletion,
      onRequestServerSuggestion: _handleRequestServerSuggestion,
      onPredictiveServerSuggestion: (prefix) =>
          _handleRequestServerSuggestion(prefix, silent: true),
      enablePredictiveGhostText: enablePredictiveGhostText,
      twinNeedsOwnerReason: twinNeedsOwnerReason,
      onDismissNeedsOwner: () => unawaited(
        ref.read(twinAndFraudProvider.notifier).dismissNeedsOwner(widget.chatId),
      ),
      contextWhisperText: contextWhisper?.content,
      onDismissContextWhisper: contextWhisper == null
          ? null
          : () => setState(
                () => _dismissedWhisperMemoryIds.add(contextWhisper.id.uuid),
              ),
      unreadCount: chat?.unreadCount ?? 0,
      catchupBullets: _catchupBullets,
      isLoadingCatchup: _isLoadingCatchup,
      onRequestCatchup: _handleRequestCatchup,
      onDismissCatchup: () => setState(() => _catchupBullets = null),
      onSendText: (text) => _sendWithOptionalReply(
        query: query,
        text: text,
        ghostText: ghostText,
        replyToMessageId: null,
      ),
      onSendTextWithReply: (text, replyToMessageId) => _sendWithOptionalReply(
        query: query,
        text: text,
        ghostText: ghostText,
        replyToMessageId: replyToMessageId,
      ),
      onEditMessage: (messageId, newText) {
        unawaited(
          ref
              .read(chatMessagesProvider(query).notifier)
              .editMessage(
                messageId: UuidValue.fromString(messageId),
                text: newText,
              )
              .catchError((e) {
            _showErrorSnackBar('Не удалось отредактировать сообщение: $e');
            return rawMessages.first;
          }),
        );
      },
      onDeleteMessages: (messageIds) {
        for (final id in messageIds) {
          unawaited(
            ref
                .read(chatMessagesProvider(query).notifier)
                .deleteMessage(UuidValue.fromString(id))
                .catchError((e) {
              _showErrorSnackBar('Не удалось удалить сообщение: $e');
            }),
          );
        }
      },
      onPinMessageToMemory: (messageId, content) {
        unawaited(
          ref
              .read(searchAndMemoryRepositoryProvider)
              .pinMemory(
                chatId: widget.chatId,
                content: content,
                sourceMessageId: UuidValue.fromString(messageId),
                visibility: rust.MemoryVisibility.chatOnly,
              )
              .then((_) {
            _showErrorSnackBar('Сохранено в Память чата');
          }).catchError((e) {
            _showErrorSnackBar('Не удалось сохранить в Память: $e');
          }),
        );
      },
      onClearMessageThread: (messageId) {
        unawaited(
          ref
              .read(chatMessagesProvider(query).notifier)
              .clearMessageThread(UuidValue.fromString(messageId))
              .then((_) {
            _showErrorSnackBar('Тег темы убран');
          }).catchError((e) {
            _showErrorSnackBar('Не удалось убрать тег темы: $e');
          }),
        );
      },
      onVoiceRecorded: (_) {},
      onStartVoiceRecording: _handleStartVoiceRecording,
      onStopVoiceRecording: (elapsed) =>
          _handleStopVoiceRecording(query, elapsed),
      onCancelVoiceRecording: _handleCancelVoiceRecording,
      onToggleVoicePlay: (messageId) =>
          _handleToggleVoicePlay(rawMessages, messageId),
      onSeekVoice: (messageId, fraction) =>
          ref.read(voiceMediaProvider.notifier).seekToFraction(
                messageId,
                fraction,
              ),
      onTranscribeVoice: (messageId) => _handleTranscribeVoice(query, messageId),
      transcribingMessageIds: voiceTranscriptionState.inProgressIds,
      transcriptionErrorsByMessageId: voiceTranscriptionState.errorByMessageId,
      voicePlaybackSpeed: voiceState.playbackSpeed,
      onCycleVoiceSpeed: () =>
          ref.read(voiceMediaProvider.notifier).cyclePlaybackSpeed(),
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
          case ChatHeaderMenuAction.catchup:
            await _handleRequestCatchup();
          case ChatHeaderMenuAction.notifications:
            break;
        }
      },
    );
  }

  void _sendWithOptionalReply({
    required ChatMessagesQuery query,
    required String text,
    required String? ghostText,
    required String? replyToMessageId,
  }) {
    _stopTypingImmediately();
    final draft = _observedServerDraft ?? ghostText;
    final wasAccepted = _acceptedServerDraft != null;
    _observedServerDraft = null;
    _acceptedServerDraft = null;
    final twinNotifier = ref.read(twinAndFraudProvider.notifier);
    twinNotifier.consumeDraft(widget.chatId);
    twinNotifier.clearNeedsOwner(widget.chatId);
    if (draft != null && draft.trim().isNotEmpty) {
      final outcome = classifyTwinFeedback(
        serverDraft: draft,
        sentText: text,
        wasAccepted: wasAccepted,
      );
      twinNotifier.submitFeedback(
        chatId: widget.chatId,
        suggestedText: draft,
        actualText: text.trim(),
        outcome: outcome,
      );
    }
    unawaited(
      ref
          .read(chatMessagesProvider(query).notifier)
          .sendText(
            text: text,
            replyToId: replyToMessageId != null
                ? UuidValue.fromString(replyToMessageId)
                : null,
          )
          .catchError((_) {}),
    );
  }
}
