import 'package:material_ui/material_ui.dart';

import '../models/ui_models.dart';
import '../theme/app_tokens.dart';
import '../theme/messenger_theme_ext.dart';

class FloatingNavCapsule extends StatelessWidget {
  const FloatingNavCapsule({
    super.key,
    required this.currentTab,
    required this.unreadChatsCount,
    required this.onSelectTab,
  });

  final MainNavTab currentTab;
  final int unreadChatsCount;
  final ValueChanged<MainNavTab> onSelectTab;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final ext = context.messengerExt;

    return SafeArea(
      top: false,
      minimum: const EdgeInsets.only(
        left: AppSpacing.md,
        right: AppSpacing.md,
        bottom: AppSpacing.sm,
      ),
      child: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 420),
          child: Container(
            padding: const EdgeInsets.symmetric(
              horizontal: AppSpacing.xs,
              vertical: AppSpacing.xxs + 2,
            ),
            decoration: BoxDecoration(
              color: ext.navCapsuleBg,
              borderRadius: AppRadii.capsuleRadius,
              border: Border.all(color: ext.navCapsuleBorder),
              boxShadow: [
                BoxShadow(
                  color: scheme.shadow.withValues(alpha: 0.08),
                  blurRadius: 18,
                  offset: const Offset(0, 6),
                ),
              ],
            ),
            child: Row(
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              children: [
                _NavPillButton(
                  icon: Icons.chat_bubble_outline_rounded,
                  activeIcon: Icons.chat_bubble_rounded,
                  label: 'Чаты',
                  badgeCount: unreadChatsCount,
                  selected: currentTab == MainNavTab.chats,
                  onTap: () => onSelectTab(MainNavTab.chats),
                ),
                _NavPillButton(
                  icon: Icons.people_outline_rounded,
                  activeIcon: Icons.people_rounded,
                  label: 'Контакты',
                  selected: currentTab == MainNavTab.contacts,
                  onTap: () => onSelectTab(MainNavTab.contacts),
                ),
                _NavPillButton(
                  icon: Icons.tune_rounded,
                  activeIcon: Icons.tune_rounded,
                  label: 'Настройки',
                  selected: currentTab == MainNavTab.settings,
                  onTap: () => onSelectTab(MainNavTab.settings),
                ),
                _NavPillButton(
                  icon: Icons.person_outline_rounded,
                  activeIcon: Icons.person_rounded,
                  label: 'Профиль',
                  selected: currentTab == MainNavTab.profile,
                  onTap: () => onSelectTab(MainNavTab.profile),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class _NavPillButton extends StatelessWidget {
  const _NavPillButton({
    required this.icon,
    required this.activeIcon,
    required this.label,
    required this.selected,
    required this.onTap,
    this.badgeCount = 0,
  });

  final IconData icon;
  final IconData activeIcon;
  final String label;
  final bool selected;
  final VoidCallback onTap;
  final int badgeCount;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final textTheme = Theme.of(context).textTheme;

    final fg = selected ? scheme.onSecondaryContainer : scheme.onSurfaceVariant;

    return Expanded(
      child: InkWell(
        onTap: onTap,
        borderRadius: AppRadii.capsuleRadius,
        child: AnimatedContainer(
          duration: AppDurations.fast,
          curve: Curves.easeOutCubic,
          padding: const EdgeInsets.symmetric(
            horizontal: AppSpacing.xs,
            vertical: AppSpacing.xs + 2,
          ),
          decoration: BoxDecoration(
            color: selected ? scheme.secondaryContainer : Colors.transparent,
            borderRadius: AppRadii.capsuleRadius,
          ),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              Stack(
                clipBehavior: Clip.none,
                children: [
                  Icon(
                    selected ? activeIcon : icon,
                    size: 21,
                    color: fg,
                  ),
                  if (badgeCount > 0)
                    Positioned(
                      right: -11,
                      top: -5,
                      child: Container(
                        padding: const EdgeInsets.symmetric(
                          horizontal: 5,
                          vertical: 1,
                        ),
                        decoration: BoxDecoration(
                          color: scheme.primary,
                          borderRadius: AppRadii.capsuleRadius,
                        ),
                        child: Text(
                          badgeCount > 99 ? '99+' : '$badgeCount',
                          style: textTheme.labelSmall?.copyWith(
                            color: scheme.onPrimary,
                            fontSize: 10,
                            fontWeight: FontWeight.w700,
                          ),
                        ),
                      ),
                    ),
                ],
              ),
              const SizedBox(height: 3),
              Text(
                label,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: textTheme.labelSmall?.copyWith(
                  color: fg,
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