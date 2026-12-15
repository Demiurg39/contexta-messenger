import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart' as mui;

import '../router/app_router.dart';
import '../src/rust/third_party/contexta_common/events.dart' as rust_events;
import '../state/auth_controller.dart';
import '../state/chat_controller.dart';
import '../state/theme_notifier.dart';

class ChatsScreen extends ConsumerWidget {
  const ChatsScreen({super.key});

  String _wsBannerText(rust_events.ConnectionState wsState) {
    return switch (wsState) {
      rust_events.ConnectionState.connected => '',
      rust_events.ConnectionState.connecting => 'Подключение к серверу...',
      rust_events.ConnectionState.reconnecting =>
        'Переподключение к серверу, синхронизация...',
      rust_events.ConnectionState.disconnected =>
        'Соединение прервано. Нажмите «Обновить»',
    };
  }

  @override
  mui.Widget build(mui.BuildContext context, WidgetRef ref) {
    final chatsAsync = ref.watch(chatsProvider);
    final themeState = ref.watch(themeNotifierProvider);
    final authState = ref.watch(authControllerProvider);
    final selectedIds = ref.watch(chatSelectionProvider);
    final wsState = ref.watch(wsConnectionStateProvider);
    final username = authState.profile?.username;
    final hasSelection = selectedIds.isNotEmpty;
    final showWsBanner = wsState != rust_events.ConnectionState.connected;

    return mui.Scaffold(
      appBar: mui.AppBar(
        title: hasSelection
            ? mui.Text('Выбрано: ${selectedIds.length}')
            : mui.Column(
                crossAxisAlignment: mui.CrossAxisAlignment.start,
                mainAxisSize: mui.MainAxisSize.min,
                children: [
                  const mui.Text('Contexta'),
                  if (themeState.showUsernameInHeader &&
                      username != null &&
                      username.isNotEmpty)
                    mui.Text(
                      username.startsWith('@') ? username : '@$username',
                      style: mui.Theme.of(context).textTheme.bodySmall,
                    ),
                ],
              ),
        actions: hasSelection
            ? [
                mui.TextButton(
                  onPressed: () => ref
                      .read(chatSelectionProvider.notifier)
                      .setTwinForSelected(true),
                  child: const mui.Text('Двойник вкл'),
                ),
                mui.TextButton(
                  onPressed: () => ref
                      .read(chatSelectionProvider.notifier)
                      .setTwinForSelected(false),
                  child: const mui.Text('Двойник выкл'),
                ),
                mui.IconButton(
                  tooltip: 'Снять выбор',
                  icon: const mui.Icon(mui.Icons.close),
                  onPressed: () =>
                      ref.read(chatSelectionProvider.notifier).clear(),
                ),
              ]
            : [
                mui.IconButton(
                  tooltip: 'Поиск и память',
                  icon: const mui.Icon(mui.Icons.search),
                  onPressed: () => context.push(AppRoutes.search),
                ),
                mui.IconButton(
                  tooltip: 'Настройки и двойник',
                  icon: const mui.Icon(mui.Icons.settings),
                  onPressed: () => context.push(AppRoutes.settings),
                ),
              ],
      ),
      body: mui.Column(
        children: [
          if (showWsBanner)
            mui.MaterialBanner(
              content: mui.Text(_wsBannerText(wsState)),
              leading: const mui.Icon(mui.Icons.sync_problem),
              actions: [
                mui.TextButton(
                  onPressed: () => ref.read(chatsProvider.notifier).refresh(),
                  child: const mui.Text('Обновить'),
                ),
              ],
            ),
          mui.Expanded(
            child: chatsAsync.when(
              loading: () =>
                  const mui.Center(child: mui.CircularProgressIndicator()),
              error: (err, _) => mui.Center(
                child: mui.Column(
                  mainAxisSize: mui.MainAxisSize.min,
                  children: [
                    mui.Text('Ошибка загрузки чатов: $err'),
                    const mui.SizedBox(height: 12),
                    mui.FilledButton(
                      onPressed: () =>
                          ref.read(chatsProvider.notifier).refresh(),
                      child: const mui.Text('Повторить'),
                    ),
                  ],
                ),
              ),
              data: (chats) {
                if (chats.isEmpty) {
                  return const mui.Center(child: mui.Text('Чатов пока нет'));
                }
                return mui.RefreshIndicator(
                  onRefresh: () => ref.read(chatsProvider.notifier).refresh(),
                  child: mui.ListView.separated(
                    itemCount: chats.length,
                    separatorBuilder: (_, _) => const mui.Divider(height: 1),
                    itemBuilder: (context, index) {
                      final chat = chats[index];
                      final title = chat.title;
                      final isSelected = selectedIds.contains(chat.id);
                      return mui.ListTile(
                        selected: isSelected,
                        leading: mui.CircleAvatar(
                          child: isSelected
                              ? const mui.Icon(mui.Icons.check)
                              : mui.Text(
                                  title.isNotEmpty
                                      ? title[0].toUpperCase()
                                      : '?',
                                ),
                        ),
                        title: mui.Row(
                          children: [
                            mui.Expanded(child: mui.Text(title)),
                            if (chat.twinEnabled)
                              const mui.Padding(
                                padding: mui.EdgeInsets.only(left: 6),
                                child: mui.Icon(
                                  mui.Icons.auto_awesome,
                                  size: 16,
                                ),
                              ),
                          ],
                        ),
                        subtitle: mui.Text(
                          chat.lastMessagePreview ?? 'Нет сообщений',
                          maxLines: 1,
                          overflow: mui.TextOverflow.ellipsis,
                        ),
                        trailing: chat.unreadCount > 0
                            ? mui.Badge(
                                label: mui.Text('${chat.unreadCount}'),
                              )
                            : null,
                        onLongPress: () => ref
                            .read(chatSelectionProvider.notifier)
                            .toggle(chat.id),
                        onTap: () {
                          if (hasSelection) {
                            ref
                                .read(chatSelectionProvider.notifier)
                                .toggle(chat.id);
                          } else {
                            context
                                .push(AppRoutes.chatDetailPath(chat.id.uuid));
                          }
                        },
                      );
                    },
                  ),
                );
              },
            ),
          ),
        ],
      ),
    );
  }
}
