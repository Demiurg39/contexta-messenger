import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../models/ui_models.dart';
import '../../theme/app_tokens.dart';
import '../../theme/messenger_theme_ext.dart';
import '../../widgets/antifraud_banner.dart';
import '../../widgets/chat_input_bar.dart';
import '../../widgets/message_bubble.dart';
import '../../widgets/thread_filter_bar.dart';

enum ChatHeaderMenuAction {
  notifications,
  search,
  catchup,
  toggleTwin,
  clearHistory,
  deleteChat,
}

enum _MessageContextAction {
  reply,
  copy,
  edit,
  delete,
  select,
  pinMemory,
  clearThread,
}

class ChatScreen extends StatefulWidget {
  const ChatScreen({
    super.key,
    required this.chatTitle,
    required this.messages,
    required this.threads,
    required this.onSendText,
    required this.onVoiceRecorded,
    this.chatSubtitle,
    this.isPeerOnline = false,
    this.isPeerTyping = false,
    this.avatarUrl,
    this.initials = '',
    this.isTwinActive = false,
    this.isMuted = false,
    this.selectedThreadId,
    this.onSelectThread,
    this.onTapThreadMessage,
    this.fraudAlert,
    this.onBlockFraud,
    this.onDismissFraud,
    this.ghostText,
    this.onGhostTextAccepted,
    this.onGhostTextDismissed,
    this.onTextChanged,
    this.onRequestLocalCompletion,
    this.onRequestServerSuggestion,
    this.onPredictiveServerSuggestion,
    this.enablePredictiveGhostText = false,
    this.twinNeedsOwnerReason,
    this.onDismissNeedsOwner,
    this.contextWhisperText,
    this.onDismissContextWhisper,
    this.unreadCount = 0,
    this.catchupBullets,
    this.isLoadingCatchup = false,
    this.onRequestCatchup,
    this.onDismissCatchup,
    this.onToggleVoicePlay,
    this.onSeekVoice,
    this.onTranscribeVoice,
    this.transcribingMessageIds = const <String>{},
    this.transcriptionErrorsByMessageId = const <String, String>{},
    this.voicePlaybackSpeed = 1.0,
    this.onCycleVoiceSpeed,
    this.onStartVoiceRecording,
    this.onStopVoiceRecording,
    this.onCancelVoiceRecording,
    this.onOpenProfile,
    this.onBack,
    this.onMenuAction,
    this.onSendTextWithReply,
    this.onEditMessage,
    this.onDeleteMessages,
    this.onPinMessageToMemory,
    this.onClearMessageThread,
    this.isBlocked = false,
    this.onUnblockUser,
    this.showBackButton = true,
  });

  final String chatTitle;
  final String? chatSubtitle;
  final bool isPeerOnline;
  final bool isPeerTyping;
  final String? avatarUrl;
  final String initials;
  final List<ChatMessageItemModel> messages;
  final List<ChatThreadChip> threads;
  final ValueChanged<String> onSendText;
  final ValueChanged<Duration> onVoiceRecorded;

  final bool isTwinActive;
  final bool isMuted;
  final String? selectedThreadId;
  final ValueChanged<String?>? onSelectThread;
  final ValueChanged<String>? onTapThreadMessage;

  final FraudAlertModel? fraudAlert;
  final VoidCallback? onBlockFraud;
  final VoidCallback? onDismissFraud;

  final String? ghostText;
  final ValueChanged<String>? onGhostTextAccepted;
  final VoidCallback? onGhostTextDismissed;
  final ValueChanged<String>? onTextChanged;
  final Future<String?> Function(String prefix)? onRequestLocalCompletion;
  final Future<String?> Function(String draftPrefix)? onRequestServerSuggestion;
  final Future<String?> Function(String draftPrefix)?
      onPredictiveServerSuggestion;
  final bool enablePredictiveGhostText;
  final String? twinNeedsOwnerReason;
  final VoidCallback? onDismissNeedsOwner;
  final String? contextWhisperText;
  final VoidCallback? onDismissContextWhisper;
  final int unreadCount;
  final List<String>? catchupBullets;
  final bool isLoadingCatchup;
  final VoidCallback? onRequestCatchup;
  final VoidCallback? onDismissCatchup;

