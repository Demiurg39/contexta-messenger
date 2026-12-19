import 'package:material_ui/material_ui.dart';

import '../models/ui_models.dart';
import '../theme/app_tokens.dart';
import '../theme/messenger_theme_ext.dart';
import '../theme/thread_palette.dart';
import 'voice_message_player.dart';

class MessageBubble extends StatelessWidget {
  const MessageBubble({
    super.key,
    required this.message,
    this.onTapThreadTag,
    this.onToggleVoicePlay,
    this.onSeekVoice,
    this.onTranscribeVoice,
    this.isTranscribingVoice = false,
    this.voiceTranscriptionError,
    this.voicePlaybackSpeed = 1.0,
    this.onCycleVoiceSpeed,
    this.onTap,
    this.onLongPress,
    this.onSecondaryTapDown,
    this.onTapReplyQuote,
    this.isSelectionMode = false,
    this.isSelected = false,
    this.isHighlighted = false,
  });

  final ChatMessageItemModel message;
  final ValueChanged<String>? onTapThreadTag;
  final VoidCallback? onToggleVoicePlay;
  final ValueChanged<double>? onSeekVoice;
  final VoidCallback? onTranscribeVoice;
  final bool isTranscribingVoice;
  final String? voiceTranscriptionError;
  final double voicePlaybackSpeed;
  final VoidCallback? onCycleVoiceSpeed;
  final VoidCallback? onTap;
  final VoidCallback? onLongPress;
  final GestureTapDownCallback? onSecondaryTapDown;
  final VoidCallback? onTapReplyQuote;
  final bool isSelectionMode;
  final bool isSelected;
  final bool isHighlighted;

