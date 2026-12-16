import 'package:material_ui/material_ui.dart';

import '../../theme/app_theme.dart';
import '../../theme/app_tokens.dart';
import '../../theme/messenger_theme_ext.dart';

class SettingsTab extends StatelessWidget {
  const SettingsTab({
    super.key,
    required this.themeVariant,
    required this.onChangeThemeVariant,
    required this.useDynamicColor,
    required this.onToggleDynamicColor,
    required this.showUsernameInHeader,
    required this.onToggleHeaderDisplay,
    required this.onOpenTwinSettings,
    this.onOpenEditProfile,
    this.onLogout,
    this.bottomPadding = AppSpacing.xxl + AppSpacing.xl,
  });

  final AppThemeVariant themeVariant;
  final ValueChanged<AppThemeVariant> onChangeThemeVariant;
  final bool useDynamicColor;
  final ValueChanged<bool> onToggleDynamicColor;
  final bool showUsernameInHeader;
  final ValueChanged<bool> onToggleHeaderDisplay;
  final VoidCallback onOpenTwinSettings;
  final VoidCallback? onOpenEditProfile;
  final VoidCallback? onLogout;
  final double bottomPadding;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final textTheme = Theme.of(context).textTheme;
    final ext = context.messengerExt;

    return Scaffold(
      appBar: AppBar(
        title: const Text('Настройки'),
        centerTitle: true,
      ),
      body: ListView(
        padding: EdgeInsets.fromLTRB(
          AppSpacing.md,
          AppSpacing.sm,
          AppSpacing.md,
          bottomPadding,
        ),
        children: [
          Text(
            'Оформление',
            style: textTheme.labelLarge?.copyWith(color: scheme.primary),
          ),
          const SizedBox(height: AppSpacing.xs),
          Card(
            child: Padding(
              padding: const EdgeInsets.all(AppSpacing.md),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text('Тема приложения', style: textTheme.titleSmall),
                  const SizedBox(height: AppSpacing.sm),
                  SegmentedButton<AppThemeVariant>(
                    showSelectedIcon: false,
                    segments: const [
                      ButtonSegment(
                        value: AppThemeVariant.light,
                        label: Text('Светлая'),
                      ),
                      ButtonSegment(
                        value: AppThemeVariant.dark,
                        label: Text('Тёмная'),
                      ),
                      ButtonSegment(
                        value: AppThemeVariant.amoled,
                        label: Text('AMOLED'),
                      ),
                    ],
                    selected: {themeVariant},
                    onSelectionChanged: (set) {
                      if (set.isNotEmpty) {
                        onChangeThemeVariant(set.first);
                      }
                    },
                  ),
                  const SizedBox(height: AppSpacing.sm),
                  Divider(color: ext.hairlineBorder),
                  SwitchListTile.adaptive(
                    contentPadding: EdgeInsets.zero,
                    title: const Text('Material You (dynamic_color)'),
                    subtitle: const Text(
                      'Автоподбор палитры системы с безопасным fallback',
                    ),
                    value: useDynamicColor,
                    onChanged: onToggleDynamicColor,
                  ),
                ],
              ),
            ),
          ),
          const SizedBox(height: AppSpacing.lg),
          Text(
            'Интерфейс и ИИ',
            style: textTheme.labelLarge?.copyWith(color: scheme.primary),
          ),
          const SizedBox(height: AppSpacing.xs),
          Card(
            child: Column(
              children: [
                SwitchListTile.adaptive(
                  contentPadding: const EdgeInsets.symmetric(
                    horizontal: AppSpacing.md,
                    vertical: AppSpacing.xxs,
                  ),
                  title: const Text('@username в шапке главного экрана'),
                  subtitle: Text(
                    showUsernameInHeader
                        ? 'Показывается ваш @username'
                        : 'Показывается ваше имя',
                  ),
                  value: showUsernameInHeader,
                  onChanged: onToggleHeaderDisplay,
                ),
                Divider(indent: AppSpacing.md, endIndent: AppSpacing.md),
                ListTile(
                  leading: Icon(Icons.auto_awesome_rounded, color: scheme.primary),
                  title: const Text('Цифровой двойник'),
                  subtitle: const Text(
                    'Ghost-text подсказки, автоответ и белый список чатов',
                  ),
                  trailing: const Icon(Icons.chevron_right_rounded),
                  onTap: onOpenTwinSettings,
                ),
                if (onOpenEditProfile != null) ...[
                  Divider(indent: AppSpacing.md, endIndent: AppSpacing.md),
                  ListTile(
                    leading: const Icon(Icons.badge_outlined),
                    title: const Text('Редактировать профиль'),
                    trailing: const Icon(Icons.chevron_right_rounded),
                    onTap: onOpenEditProfile,
                  ),
                ],
                if (onLogout != null) ...[
                  Divider(indent: AppSpacing.md, endIndent: AppSpacing.md),
                  ListTile(
                    leading: Icon(Icons.logout_rounded, color: scheme.error),
                    title: Text(
                      'Выйти из аккаунта',
                      style: TextStyle(color: scheme.error),
                    ),
                    onTap: onLogout,
                  ),
                ],
              ],
            ),
          ),
        ],
      ),
    );
  }
}