  final ValueChanged<String>? onToggleVoicePlay;
  final void Function(String messageId, double fraction)? onSeekVoice;
  final ValueChanged<String>? onTranscribeVoice;
  final Set<String> transcribingMessageIds;
  final Map<String, String> transcriptionErrorsByMessageId;
  final double voicePlaybackSpeed;
  final VoidCallback? onCycleVoiceSpeed;
  final Future<bool> Function()? onStartVoiceRecording;
  final Future<void> Function(Duration elapsed)? onStopVoiceRecording;
  final Future<void> Function()? onCancelVoiceRecording;

  final VoidCallback? onOpenProfile;
  final VoidCallback? onBack;
  final ValueChanged<ChatHeaderMenuAction>? onMenuAction;
  final void Function(String text, String? replyToMessageId)?
      onSendTextWithReply;
  final void Function(String messageId, String newText)? onEditMessage;
  final void Function(List<String> messageIds)? onDeleteMessages;
  final void Function(String messageId, String content)? onPinMessageToMemory;
  final ValueChanged<String>? onClearMessageThread;
  final bool isBlocked;
  final VoidCallback? onUnblockUser;
  final bool showBackButton;

  @override
  State<ChatScreen> createState() => _ChatScreenState();
}

class _ChatScreenState extends State<ChatScreen> {
  String? _localSelectedThreadId;
  ReplyPreviewModel? _replyingTo;
  EditingMessageModel? _editingMessage;
  final Set<String> _selectedMessageIds = <String>{};
  final Map<String, GlobalKey> _messageKeys = <String, GlobalKey>{};
  String? _highlightedMessageId;
  Timer? _highlightTimer;

  bool get _isSelectionMode => _selectedMessageIds.isNotEmpty;

  @override
  void dispose() {
    _highlightTimer?.cancel();
    super.dispose();
  }

  GlobalKey _keyForMessage(String id) =>
      _messageKeys.putIfAbsent(id, GlobalKey.new);

  String? _copyableContent(ChatMessageItemModel msg) {
    final t = msg.text?.trim();
    if (t != null && t.isNotEmpty) return t;
    final tr = msg.voice?.transcript?.trim();
    if (tr != null && tr.isNotEmpty) return tr;
    return null;
  }

  String _snippetForReply(ChatMessageItemModel msg) {
    final t = msg.text?.trim();
    if (t != null && t.isNotEmpty) return t;
    if (msg.voice != null) {
      final tr = msg.voice!.transcript?.trim();
      return (tr != null && tr.isNotEmpty) ? '🎤 $tr' : '🎤 Голосовое сообщение';
    }
    return msg.attachmentName ?? 'Сообщение';
  }

  void _toggleSelectMessage(String messageId) {
    setState(() {
      if (!_selectedMessageIds.add(messageId)) {
        _selectedMessageIds.remove(messageId);
      }
    });
  }

  void _clearSelection() {
    if (_selectedMessageIds.isEmpty) return;
    setState(() => _selectedMessageIds.clear());
  }

  Future<void> _copySelectedMessages() async {
    final selected = widget.messages
        .where((m) => _selectedMessageIds.contains(m.id))
        .toList()
        .reversed;
    final lines = <String>[];
    for (final msg in selected) {
      final content = _copyableContent(msg);
      if (content != null) lines.add(content);
    }
    if (lines.isNotEmpty) {
      await Clipboard.setData(ClipboardData(text: lines.join('\n')));
      if (mounted) {
        ScaffoldMessenger.of(context)
          ..hideCurrentSnackBar()
          ..showSnackBar(
            SnackBar(
              content: Text(
                lines.length == 1
                    ? 'Скопировано в буфер обмена'
                    : 'Скопировано сообщений: ${lines.length}',
              ),
            ),
          );
      }
    }
    _clearSelection();
  }

  void _deleteSelectedOwnMessages() {
    final ownIds = widget.messages
        .where((m) => _selectedMessageIds.contains(m.id) && m.isOutgoing)
        .map((m) => m.id)
        .toList();
    if (ownIds.isNotEmpty) {
      widget.onDeleteMessages?.call(ownIds);
    }
    _clearSelection();
  }

  void _scrollToMessage(String targetId) {
    final key = _messageKeys[targetId];
    final targetCtx = key?.currentContext;
    if (targetCtx != null) {
      Scrollable.ensureVisible(
        targetCtx,
        duration: const Duration(milliseconds: 280),
        alignment: 0.4,
      );
    }
    _highlightTimer?.cancel();
    setState(() => _highlightedMessageId = targetId);
    _highlightTimer = Timer(const Duration(milliseconds: 1200), () {
      if (mounted) {
        setState(() => _highlightedMessageId = null);
      }
    });
  }