  BorderRadius _bubbleRadius() {
    const big = Radius.circular(AppRadii.bubble);
    const small = Radius.circular(AppRadii.bubbleTail);

    if (message.isOutgoing) {
      return BorderRadius.only(
        topLeft: big,
        topRight: message.groupWithPrevious ? small : big,
        bottomLeft: big,
        bottomRight: message.groupWithNext ? small : big,
      );
    }

    return BorderRadius.only(
      topLeft: message.groupWithPrevious ? small : big,
      topRight: big,
      bottomLeft: message.groupWithNext ? small : big,
      bottomRight: big,
    );
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final textTheme = Theme.of(context).textTheme;
    final ext = context.messengerExt;
    final isDark = Theme.of(context).brightness == Brightness.dark;

    final isOut = message.isOutgoing;
    final bgColor = isOut ? ext.outgoingBubble : ext.incomingBubble;
    final fgColor = isOut ? ext.onOutgoingBubble : ext.onIncomingBubble;
    final metaColor = fgColor.withValues(alpha: 0.65);

    final threadSpec = message.threadColorIdx != null
        ? ThreadPalette.specAt(message.threadColorIdx!, isDark: isDark)
        : null;

    final topPadding = message.groupWithPrevious ? 2.0 : AppSpacing.xs + 2;
    final bottomPadding = message.groupWithNext ? 2.0 : AppSpacing.xs + 2;

    final bubble = ConstrainedBox(
      constraints: BoxConstraints(
        maxWidth: message.voice != null ? 340 : 520,
      ),
      child: Material(
        color: bgColor,
        shape: RoundedRectangleBorder(
          borderRadius: _bubbleRadius(),
          side: isOut
              ? BorderSide.none
              : BorderSide(color: ext.hairlineBorder),
        ),
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onSecondaryTapDown: onSecondaryTapDown,
          child: InkWell(
            onTap: onTap,
            onLongPress: onLongPress,
            borderRadius: _bubbleRadius(),
            child: Padding(
              padding: const EdgeInsets.fromLTRB(
                AppSpacing.sm + 2,
                AppSpacing.xs + 2,
                AppSpacing.sm + 2,
                AppSpacing.xs + 1,
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                mainAxisSize: MainAxisSize.min,
                children: [
                  if (!isOut &&
                      !message.groupWithPrevious &&
                      message.senderName != null &&
                      message.senderName!.isNotEmpty) ...[
                    Text(
                      message.senderName!,
                      style: textTheme.labelMedium?.copyWith(
                        color: threadSpec?.color ?? scheme.primary,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                    const SizedBox(height: 2),
                  ],
                  if (message.replyToId != null &&
                      message.replyToSnippet != null) ...[
                    GestureDetector(
                      key: Key('reply_quote_${message.id}'),
                      onTap: onTapReplyQuote,
                      child: Container(
                        margin: const EdgeInsets.only(bottom: 6),
                        padding: const EdgeInsets.symmetric(
                          horizontal: 8,
                          vertical: 4,
                        ),
                        decoration: BoxDecoration(
                          color: fgColor.withValues(alpha: 0.08),
                          borderRadius: BorderRadius.circular(8),
                          border: Border(
                            left: BorderSide(
                              color: isOut ? scheme.primary : (threadSpec?.color ?? scheme.primary),
                              width: 3,
                            ),
                          ),
                        ),
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            if (message.replyToSenderName != null &&
                                message.replyToSenderName!.isNotEmpty)
                              Text(
                                message.replyToSenderName!,
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: textTheme.labelSmall?.copyWith(
                                  color: scheme.primary,
                                  fontWeight: FontWeight.w700,
                                ),
                              ),
                            Text(
                              message.replyToSnippet!,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: textTheme.bodySmall?.copyWith(
                                color: fgColor.withValues(alpha: 0.8),
                              ),
                            ),
                          ],
                        ),
                      ),
                    ),
                  ],
                  if (threadSpec != null && message.threadTitle != null) ...[
                    GestureDetector(
                      onTap: message.threadId != null && onTapThreadTag != null
                          ? () => onTapThreadTag!(message.threadId!)
                          : null,
                      child: Container(
                        margin: const EdgeInsets.only(bottom: 5),
                        padding: const EdgeInsets.symmetric(
                          horizontal: 7,
                          vertical: 2,
                        ),
                        decoration: BoxDecoration(
                          color: threadSpec.softContainer,
                          borderRadius:
                          BorderRadius.circular(AppRadii.chip - 2),
                        ),
                        child: Row(
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            Container(
                              width: 6,
                              height: 6,
                              decoration: BoxDecoration(
                                color: threadSpec.color,
                                shape: BoxShape.circle,
                              ),
                            ),
                            const SizedBox(width: 5),
                            Text(
                              message.threadTitle!,
                              style: textTheme.labelSmall?.copyWith(
                                color: threadSpec.onSoftContainer,
                                fontWeight: FontWeight.w600,
                              ),
                            ),
                          ],
                        ),
                      ),
                    ),
                  ],
                  if (message.attachmentName != null &&
                      message.attachmentName!.isNotEmpty) ...[
                    Container(
                      margin: const EdgeInsets.only(bottom: 6),
                      padding: const EdgeInsets.symmetric(
                        horizontal: AppSpacing.xs + 2,
                        vertical: AppSpacing.xs,
                      ),
                      decoration: BoxDecoration(
                        color: fgColor.withValues(alpha: 0.07),
                        borderRadius: BorderRadius.circular(AppRadii.chip),
                      ),
                      child: Row(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          Icon(
                            Icons.insert_drive_file_outlined,
                            size: 16,
                            color: fgColor,
                          ),
                          const SizedBox(width: 6),
                          Flexible(
                            child: Text(
                              message.attachmentName!,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: textTheme.bodySmall?.copyWith(
                                color: fgColor,
                                fontWeight: FontWeight.w500,
                              ),
                            ),
                          ),
                        ],
                      ),
                    ),
                  ],
                  if (message.voice != null) ...[
                    VoiceMessagePlayer(
                      voice: message.voice!,
                      accentColor: isOut
                          ? scheme.primary
                          : threadSpec?.color ?? scheme.primary,
                      onAccentColor: scheme.onPrimary,
                      secondaryColor: fgColor,
                      onTogglePlay: onToggleVoicePlay ?? () {},
                      onSeekFraction: onSeekVoice,
                      onTranscribe: onTranscribeVoice,
                      isTranscribing: isTranscribingVoice,
                      transcriptionError: voiceTranscriptionError,
                      playbackSpeed: voicePlaybackSpeed,
                      onCyclePlaybackSpeed: onCycleVoiceSpeed,
                    ),
                    const SizedBox(height: 4),
                  ],
                  if (message.text != null && message.text!.isNotEmpty)
                    Text(
                      message.text!,
                      style: textTheme.bodyMedium?.copyWith(color: fgColor),
                    ),
                  const SizedBox(height: 3),
                  Row(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      if (message.isAutoTwinReply) ...[
                        Container(
                          padding: const EdgeInsets.symmetric(
                            horizontal: 6,
                            vertical: 1.5,
                          ),
                          decoration: BoxDecoration(
                            color: ext.twinBadgeBg,
                            borderRadius: BorderRadius.circular(6),
                          ),
                          child: Row(
                            mainAxisSize: MainAxisSize.min,
                            children: [
                              Icon(
                                Icons.auto_awesome_rounded,
                                size: 11,
                                color: ext.twinBadgeFg,
                              ),
                              const SizedBox(width: 3),
                              Text(
                                'Ответил цифровой двойник',
                                style: textTheme.labelSmall?.copyWith(
                                  color: ext.twinBadgeFg,
                                  fontSize: 10.5,
                                  fontWeight: FontWeight.w600,
                                ),
                              ),
                            ],
                          ),
                        ),
                        const SizedBox(width: 6),
                      ],
                      if (message.isEdited) ...[
                        Text(
                          'изм.',
                          style: textTheme.labelSmall?.copyWith(
                            color: metaColor,
                            fontStyle: FontStyle.italic,
                          ),
                        ),
                        const SizedBox(width: 4),
                      ],
                      Text(
                        message.timeLabel,
                        style: textTheme.labelSmall?.copyWith(color: metaColor),
                      ),
                      if (isOut) ...[
                        const SizedBox(width: 3),
                        _BubbleStatusMark(
                          status: message.deliveryStatus,
                          readColor: scheme.primary,
                          defaultColor: metaColor,
                        ),
                      ],
                    ],
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );

    final rowBg = isSelected
        ? scheme.primaryContainer.withValues(alpha: 0.28)
        : isHighlighted
            ? scheme.tertiaryContainer.withValues(alpha: 0.35)
            : Colors.transparent;

    return AnimatedContainer(
      duration: AppDurations.fast,
      color: rowBg,
      child: InkWell(
        onTap: isSelectionMode ? onTap : null,
        child: Padding(
          padding: EdgeInsets.only(
            left: isSelectionMode
                ? AppSpacing.sm
                : (isOut ? AppSpacing.xxl : AppSpacing.md),
            right: isOut ? AppSpacing.md : AppSpacing.xxl,
            top: topPadding,
            bottom: bottomPadding,
          ),
          child: Row(
            mainAxisAlignment:
                isOut ? MainAxisAlignment.end : MainAxisAlignment.start,
            crossAxisAlignment: CrossAxisAlignment.center,
            children: [
              if (isSelectionMode) ...[
                Padding(
                  padding: const EdgeInsets.only(right: AppSpacing.xs),
                  child: Icon(
                    isSelected
                        ? Icons.check_circle_rounded
                        : Icons.radio_button_unchecked_rounded,
                    size: 22,
                    color: isSelected
                        ? scheme.primary
                        : scheme.onSurfaceVariant,
                  ),
                ),
              ],
              if (isSelectionMode && isOut) const Spacer(),
              Flexible(child: bubble),
            ],
          ),
        ),
      ),
    );
  }
}

class _BubbleStatusMark extends StatelessWidget {
  const _BubbleStatusMark({
    required this.status,
    required this.readColor,
    required this.defaultColor,
  });

  final DeliveryStatus status;
  final Color readColor;
  final Color defaultColor;

  @override
  Widget build(BuildContext context) {
    return switch (status) {
      DeliveryStatus.sending => Icon(
        Icons.schedule_rounded,
        size: 13,
        color: defaultColor,
      ),
      DeliveryStatus.sent => Icon(
        Icons.check_rounded,
        size: 14,
        color: defaultColor,
      ),
      DeliveryStatus.delivered => Icon(
        Icons.done_all_rounded,
        size: 14,
        color: defaultColor,
      ),
      DeliveryStatus.read => Icon(
        Icons.done_all_rounded,
        size: 14,
        color: readColor,
      ),
    };
  }
}