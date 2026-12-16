import 'package:material_ui/material_ui.dart';

import '../../theme/app_tokens.dart';
import '../../theme/messenger_theme_ext.dart';

enum TwinResponseMode {
  ghostTextOnly,
  autoReply,
}

@immutable
class TwinWhitelistChatModel {
  const TwinWhitelistChatModel({
    required this.chatId,
    required this.title,
    required this.isWhitelisted,
    this.subtitle,
  });

  final String chatId;
  final String title;
  final String? subtitle;
  final bool isWhitelisted;
}

class DigitalTwinSettingsScreen extends StatelessWidget {
  const DigitalTwinSettingsScreen({
    super.key,
    required this.isEnabled,
    required this.onToggleEnabled,
    required this.mode,
    required this.onChangeMode,
    required this.whitelistChats,
    required this.onToggleChatWhitelist,
    this.onBack,
  });

  final bool isEnabled;
  final ValueChanged<bool> onToggleEnabled;
  final TwinResponseMode mode;
  final ValueChanged<TwinResponseMode> onChangeMode;
  final List<TwinWhitelistChatModel> whitelistChats;
  final void Function(String chatId, bool whitelisted) onToggleChatWhitelist;
  final VoidCallback? onBack;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final textTheme = Theme.of(context).textTheme;
    final ext = context.messengerExt;

    return Scaffold(
      appBar: AppBar(
        leading: IconButton(
          onPressed: widgetOnBack(context),
          icon: const Icon(Icons.arrow_back_rounded),
          tooltip: 'Назад',
        ),
        title: const Text('Цифровой двойник'),
        centerTitle: true,
      ),
      body: ListView(
        padding: const EdgeInsets.fromLTRB(
          AppSpacing.md,
          AppSpacing.sm,
          AppSpacing.md,
          AppSpacing.xxl,
        ),
        children: [
          Card(
            child: SwitchListTile.adaptive(
              contentPadding: const EdgeInsets.symmetric(
                horizontal: AppSpacing.md,
                vertical: AppSpacing.xxs,
              ),
              secondary: Icon(
                Icons.auto_awesome_rounded,
                color: isEnabled ? scheme.primary : scheme.onSurfaceVariant,
              ),
              title: const Text('Включить цифрового двойника'),
              subtitle: const Text(
                'Помогает с черновиками ответов и работой в выбранных чатах',
              ),
              value: isEnabled,
              onChanged: onToggleEnabled,
            ),
          ),
          const SizedBox(height: AppSpacing.lg),
          Text(
            'Режим работы',
            style: textTheme.labelLarge?.copyWith(color: scheme.primary),
          ),
          const SizedBox(height: AppSpacing.xs),
          Card(
            child: Padding(
              padding: const EdgeInsets.all(AppSpacing.sm),
              child: Column(
                children: [
                  _ModeOptionTile(
                    title: 'Только подсказки (Ghost-text)',
                    subtitle:
                    'Полупрозрачный текст в поле ввода — принимается по тапу, свайпу вправо или Tab',
                    selected: mode == TwinResponseMode.ghostTextOnly,
                    enabled: isEnabled,
                    onTap: () => onChangeMode(TwinResponseMode.ghostTextOnly),
                  ),
                  Divider(color: ext.hairlineBorder),
                  _ModeOptionTile(
                    title: 'Автоотправка',
                    subtitle:
                    'Отправляет ответы за вас с плашкой «Ответил цифровой двойник»',
                    selected: mode == TwinResponseMode.autoReply,
                    enabled: isEnabled,
                    onTap: () => onChangeMode(TwinResponseMode.autoReply),
                  ),
                ],
              ),
            ),
          ),
          const SizedBox(height: AppSpacing.lg),
          Text(
            'Белый список чатов',
            style: textTheme.labelLarge?.copyWith(color: scheme.primary),
          ),
          const SizedBox(height: AppSpacing.xxs),
          Text(
            'Двойник активен только в отмеченных диалогах',
            style: textTheme.bodySmall,
          ),
          const SizedBox(height: AppSpacing.xs),
          Card(
            child: whitelistChats.isEmpty
                ? Padding(
              padding: const EdgeInsets.all(AppSpacing.md),
              child: Text(
                'Список чатов пока пуст',
                style: textTheme.bodyMedium?.copyWith(
                  color: scheme.onSurfaceVariant,
                ),
              ),
            )
                : Column(
              children: [
                for (var i = 0; i < whitelistChats.length; i++) ...[
                  if (i > 0)
                    Divider(
                      indent: AppSpacing.md,
                      endIndent: AppSpacing.md,
                    ),
                  SwitchListTile.adaptive(
                    contentPadding: const EdgeInsets.symmetric(
                      horizontal: AppSpacing.md,
                      vertical: AppSpacing.xxs,
                    ),
                    title: Text(
                      whitelistChats[i].title,
                      style: textTheme.titleSmall,
                    ),
                    subtitle: whitelistChats[i].subtitle != null
                        ? Text(
                      whitelistChats[i].subtitle!,
                      style: textTheme.bodySmall,
                    )
                        : null,
                    value: whitelistChats[i].isWhitelisted,
                    onChanged: isEnabled
                        ? (val) => onToggleChatWhitelist(
                      whitelistChats[i].chatId,
                      val,
                    )
                        : null,
                  ),
                ],
              ],
            ),
          ),
        ],
      ),
    );
  }

  VoidCallback widgetOnBack(BuildContext context) {
    return onBack ?? () => Navigator.of(context).maybePop();
  }
}

class _ModeOptionTile extends StatelessWidget {
  const _ModeOptionTile({
    required this.title,
    required this.subtitle,
    required this.selected,
    required this.enabled,
    required this.onTap,
  });

  final String title;
  final String subtitle;
  final bool selected;
  final bool enabled;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final textTheme = Theme.of(context).textTheme;

    return InkWell(
      onTap: enabled ? onTap : null,
      borderRadius: BorderRadius.circular(AppRadii.chip),
      child: Padding(
        padding: const EdgeInsets.all(AppSpacing.xs + 2),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Icon(
              selected
                  ? Icons.radio_button_checked_rounded
                  : Icons.radio_button_unchecked_rounded,
              size: 20,
              color: !enabled
                  ? scheme.onSurfaceVariant.withValues(alpha: 0.4)
                  : selected
                  ? scheme.primary
                  : scheme.onSurfaceVariant,
            ),
            const SizedBox(width: AppSpacing.sm),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    title,
                    style: textTheme.titleSmall?.copyWith(
                      color: enabled
                          ? scheme.onSurface
                          : scheme.onSurfaceVariant,
                    ),
                  ),
                  const SizedBox(height: 2),
                  Text(
                    subtitle,
                    style: textTheme.bodySmall,
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}