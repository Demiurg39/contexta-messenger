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
  toggleTwin,
  clearHistory,
  deleteChat,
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
    this.twinNeedsOwnerReason,
    this.onDismissNeedsOwner,
    this.onToggleVoicePlay,
    this.onSeekVoice,
    this.onTranscribeVoice,
    this.transcribingMessageIds = const <String>{},
    this.voicePlaybackSpeed = 1.0,
    this.onCycleVoiceSpeed,
    this.onStartVoiceRecording,
    this.onStopVoiceRecording,
    this.onCancelVoiceRecording,
    this.onOpenProfile,
    this.onBack,
    this.onMenuAction,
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
  final String? twinNeedsOwnerReason;
  final VoidCallback? onDismissNeedsOwner;

  final ValueChanged<String>? onToggleVoicePlay;
  final void Function(String messageId, double fraction)? onSeekVoice;
  final ValueChanged<String>? onTranscribeVoice;
  final Set<String> transcribingMessageIds;
  final double voicePlaybackSpeed;
  final VoidCallback? onCycleVoiceSpeed;
  final Future<bool> Function()? onStartVoiceRecording;
  final Future<void> Function(Duration elapsed)? onStopVoiceRecording;
  final Future<void> Function()? onCancelVoiceRecording;

  final VoidCallback? onOpenProfile;
  final VoidCallback? onBack;
  final ValueChanged<ChatHeaderMenuAction>? onMenuAction;
  final bool showBackButton;

  @override
  State<ChatScreen> createState() => _ChatScreenState();
}

class _ChatScreenState extends State<ChatScreen> {
  String? _localSelectedThreadId;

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

    return Scaffold(
      appBar: AppBar(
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
          Expanded(
            child: visibleMessages.isEmpty
                ? _buildEmptyFeed(context)
                : ListView.builder(
              reverse: true,
              padding: const EdgeInsets.symmetric(vertical: AppSpacing.xs),
              itemCount: visibleMessages.length,
              itemBuilder: (context, index) {
                final msg = visibleMessages[index];
                return MessageBubble(
                  message: msg,
                  onTapThreadTag: (threadId) {
                    _handleSelectThread(threadId);
                    widget.onTapThreadMessage?.call(msg.id);
                  },
                  onToggleVoicePlay: widget.onToggleVoicePlay == null
                      ? null
                      : () => widget.onToggleVoicePlay!(msg.id),
                  onSeekVoice: widget.onSeekVoice == null
                      ? null
                      : (fraction) =>
                      widget.onSeekVoice!(msg.id, fraction),
                  onTranscribeVoice: widget.onTranscribeVoice == null
                      ? null
                      : () => widget.onTranscribeVoice!(msg.id),
                  isTranscribingVoice:
                      widget.transcribingMessageIds.contains(msg.id),
                  voicePlaybackSpeed: widget.voicePlaybackSpeed,
                  onCycleVoiceSpeed: widget.onCycleVoiceSpeed,
                );
              },
            ),
          ),
          if (widget.twinNeedsOwnerReason != null &&
              widget.twinNeedsOwnerReason!.isNotEmpty)
            Container(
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
                      'Двойник просит ваш ответ: ${widget.twinNeedsOwnerReason}',
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                      style: textTheme.bodySmall?.copyWith(
                        color: ext.twinBadgeFg,
                      ),
                    ),
                  ),
                  if (widget.onDismissNeedsOwner != null)
                    IconButton(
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
          Container(
            decoration: BoxDecoration(
              color: scheme.surface,
              border: Border(
                top: BorderSide(color: ext.hairlineBorder),
              ),
            ),
            child: ChatInputBar(
              onSendText: widget.onSendText,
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
            ),
          ),
        ],
      ),
    );
  }
}