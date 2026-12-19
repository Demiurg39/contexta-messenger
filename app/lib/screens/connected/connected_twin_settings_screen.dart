import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:uuid/uuid.dart';

import '../../src/rust/third_party/contexta_common/models.dart';
import '../../state/chat_controller.dart';
import '../../state/twin_memory_controller.dart';
import '../../utils/formatters.dart';
import '../profile/digital_twin_settings_screen.dart';

class ConnectedTwinSettingsScreen extends ConsumerStatefulWidget {
  const ConnectedTwinSettingsScreen({super.key});

  @override
  ConsumerState<ConnectedTwinSettingsScreen> createState() =>
      _ConnectedTwinSettingsScreenState();
}

class _ConnectedTwinSettingsScreenState
    extends ConsumerState<ConnectedTwinSettingsScreen> {
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      unawaited(ref.read(twinSettingsProvider.notifier).refresh());
    });
  }

  Future<void> _persistSettings(
    TwinSettingsDto current, {
    bool? enabled,
    bool? ghostTextEnabled,
    bool? autoReplyWhenOffline,
  }) async {
    try {
      await ref.read(twinSettingsProvider.notifier).updateSettings(
            enabled: enabled ?? current.enabled,
            ghostTextEnabled: ghostTextEnabled ?? current.ghostTextEnabled,
            autoReplyWhenOffline:
                autoReplyWhenOffline ?? current.autoReplyWhenOffline,
            personaPrompt: current.personaPrompt,
            activeFrom: current.activeFrom,
            activeUntil: current.activeUntil,
            autoReplyDelaySecs: current.autoReplyDelaySecs,
          );
    } catch (err) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            'Не удалось сохранить настройки двойника: ${formatUserError(err)}',
          ),
        ),
      );
    }
  }

  Future<void> _toggleChatWhitelist(String chatIdStr, bool whitelisted) async {
    try {
      await ref.read(chatsProvider.notifier).setTwinEnabled(
        chatIds: [UuidValue.fromString(chatIdStr)],
        enabled: whitelisted,
      );
    } catch (err) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            'Не удалось обновить чат для двойника: ${formatUserError(err)}',
          ),
        ),
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    final settingsAsync = ref.watch(twinSettingsProvider);
    final chatsAsync = ref.watch(chatsProvider);

    return settingsAsync.when(
      loading: () => const Scaffold(
        body: Center(child: CircularProgressIndicator()),
      ),
      error: (err, _) => Scaffold(
        appBar: AppBar(title: const Text('Цифровой двойник')),
        body: Center(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              Text('Ошибка загрузки настроек: ${formatUserError(err)}'),
              const SizedBox(height: 12),
              FilledButton(
                onPressed: () =>
                    ref.read(twinSettingsProvider.notifier).refresh(),
                child: const Text('Повторить'),
              ),
            ],
          ),
        ),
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
          ghostTextEnabled: settings.ghostTextEnabled,
          autoReplyWhenOffline: settings.autoReplyWhenOffline,
          whitelistChats: whitelist,
          onBack: () {
            if (context.canPop()) {
              context.pop();
            } else {
              context.go('/chats');
            }
          },
          onToggleEnabled: (enabled) {
            unawaited(_persistSettings(settings, enabled: enabled));
          },
          onToggleGhostText: (value) {
            unawaited(_persistSettings(settings, ghostTextEnabled: value));
          },
          onToggleAutoReplyWhenOffline: (value) {
            unawaited(_persistSettings(settings, autoReplyWhenOffline: value));
          },
          onToggleChatWhitelist: (chatIdStr, whitelisted) {
            unawaited(_toggleChatWhitelist(chatIdStr, whitelisted));
          },
        );
      },
    );
  }
}