  Future<void> _showMessageContextMenu(
    BuildContext itemContext,
    ChatMessageItemModel msg, {
    Offset? globalPosition,
  }) async {
    if (_isSelectionMode) {
      _toggleSelectMessage(msg.id);
      return;
    }

    final overlay =
        Overlay.of(context).context.findRenderObject() as RenderBox?;
    if (overlay == null) return;

    final Offset anchor;
    if (globalPosition != null) {
      anchor = globalPosition;
    } else {
      final box = itemContext.findRenderObject() as RenderBox?;
      if (box != null) {
        anchor = box.localToGlobal(box.size.center(Offset.zero));
      } else {
        anchor = overlay.size.center(Offset.zero);
      }
    }

    final copyText = _copyableContent(msg);
    final canEdit = msg.isOutgoing &&
        msg.voice == null &&
        (msg.text?.trim().isNotEmpty ?? false);
    final scheme = Theme.of(context).colorScheme;

    final items = <PopupMenuEntry<_MessageContextAction>>[
      const PopupMenuItem(
        value: _MessageContextAction.reply,
        child: Row(
          children: [
            Icon(Icons.reply_rounded, size: 18),
            SizedBox(width: AppSpacing.sm),
            Text('Ответить'),
          ],
        ),
      ),
      if (copyText != null)
        const PopupMenuItem(
          value: _MessageContextAction.copy,
          child: Row(
            children: [
              Icon(Icons.copy_rounded, size: 18),
              SizedBox(width: AppSpacing.sm),
              Text('Копировать'),
            ],
          ),
        ),
      if (canEdit)
        const PopupMenuItem(
          value: _MessageContextAction.edit,
          child: Row(
            children: [
              Icon(Icons.edit_outlined, size: 18),
              SizedBox(width: AppSpacing.sm),
              Text('Редактировать'),
            ],
          ),
        ),
      const PopupMenuItem(
        value: _MessageContextAction.select,
        child: Row(
          children: [
            Icon(Icons.checklist_rounded, size: 18),
            SizedBox(width: AppSpacing.sm),
            Text('Выделить'),
          ],
        ),
      ),
      if (copyText != null)
        const PopupMenuItem(
          value: _MessageContextAction.pinMemory,
          child: Row(
            children: [
              Icon(Icons.bookmark_add_outlined, size: 18),
              SizedBox(width: AppSpacing.sm),
              Flexible(
                child: Text(
                  'Сохранить в Память чата',
                  overflow: TextOverflow.ellipsis,
                ),
              ),
            ],
          ),
        ),
      if (msg.threadId != null)
        const PopupMenuItem(
          value: _MessageContextAction.clearThread,
          child: Row(
            children: [
              Icon(Icons.label_off_outlined, size: 18),
              SizedBox(width: AppSpacing.sm),
              Flexible(
                child: Text(
                  'Убрать тег темы',
                  overflow: TextOverflow.ellipsis,
                ),
              ),
            ],
          ),
        ),
      if (msg.isOutgoing) ...[
        const PopupMenuDivider(),
        PopupMenuItem(
          value: _MessageContextAction.delete,
          child: Row(
            children: [
              Icon(Icons.delete_outline_rounded, size: 18, color: scheme.error),
              const SizedBox(width: AppSpacing.sm),
              Text('Удалить', style: TextStyle(color: scheme.error)),
            ],
          ),
        ),
      ],
    ];

    final chosen = await showMenu<_MessageContextAction>(
      context: context,
      position: RelativeRect.fromRect(
        Rect.fromLTWH(anchor.dx, anchor.dy, 1, 1),
        Offset.zero & overlay.size,
      ),
      items: items,
    );
    if (!mounted || chosen == null) return;

    switch (chosen) {
      case _MessageContextAction.reply:
        setState(() {
          _editingMessage = null;
          _replyingTo = ReplyPreviewModel(
            messageId: msg.id,
            senderLabel: msg.isOutgoing
                ? 'Вы'
                : (msg.senderName?.trim().isNotEmpty == true
                    ? msg.senderName!.trim()
                    : widget.chatTitle),
            snippet: _snippetForReply(msg),
          );
        });
      case _MessageContextAction.copy:
        if (copyText != null) {
          await Clipboard.setData(ClipboardData(text: copyText));
          if (mounted) {
            ScaffoldMessenger.of(context)
              ..hideCurrentSnackBar()
              ..showSnackBar(
                const SnackBar(content: Text('Скопировано в буфер обмена')),
              );
          }
        }
      case _MessageContextAction.edit:
        if (canEdit) {
          setState(() {
            _replyingTo = null;
            _editingMessage = EditingMessageModel(
              messageId: msg.id,
              originalText: msg.text!,
            );
          });
        }
      case _MessageContextAction.delete:
        if (msg.isOutgoing) {
          widget.onDeleteMessages?.call([msg.id]);
        }
      case _MessageContextAction.select:
        _toggleSelectMessage(msg.id);
      case _MessageContextAction.pinMemory:
        if (copyText != null) {
          widget.onPinMessageToMemory?.call(msg.id, copyText);
        }
      case _MessageContextAction.clearThread:
        if (msg.threadId != null) {
          widget.onClearMessageThread?.call(msg.id);
        }
    }
  }

