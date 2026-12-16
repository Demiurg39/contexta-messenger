import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:uuid/uuid.dart';

import '../../state/chat_controller.dart';
import '../../state/twin_memory_controller.dart';
import '../profile/digital_twin_settings_screen.dart';
import 'ui_mappers.dart';

class ConnectedTwinSettingsScreen extends ConsumerWidget {
  const ConnectedTwinSettingsScreen({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final settingsAsync = ref.watch(twinSettingsProvider);
    final chatsAsync = ref.watch(chatsProvider);

    return settingsAsync.when(
      loading: () => const Scaffold(
        body: Center(child: CircularProgressIndicator()),
      ),
      error: (err, _) => Scaffold(
        appBar: AppBar(title: const Text('Цифровой двойник')),
        body: Center(child: Text('Ошибка загрузки настроек: $err')),
      ),
      data: (settings) {
        final chats = chatsAsync.asData?.value ?? const [];
        final whitelist = chats
            .map(
              (c) => TwinWhitelistChatModel(
                chatId: c.id.uuid,
                title: c.title,
                subtitle: c.lastMessagePreview,
                isWhitelisted: c.twinEnabled,
              ),
            )
            .toList();

        return DigitalTwinSettingsScreen(
          isEnabled: settings.enabled,
          mode: mapTwinMode(settings.mode),
          whitelistChats: whitelist,
          onBack: () {
            if (context.canPop()) {
              context.pop();
            } else {
              context.go('/chats');
            }
          },
          onToggleEnabled: (enabled) {
            final uiMode = mapTwinMode(settings.mode);
            ref.read(twinSettingsProvider.notifier).updateSettings(
                  enabled: enabled,
                  mode: unmapTwinMode(uiMode, enabled: enabled),
                  personaPrompt: settings.personaPrompt,
                  activeFrom: settings.activeFrom,
                  activeUntil: settings.activeUntil,
                  autoReplyDelaySecs: settings.autoReplyDelaySecs,
                );
          },
          onChangeMode: (uiMode) {
            ref.read(twinSettingsProvider.notifier).updateSettings(
                  enabled: settings.enabled,
                  mode: unmapTwinMode(uiMode, enabled: settings.enabled),
                  personaPrompt: settings.personaPrompt,
                  activeFrom: settings.activeFrom,
                  activeUntil: settings.activeUntil,
                  autoReplyDelaySecs: settings.autoReplyDelaySecs,
                );
          },
          onToggleChatWhitelist: (chatIdStr, whitelisted) {
            ref.read(chatsProvider.notifier).setTwinEnabled(
              chatIds: [UuidValue.fromString(chatIdStr)],
              enabled: whitelisted,
            );
          },
        );
      },
    );
  }
}
