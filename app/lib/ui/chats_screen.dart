import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart' as mui;

import '../router/app_router.dart';
import '../state/auth_controller.dart';
import '../state/chat_controller.dart';
import '../state/theme_notifier.dart';

class ChatsScreen extends ConsumerWidget {
  const ChatsScreen({super.key});

  @override
  mui.Widget build(mui.BuildContext context, WidgetRef ref) {
    final chatsAsync = ref.watch(chatsProvider);
    final themeState = ref.watch(themeNotifierProvider);
    final authState = ref.watch(authControllerProvider);
    final username = authState.profile?.username;

    return mui.Scaffold(
      appBar: mui.AppBar(
        title: mui.Column(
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
        actions: [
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
      body: chatsAsync.when(
        loading: () => const mui.Center(child: mui.CircularProgressIndicator()),
        error: (err, _) => mui.Center(
          child: mui.Column(
            mainAxisSize: mui.MainAxisSize.min,
            children: [
              mui.Text('Ошибка загрузки чатов: $err'),
              const mui.SizedBox(height: 12),
              mui.FilledButton(
                onPressed: () => ref.read(chatsProvider.notifier).refresh(),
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
                return mui.ListTile(
                  leading: mui.CircleAvatar(
                    child: mui.Text(
                      title.isNotEmpty ? title[0].toUpperCase() : '?',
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
                      ? mui.Badge(label: mui.Text('${chat.unreadCount}'))
                      : null,
                  onTap: () =>
                      context.push(AppRoutes.chatDetailPath(chat.id.uuid)),
                );
              },
            ),
          );
        },
      ),
    );
  }
}