  String? get _activeThreadId => widget.onSelectThread != null
      ? widget.selectedThreadId
      : _localSelectedThreadId;

  void _handleSelectThread(String? threadId) {
    if (widget.onSelectThread != null) {
      widget.onSelectThread!(threadId);
    } else {
      setState(() => _localSelectedThreadId = threadId);
    }
  }

  String _computedInitials() {
    if (widget.initials.trim().isNotEmpty) return widget.initials.trim();
    final parts = widget.chatTitle
        .trim()
        .split(RegExp(r'\s+'))
        .where((p) => p.isNotEmpty)
        .toList();
    if (parts.isEmpty) return '?';
    if (parts.length == 1) return parts.first.characters.take(2).toString();
    return '${parts.first.characters.first}${parts.last.characters.first}'
        .toUpperCase();
  }

  List<ChatMessageItemModel> _filteredMessages() {
    final threadId = _activeThreadId;
    if (threadId == null || threadId.isEmpty) return widget.messages;
    return widget.messages.where((m) => m.threadId == threadId).toList();
  }

  Widget _buildEmptyFeed(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final textTheme = Theme.of(context).textTheme;
    final isThreadFiltered =
        _activeThreadId != null && _activeThreadId!.isNotEmpty;

    return Center(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 280),
        child: Padding(
          padding: const EdgeInsets.all(AppSpacing.lg),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              Icon(
                isThreadFiltered
                    ? Icons.forum_outlined
                    : Icons.chat_bubble_outline_rounded,
                size: 28,
                color: scheme.onSurfaceVariant,
              ),
              const SizedBox(height: AppSpacing.sm),
              Text(
                isThreadFiltered
                    ? 'В этой ветке пока нет сообщений'
                    : 'Сообщений пока нет',
                textAlign: TextAlign.center,
                style: textTheme.titleSmall,
              ),
              const SizedBox(height: 4),
              Text(
                isThreadFiltered
                    ? 'Выберите другую ветку сверху или вернитесь ко всей переписке.'
                    : 'Напишите первое сообщение в поле ниже.',
                textAlign: TextAlign.center,
                style: textTheme.bodySmall,
              ),
              if (isThreadFiltered) ...[
                const SizedBox(height: AppSpacing.md),
                OutlinedButton(
                  onPressed: () => _handleSelectThread(null),
                  child: const Text('Показать все'),
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final textTheme = Theme.of(context).textTheme;
    final ext = context.messengerExt;

    final visibleMessages = _filteredMessages();
    final hasOwnSelected = widget.messages.any(
      (m) => _selectedMessageIds.contains(m.id) && m.isOutgoing,
    );

    return Scaffold(
      appBar: _isSelectionMode
          ? AppBar(
              leading: IconButton(
                key: const Key('message_selection_cancel'),
                onPressed: _clearSelection,
                icon: const Icon(Icons.close_rounded),
                tooltip: 'Отменить выбор',
              ),
              title: Text('Выбрано: ${_selectedMessageIds.length}'),
              actions: [
                IconButton(
                  key: const Key('message_selection_copy'),
                  onPressed: _copySelectedMessages,
                  icon: const Icon(Icons.copy_rounded),
                  tooltip: 'Копировать выбранные',
                ),
                if (hasOwnSelected && widget.onDeleteMessages != null)
                  IconButton(
                    key: const Key('message_selection_delete'),
                    onPressed: _deleteSelectedOwnMessages,
                    icon: Icon(
                      Icons.delete_outline_rounded,
                      color: scheme.error,
                    ),
                    tooltip: 'Удалить свои выбранные',
                  ),
              ],
              bottom: PreferredSize(
                preferredSize: const Size.fromHeight(1),
                child: Divider(height: 1, color: ext.hairlineBorder),
              ),
            )
          : AppBar(
        automaticallyImplyLeading: false,
        titleSpacing: widget.showBackButton ? 0 : AppSpacing.md,
        leading: widget.showBackButton
            ? IconButton(
          onPressed:
          widget.onBack ?? () => Navigator.of(context).maybePop(),
          icon: const Icon(Icons.arrow_back_rounded),
          tooltip: 'Назад',
        )
            : null,
        title: InkWell(
          onTap: widget.onOpenProfile,
          borderRadius: AppRadii.chipRadius,
          child: Padding(
            padding: const EdgeInsets.symmetric(
              horizontal: AppSpacing.xs,
              vertical: AppSpacing.xxs,
            ),
            child: Row(
              children: [
                CircleAvatar(
                  radius: 18,
                  backgroundColor: scheme.secondaryContainer,
                  foregroundColor: scheme.onSecondaryContainer,
                  backgroundImage:
                  widget.avatarUrl != null && widget.avatarUrl!.isNotEmpty
                      ? NetworkImage(widget.avatarUrl!)
                      : null,
                  child: widget.avatarUrl == null || widget.avatarUrl!.isEmpty
                      ? Text(
                    _computedInitials(),
                    style: textTheme.labelMedium?.copyWith(
                      color: scheme.onSecondaryContainer,
                      fontWeight: FontWeight.w700,
                    ),
                  )
                      : null,
                ),
                const SizedBox(width: AppSpacing.sm),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Row(
                        children: [
                          Flexible(
                            child: Text(
                              widget.chatTitle,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: textTheme.titleSmall,
                            ),
                          ),
                          if (widget.isTwinActive) ...[
                            const SizedBox(width: 5),
                            Icon(
                              Icons.auto_awesome_rounded,
                              size: 14,
                              color: ext.twinIndicator,
                            ),
                          ],
                        ],
                      ),
                      if (widget.isPeerTyping)
                        Text(
                          'печатает...',
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: textTheme.labelSmall?.copyWith(
                            color: scheme.primary,
                            fontWeight: FontWeight.w500,
                            fontStyle: FontStyle.italic,
                          ),
                        )
                      else if (widget.isPeerOnline)
                        Row(
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            Container(
                              width: 8,
                              height: 8,
                              decoration: const BoxDecoration(
                                color: Color(0xFF22C55E),
                                shape: BoxShape.circle,
                              ),
                            ),
                            const SizedBox(width: 5),
                            Flexible(
                              child: Text(
                                widget.chatSubtitle ?? 'в сети',
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: textTheme.labelSmall?.copyWith(
                                  color: const Color(0xFF16A34A),
                                  fontWeight: FontWeight.w500,
                                ),
                              ),
                            ),
                          ],
                        )
                      else if (widget.chatSubtitle != null &&
                          widget.chatSubtitle!.isNotEmpty)
                        Text(
                          widget.chatSubtitle!,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: textTheme.labelSmall,
                        ),
                    ],
                  ),
                ),
              ],
            ),
          ),
        ),
        actions: [
          PopupMenuButton<ChatHeaderMenuAction>(
            icon: const Icon(Icons.more_vert_rounded),
            tooltip: 'Меню чата',
            onSelected: (action) => widget.onMenuAction?.call(action),
            itemBuilder: (context) => [
              PopupMenuItem(
                value: ChatHeaderMenuAction.notifications,
                child: Row(
                  children: [
                    Icon(
                      widget.isMuted
                          ? Icons.notifications_active_outlined
                          : Icons.notifications_off_outlined,
                      size: 18,
                    ),
                    const SizedBox(width: AppSpacing.sm),
                    Text(
                      widget.isMuted ? 'Включить уведомления' : 'Уведомления',
                    ),
                  ],
                ),
              ),
              const PopupMenuItem(
                value: ChatHeaderMenuAction.search,
                child: Row(
                  children: [
                    Icon(Icons.search_rounded, size: 18),
                    SizedBox(width: AppSpacing.sm),
                    Text('Поиск'),
                  ],
                ),
              ),
              const PopupMenuItem(
                key: Key('chat_menu_catchup'),
                value: ChatHeaderMenuAction.catchup,
                child: Row(
                  children: [
                    Icon(Icons.auto_awesome_motion_rounded, size: 18),
                    SizedBox(width: AppSpacing.sm),
                    Text('Сводка чата'),
                  ],
                ),
              ),
              PopupMenuItem(
                key: const Key('chat_menu_twin_toggle'),
                value: ChatHeaderMenuAction.toggleTwin,
                child: Row(
                  children: [
                    Icon(
                      widget.isTwinActive
                          ? Icons.auto_awesome_rounded
                          : Icons.auto_awesome_outlined,
                      size: 18,
                      color: widget.isTwinActive ? ext.twinIndicator : null,
                    ),
                    const SizedBox(width: AppSpacing.sm),
                    Expanded(
                      child: Text(
                        widget.isTwinActive
                            ? 'Выключить цифрового двойника'
                            : 'Включить цифрового двойника',
                      ),
                    ),
                  ],
                ),
              ),
              const PopupMenuDivider(),
              const PopupMenuItem(
                value: ChatHeaderMenuAction.clearHistory,
                child: Row(
                  children: [
                    Icon(Icons.cleaning_services_outlined, size: 18),
                    SizedBox(width: AppSpacing.sm),
                    Text('Очистить историю'),
                  ],
                ),
              ),
              PopupMenuItem(
                value: ChatHeaderMenuAction.deleteChat,
                child: Row(
                  children: [
                    Icon(
                      Icons.delete_outline_rounded,
                      size: 18,
                      color: scheme.error,
                    ),
                    const SizedBox(width: AppSpacing.sm),
                    Text(
                      'Удалить чат',
                      style: TextStyle(color: scheme.error),
                    ),
                  ],
                ),
              ),
            ],
          ),
        ],
        bottom: PreferredSize(
          preferredSize: const Size.fromHeight(1),
          child: Divider(height: 1, color: ext.hairlineBorder),
        ),
      ),
      body: Column(
        children: [
          if (widget.fraudAlert != null)
            AntifraudBanner(
              alert: widget.fraudAlert!,
              onBlock: widget.onBlockFraud ?? () {},
              onDismiss: widget.onDismissFraud ?? () {},
            ),
          ThreadFilterBar(
            threads: widget.threads,
            selectedThreadId: _activeThreadId,
            onSelectThread: _handleSelectThread,
          ),
          if (widget.isLoadingCatchup ||
              (widget.catchupBullets != null &&
                  widget.catchupBullets!.isNotEmpty))
            Container(
              key: const Key('chat_catchup_card'),
              width: double.infinity,
              margin: const EdgeInsets.fromLTRB(
                AppSpacing.md,
                AppSpacing.xs,
                AppSpacing.md,
                AppSpacing.xxs,
              ),
              padding: const EdgeInsets.fromLTRB(12, 8, 6, 8),
              decoration: BoxDecoration(
                color: scheme.secondaryContainer.withValues(alpha: 0.55),
                borderRadius: BorderRadius.circular(AppRadii.chip),
                border: Border.all(
                  color: scheme.primary.withValues(alpha: 0.25),
                ),
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                mainAxisSize: MainAxisSize.min,
                children: [
                  Row(
                    children: [
                      Icon(
                        Icons.auto_awesome_motion_rounded,
                        size: 16,
                        color: scheme.primary,
                      ),
                      const SizedBox(width: 6),
                      Expanded(
                        child: Text(
                          widget.isLoadingCatchup
                              ? 'Готовим краткую сводку...'
                              : 'Сводка по чату',
                          style: textTheme.labelMedium?.copyWith(
                            color: scheme.primary,
                            fontWeight: FontWeight.w700,
                          ),
                        ),
                      ),
                      if (widget.isLoadingCatchup)
                        const SizedBox(
                          width: 14,
                          height: 14,
                          child: CircularProgressIndicator(strokeWidth: 2),
                        )
                      else if (widget.onDismissCatchup != null)
                        IconButton(
                          key: const Key('chat_catchup_dismiss'),
                          onPressed: widget.onDismissCatchup,
                          icon: const Icon(Icons.close_rounded, size: 16),
                          padding: EdgeInsets.zero,
                          constraints: const BoxConstraints(
                            minWidth: 26,
                            minHeight: 26,
                          ),
                          visualDensity: VisualDensity.compact,
                        ),
                    ],
                  ),
                  if (!widget.isLoadingCatchup &&
                      widget.catchupBullets != null) ...[
                    const SizedBox(height: 4),
                    for (final bullet in widget.catchupBullets!)
                      Padding(
                        padding: const EdgeInsets.only(bottom: 3),
                        child: Text(
                          '• $bullet',
                          style: textTheme.bodySmall?.copyWith(
                            color: scheme.onSecondaryContainer,
                          ),
                        ),
                      ),
                  ],
                ],
              ),
            )
          else if (widget.unreadCount >= 3 && widget.onRequestCatchup != null)
            Padding(
              padding: const EdgeInsets.fromLTRB(
                AppSpacing.md,
                AppSpacing.xs,
                AppSpacing.md,
                0,
              ),
              child: Align(
                alignment: Alignment.centerLeft,
                child: ActionChip(
                  key: const Key('chat_catchup_button'),
                  avatar: Icon(
                    Icons.auto_awesome_motion_rounded,
                    size: 16,
                    color: scheme.primary,
                  ),
                  label: Text(
                    'Сводка (${widget.unreadCount} непрочит.)',
                    style: textTheme.labelSmall?.copyWith(
                      color: scheme.primary,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                  onPressed: widget.onRequestCatchup,
                ),
              ),
            ),
          Expanded(
            child: visibleMessages.isEmpty
                ? _buildEmptyFeed(context)
                : ListView.builder(
              reverse: true,
              padding: const EdgeInsets.symmetric(vertical: AppSpacing.xs),
              itemCount: visibleMessages.length,
              itemBuilder: (context, index) {
                final msg = visibleMessages[index];
                return KeyedSubtree(
                  key: _keyForMessage(msg.id),
                  child: Builder(
                    builder: (itemContext) => MessageBubble(
                      message: msg,
                      isSelectionMode: _isSelectionMode,
                      isSelected: _selectedMessageIds.contains(msg.id),
                      isHighlighted: _highlightedMessageId == msg.id,
                      onTap: _isSelectionMode
                          ? () => _toggleSelectMessage(msg.id)
                          : null,
                      onLongPress: () =>
                          _showMessageContextMenu(itemContext, msg),
                      onSecondaryTapDown: (details) => _showMessageContextMenu(
                        itemContext,
                        msg,
                        globalPosition: details.globalPosition,
                      ),
                      onTapReplyQuote: msg.replyToId == null
                          ? null
                          : () => _scrollToMessage(msg.replyToId!),
                      onTapThreadTag: (threadId) {
                        _handleSelectThread(threadId);
                        widget.onTapThreadMessage?.call(msg.id);
                      },
                      onToggleVoicePlay: widget.onToggleVoicePlay == null
                          ? null
                          : () => widget.onToggleVoicePlay!(msg.id),
                      onSeekVoice: widget.onSeekVoice == null
                          ? null
                          : (fraction) => widget.onSeekVoice!(msg.id, fraction),
                      onTranscribeVoice: widget.onTranscribeVoice == null
                          ? null
                          : () => widget.onTranscribeVoice!(msg.id),
                      isTranscribingVoice:
                          widget.transcribingMessageIds.contains(msg.id),
                      voiceTranscriptionError:
                          widget.transcriptionErrorsByMessageId[msg.id],
                      voicePlaybackSpeed: widget.voicePlaybackSpeed,
                      onCycleVoiceSpeed: widget.onCycleVoiceSpeed,
                    ),
                  ),
                );
              },
            ),
          ),
          if (widget.twinNeedsOwnerReason != null &&
              widget.twinNeedsOwnerReason!.isNotEmpty)
            Container(
              key: const Key('twin_needs_owner_banner'),
              width: double.infinity,
              padding: const EdgeInsets.symmetric(
                horizontal: AppSpacing.md,
                vertical: AppSpacing.xs,
              ),
              decoration: BoxDecoration(
                color: ext.twinBadgeBg.withValues(alpha: 0.65),
                border: Border(
                  top: BorderSide(color: ext.twinIndicator.withValues(alpha: 0.3)),
                ),
              ),
              child: Row(
                children: [
                  Icon(
                    Icons.info_outline_rounded,
                    size: 16,
                    color: ext.twinIndicator,
                  ),
                  const SizedBox(width: AppSpacing.xs),
                  Expanded(
                    child: Text(
                      'Двойник передал вам вопрос: ${widget.twinNeedsOwnerReason}',
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                      style: textTheme.bodySmall?.copyWith(
                        color: ext.twinBadgeFg,
                      ),
                    ),
                  ),
                  if (widget.onDismissNeedsOwner != null)
                    IconButton(
                      key: const Key('twin_needs_owner_dismiss'),
                      onPressed: widget.onDismissNeedsOwner,
                      icon: const Icon(Icons.close_rounded, size: 16),
                      color: ext.twinBadgeFg,
                      padding: EdgeInsets.zero,
                      constraints: const BoxConstraints(
                        minWidth: 28,
                        minHeight: 28,
                      ),
                      visualDensity: VisualDensity.compact,
                    ),
                ],
              ),
            ),
          if (widget.contextWhisperText != null &&
              widget.contextWhisperText!.isNotEmpty)
            Container(
              key: const Key('context_whisper_pill'),
              width: double.infinity,
              padding: const EdgeInsets.symmetric(
                horizontal: AppSpacing.md,
                vertical: 6,
              ),
              decoration: BoxDecoration(
                color: scheme.tertiaryContainer.withValues(alpha: 0.55),
                border: Border(
                  top: BorderSide(
                    color: scheme.tertiary.withValues(alpha: 0.25),
                  ),
                ),
              ),
              child: Row(
                children: [
                  Expanded(
                    child: Text(
                      '💡 Память: ${widget.contextWhisperText}',
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                      style: textTheme.bodySmall?.copyWith(
                        color: scheme.onTertiaryContainer,
                        fontWeight: FontWeight.w500,
                      ),
                    ),
                  ),
                  if (widget.onDismissContextWhisper != null)
                    IconButton(
                      key: const Key('context_whisper_dismiss'),
                      onPressed: widget.onDismissContextWhisper,
                      icon: const Icon(Icons.close_rounded, size: 16),
                      color: scheme.onTertiaryContainer,
                      padding: EdgeInsets.zero,
                      constraints: const BoxConstraints(
                        minWidth: 26,
                        minHeight: 26,
                      ),
                      visualDensity: VisualDensity.compact,
                    ),
                ],
              ),
            ),
          Container(
            decoration: BoxDecoration(
              color: scheme.surface,
              border: Border(
                top: BorderSide(color: ext.hairlineBorder),
              ),
            ),
            child: widget.isBlocked
                ? SafeArea(
                    top: false,
                    child: Container(
                      key: const Key('blocked_user_bar'),
                      width: double.infinity,
                      padding: const EdgeInsets.symmetric(
                        horizontal: AppSpacing.md,
                        vertical: AppSpacing.sm,
                      ),
                      child: Row(
                        mainAxisAlignment: MainAxisAlignment.center,
                        children: [
                          Icon(
                            Icons.block_rounded,
                            size: 18,
                            color: scheme.error,
                          ),
                          const SizedBox(width: AppSpacing.xs),
                          Text(
                            'Пользователь заблокирован',
                            style: textTheme.bodyMedium?.copyWith(
                              color: scheme.onSurfaceVariant,
                              fontWeight: FontWeight.w500,
                            ),
                          ),
                          if (widget.onUnblockUser != null) ...[
                            const SizedBox(width: AppSpacing.sm),
                            TextButton(
                              key: const Key('unblock_user_button'),
                              onPressed: widget.onUnblockUser,
                              child: const Text('Разблокировать'),
                            ),
                          ],
                        ],
                      ),
                    ),
                  )
                : ChatInputBar(
              onSendText: (text) {
                final replyId = _replyingTo?.messageId;
                if (_replyingTo != null) {
                  setState(() => _replyingTo = null);
                }
                if (widget.onSendTextWithReply != null) {
                  widget.onSendTextWithReply!(text, replyId);
                } else {
                  widget.onSendText(text);
                }
              },
              onVoiceRecorded: widget.onVoiceRecorded,
              onStartVoiceRecording: widget.onStartVoiceRecording,
              onStopVoiceRecording: widget.onStopVoiceRecording,
              onCancelVoiceRecording: widget.onCancelVoiceRecording,
              ghostText: widget.ghostText,
              onGhostTextAccepted: widget.onGhostTextAccepted,
              onGhostTextDismissed: widget.onGhostTextDismissed,
              onTextChanged: widget.onTextChanged,
              onRequestLocalCompletion: widget.onRequestLocalCompletion,
              onRequestServerSuggestion: widget.onRequestServerSuggestion,
              onPredictiveServerSuggestion: widget.onPredictiveServerSuggestion,
              enablePredictiveGhostText: widget.enablePredictiveGhostText,
              replyingTo: _replyingTo,
              onCancelReply: () => setState(() => _replyingTo = null),
              editingMessage: _editingMessage,
              onCancelEdit: () => setState(() => _editingMessage = null),
              onSubmitEdit: (newText) {
                final editing = _editingMessage;
                setState(() => _editingMessage = null);
                if (editing != null) {
                  widget.onEditMessage?.call(editing.messageId, newText);
                }
              },
            ),
          ),
        ],
      ),
    );
  }
}