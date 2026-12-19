import 'package:material_ui/material_ui.dart';

import '../models/ui_models.dart';
import '../theme/app_tokens.dart';
import '../theme/messenger_theme_ext.dart';

class ChatListTile extends StatelessWidget {
  const ChatListTile({
    super.key,
    required this.item,
    required this.onTap,
    required this.onLongPress,
    this.isSelected = false,
    this.isActiveInSplit = false,
  });

  final ChatListItemModel item;
  final VoidCallback onTap;
  final VoidCallback onLongPress;
  final bool isSelected;
  final bool isActiveInSplit;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final textTheme = Theme.of(context).textTheme;
    final ext = context.messengerExt;

    final rowBg = isSelected
        ? scheme.primaryContainer.withValues(alpha: 0.45)
        : isActiveInSplit
        ? scheme.surfaceContainerHigh
        : Colors.transparent;

    return Material(
      color: rowBg,
      child: InkWell(
        onTap: onTap,
        onLongPress: onLongPress,
        child: Padding(
          padding: const EdgeInsets.symmetric(
            horizontal: AppSpacing.md,
            vertical: AppSpacing.sm + 1,
          ),
          child: Row(
            children: [
              _AvatarWithTwinBadge(
                title: item.title,
                initials: item.initials,
                avatarUrl: item.avatarUrl,
                isTwinActive: item.isTwinActive,
                isSelected: isSelected,
                isOnline: item.isOnline,
              ),
              const SizedBox(width: AppSpacing.sm + 2),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Row(
                      children: [
                        Expanded(
                          child: Row(
                            children: [
                              Flexible(
                                child: Text(
                                  item.title,
                                  maxLines: 1,
                                  overflow: TextOverflow.ellipsis,
                                  style: textTheme.titleSmall,
                                ),
                              ),
                              if (item.isMuted) ...[
                                const SizedBox(width: 4),
                                Icon(
                                  Icons.volume_off_rounded,
                                  size: 14,
                                  color: scheme.onSurfaceVariant,
                                ),
                              ],
                              if (item.needsOwnerAttention) ...[
                                const SizedBox(width: 6),
                                Container(
                                  key: Key('chat_needs_owner_badge_${item.id}'),
                                  padding: const EdgeInsets.symmetric(
                                    horizontal: 6,
                                    vertical: 1.5,
                                  ),
                                  decoration: BoxDecoration(
                                    color: scheme.tertiaryContainer,
                                    borderRadius: BorderRadius.circular(8),
                                  ),
                                  child: Row(
                                    mainAxisSize: MainAxisSize.min,
                                    children: [
                                      Icon(
                                        Icons.priority_high_rounded,
                                        size: 11,
                                        color: scheme.onTertiaryContainer,
                                      ),
                                      const SizedBox(width: 2),
                                      Text(
                                        'Нужен ответ',
                                        style: textTheme.labelSmall?.copyWith(
                                          color: scheme.onTertiaryContainer,
                                          fontSize: 10,
                                          fontWeight: FontWeight.w700,
                                        ),
                                      ),
                                    ],
                                  ),
                                ),
                              ],
                            ],
                          ),
                        ),
                        const SizedBox(width: AppSpacing.xs),
                        if (item.isOutgoingLast) ...[
                          _StatusIcon(status: item.deliveryStatus),
                          const SizedBox(width: 4),
                        ],
                        Text(
                          item.timeLabel,
                          style: textTheme.labelMedium?.copyWith(
                            color: item.unreadCount > 0
                                ? scheme.primary
                                : scheme.onSurfaceVariant,
                            fontWeight: item.unreadCount > 0
                                ? FontWeight.w600
                                : FontWeight.w400,
                          ),
                        ),
                      ],
                    ),
                    const SizedBox(height: 3),
                    Row(
                      children: [
                        Expanded(
                          child: Text(
                            item.isTyping
                                ? 'печатает...'
                                : item.lastMessagePreview,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: textTheme.bodyMedium?.copyWith(
                              color: item.isTyping
                                  ? scheme.primary
                                  : scheme.onSurfaceVariant,
                              fontStyle: item.isTyping
                                  ? FontStyle.italic
                                  : FontStyle.normal,
                            ),
                          ),
                        ),
                        if (item.unreadCount > 0) ...[
                          const SizedBox(width: AppSpacing.xs),
                          Container(
                            padding: const EdgeInsets.symmetric(
                              horizontal: 7,
                              vertical: 2,
                            ),
                            decoration: BoxDecoration(
                              color: item.isMuted
                                  ? scheme.surfaceContainerHighest
                                  : scheme.primary,
                              borderRadius: AppRadii.capsuleRadius,
                            ),
                            child: Text(
                              item.unreadCount > 999
                                  ? '999+'
                                  : '${item.unreadCount}',
                              style: textTheme.labelSmall?.copyWith(
                                color: item.isMuted
                                    ? scheme.onSurfaceVariant
                                    : scheme.onPrimary,
                                fontWeight: FontWeight.w700,
                              ),
                            ),
                          ),
                        ] else if (item.isPinned) ...[
                          const SizedBox(width: AppSpacing.xs),
                          Icon(
                            Icons.push_pin_rounded,
                            size: 15,
                            color: ext.hairlineBorder,
                          ),
                        ],
                      ],
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _AvatarWithTwinBadge extends StatelessWidget {
  const _AvatarWithTwinBadge({
    required this.title,
    required this.initials,
    required this.avatarUrl,
    required this.isTwinActive,
    required this.isSelected,
    required this.isOnline,
  });

  final String title;
  final String initials;
  final String? avatarUrl;
  final bool isTwinActive;
  final bool isSelected;
  final bool isOnline;

  String _computedInitials() {
    if (initials.trim().isNotEmpty) return initials.trim();
    final parts = title
        .trim()
        .split(RegExp(r'\s+'))
        .where((p) => p.isNotEmpty)
        .toList();
    if (parts.isEmpty) return '?';
    if (parts.length == 1) return parts.first.characters.take(2).toString();
    return '${parts.first.characters.first}${parts.last.characters.first}'
        .toUpperCase();
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final ext = context.messengerExt;

    return Stack(
      clipBehavior: Clip.none,
      children: [
        CircleAvatar(
          radius: 24,
          backgroundColor: scheme.secondaryContainer,
          foregroundColor: scheme.onSecondaryContainer,
          backgroundImage:
          avatarUrl != null && avatarUrl!.isNotEmpty ? NetworkImage(avatarUrl!) : null,
          child: avatarUrl == null || avatarUrl!.isEmpty
              ? Text(
            _computedInitials(),
            style: Theme.of(context).textTheme.titleSmall,
          )
              : null,
        ),
        if (isOnline)
          Positioned(
            right: -1,
            top: isTwinActive ? -1 : null,
            bottom: isTwinActive ? null : -1,
            child: Container(
              width: 13,
              height: 13,
              decoration: BoxDecoration(
                color: const Color(0xFF22C55E),
                shape: BoxShape.circle,
                border: Border.all(color: scheme.surface, width: 2),
              ),
            ),
          ),
        if (isTwinActive)
          Positioned(
            right: -2,
            bottom: -2,
            child: Tooltip(
              message: 'Цифровой двойник активен',
              child: Container(
                width: 18,
                height: 18,
                decoration: BoxDecoration(
                  color: ext.twinIndicator,
                  shape: BoxShape.circle,
                  border: Border.all(color: scheme.surface, width: 2),
                ),
                child: Icon(
                  Icons.auto_awesome_rounded,
                  size: 10,
                  color: scheme.onPrimary,
                ),
              ),
            ),
          ),
        if (isSelected)
          Positioned(
            left: -2,
            top: -2,
            child: Container(
              width: 20,
              height: 20,
              decoration: BoxDecoration(
                color: scheme.primary,
                shape: BoxShape.circle,
                border: Border.all(color: scheme.surface, width: 2),
              ),
              child: Icon(
                Icons.check_rounded,
                size: 12,
                color: scheme.onPrimary,
              ),
            ),
          ),
      ],
    );
  }
}

class _StatusIcon extends StatelessWidget {
  const _StatusIcon({required this.status});

  final DeliveryStatus status;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;

    switch (status) {
      case DeliveryStatus.sending:
        return Icon(
          Icons.schedule_rounded,
          size: 14,
          color: scheme.onSurfaceVariant,
        );
      case DeliveryStatus.sent:
        return Icon(
          Icons.check_rounded,
          size: 15,
          color: scheme.onSurfaceVariant,
        );
      case DeliveryStatus.delivered:
        return Icon(
          Icons.done_all_rounded,
          size: 15,
          color: scheme.onSurfaceVariant,
        );
      case DeliveryStatus.read:
        return Icon(
          Icons.done_all_rounded,
          size: 15,
          color: scheme.primary,
        );
    }
  }
}