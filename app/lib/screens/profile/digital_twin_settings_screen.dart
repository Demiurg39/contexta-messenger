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
    required this.ghostTextEnabled,
    required this.onToggleGhostText,
    required this.autoReplyWhenOffline,
    required this.onToggleAutoReplyWhenOffline,
    required this.whitelistChats,
    required this.onToggleChatWhitelist,
    this.onBack,
  });

  final bool isEnabled;
  final ValueChanged<bool> onToggleEnabled;
  final bool ghostTextEnabled;
  final ValueChanged<bool> onToggleGhostText;
  final bool autoReplyWhenOffline;
  final ValueChanged<bool> onToggleAutoReplyWhenOffline;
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
            child: Column(
              children: [
                SwitchListTile.adaptive(
                  contentPadding: const EdgeInsets.symmetric(
                    horizontal: AppSpacing.md,
                    vertical: AppSpacing.xxs,
                  ),
                  secondary: Icon(
                    Icons.auto_fix_high_rounded,
                    color: isEnabled && ghostTextEnabled
                        ? scheme.primary
                        : scheme.onSurfaceVariant,
                  ),
                  title: const Text('Подсказки Ghost-Text (когда вы в сети)'),
                  subtitle: const Text(
                    'Полупрозрачный черновик в поле ввода — принимается по Tab или тапу',
                  ),
                  value: ghostTextEnabled,
                  onChanged: isEnabled ? onToggleGhostText : null,
                ),
                Divider(
                  height: 1,
                  indent: AppSpacing.md,
                  endIndent: AppSpacing.md,
                  color: ext.hairlineBorder,
                ),
                SwitchListTile.adaptive(
                  contentPadding: const EdgeInsets.symmetric(
                    horizontal: AppSpacing.md,
                    vertical: AppSpacing.xxs,
                  ),
                  secondary: Icon(
                    Icons.smart_toy_outlined,
                    color: isEnabled && autoReplyWhenOffline
                        ? scheme.primary
                        : scheme.onSurfaceVariant,
                  ),
                  title: const Text('Автоответчик (когда вы не в сети)'),
                  subtitle: const Text(
                    'Отправляет ответы за вас с плашкой «Ответил цифровой двойник», пока вы офлайн',
                  ),
                  value: autoReplyWhenOffline,
                  onChanged: isEnabled ? onToggleAutoReplyWhenOffline : null,
                ),
              ],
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
