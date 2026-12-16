import 'package:material_ui/material_ui.dart';

import '../models/ui_models.dart';
import '../theme/app_tokens.dart';
import '../theme/messenger_theme_ext.dart';
import '../theme/thread_palette.dart';

class ThreadFilterBar extends StatelessWidget {
  const ThreadFilterBar({
    super.key,
    required this.threads,
    required this.selectedThreadId,
    required this.onSelectThread,
  });

  final List<ChatThreadChip> threads;
  final String? selectedThreadId;
  final ValueChanged<String?> onSelectThread;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final ext = context.messengerExt;
    final isDark = Theme.of(context).brightness == Brightness.dark;

    if (threads.isEmpty) return const SizedBox.shrink();

    return Container(
      decoration: BoxDecoration(
        color: scheme.surface,
        border: Border(
          bottom: BorderSide(color: ext.hairlineBorder),
        ),
      ),
      child: SizedBox(
        height: 44,
        child: ListView.separated(
          scrollDirection: Axis.horizontal,
          padding: const EdgeInsets.symmetric(
            horizontal: AppSpacing.md,
            vertical: AppSpacing.xs - 1,
          ),
          itemCount: threads.length + 1,
          separatorBuilder: (_, _) => const SizedBox(width: AppSpacing.xs),
          itemBuilder: (context, index) {
            if (index == 0) {
              final isAllSelected = selectedThreadId == null;
              return _FilterPill(
                label: 'Все',
                dotColor: null,
                selected: isAllSelected,
                selectedBg: scheme.secondaryContainer,
                selectedFg: scheme.onSecondaryContainer,
                unselectedBg: scheme.surfaceContainerLow,
                unselectedFg: scheme.onSurfaceVariant,
                borderColor: ext.hairlineBorder,
                onTap: () => onSelectThread(null),
              );
            }

            final thread = threads[index - 1];
            final isSelected = selectedThreadId == thread.id;
            final spec = ThreadPalette.specAt(thread.colorIdx, isDark: isDark);
            final label = thread.messageCount != null && thread.messageCount! > 0
                ? '${thread.title} · ${thread.messageCount}'
                : thread.title;

            return _FilterPill(
              label: label,
              dotColor: spec.color,
              selected: isSelected,
              selectedBg: spec.softContainer,
              selectedFg: spec.onSoftContainer,
              unselectedBg: scheme.surfaceContainerLow,
              unselectedFg: scheme.onSurface,
              borderColor: isSelected ? spec.color.withValues(alpha: 0.45) : ext.hairlineBorder,
              onTap: () => onSelectThread(isSelected ? null : thread.id),
            );
          },
        ),
      ),
    );
  }
}

class _FilterPill extends StatelessWidget {
  const _FilterPill({
    required this.label,
    required this.dotColor,
    required this.selected,
    required this.selectedBg,
    required this.selectedFg,
    required this.unselectedBg,
    required this.unselectedFg,
    required this.borderColor,
    required this.onTap,
  });

  final String label;
  final Color? dotColor;
  final bool selected;
  final Color selectedBg;
  final Color selectedFg;
  final Color unselectedBg;
  final Color unselectedFg;
  final Color borderColor;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final textTheme = Theme.of(context).textTheme;

    return Material(
      color: selected ? selectedBg : unselectedBg,
      shape: RoundedRectangleBorder(
        borderRadius: AppRadii.chipRadius,
        side: BorderSide(color: borderColor),
      ),
      child: InkWell(
        onTap: onTap,
        borderRadius: AppRadii.chipRadius,
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: AppSpacing.sm),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              if (dotColor != null) ...[
                Container(
                  width: 8,
                  height: 8,
                  decoration: BoxDecoration(
                    color: dotColor,
                    shape: BoxShape.circle,
                  ),
                ),
                const SizedBox(width: 6),
              ],
              Text(
                label,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: textTheme.labelMedium?.copyWith(
                  color: selected ? selectedFg : unselectedFg,
                  fontWeight: selected ? FontWeight.w600 : FontWeight.w500,
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}