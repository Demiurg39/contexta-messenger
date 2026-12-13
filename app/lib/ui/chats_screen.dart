import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

import '../router/app_router.dart';
import '../state/chat_controller.dart';

class ChatsScreen extends ConsumerWidget {
  const ChatsScreen({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final chatsAsync = ref.watch(chatsProvider);

    return Scaffold(
      appBar: AppBar(
        title: const Text('Contexta'),
        actions: [
          IconButton(
            tooltip: 'Поиск и память',
            icon: const Icon(Icons.search),
            onPressed: () => context.push(AppRoutes.search),
          ),
          IconButton(
            tooltip: 'Настройки и двойник',
            icon: const Icon(Icons.settings),
            onPressed: () => context.push(AppRoutes.settings),
          ),
        ],
      ),
      body: chatsAsync.when(
        loading: () => const Center(child: CircularProgressIndicator()),
        error: (err, _) => Center(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              Text('Ошибка загрузки чатов: $err'),
              const SizedBox(height: 12),
              FilledButton(
                onPressed: () => ref.read(chatsProvider.notifier).refresh(),
                child: const Text('Повторить'),
              ),
            ],
          ),
        ),
        data: (chats) {
          if (chats.isEmpty) {
            return const Center(child: Text('Чатов пока нет'));
          }
          return RefreshIndicator(
            onRefresh: () => ref.read(chatsProvider.notifier).refresh(),
            child: ListView.separated(
              itemCount: chats.length,
              separatorBuilder: (_, _) => const Divider(height: 1),
              itemBuilder: (context, index) {
                final chat = chats[index];
                final title = chat.title;
                return ListTile(
                  leading: CircleAvatar(
                    child: Text(
                      title.isNotEmpty ? title[0].toUpperCase() : '?',
                    ),
                  ),
                  title: Text(title),
                  subtitle: Text(
                    chat.lastMessagePreview ?? 'Нет сообщений',
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                  trailing: chat.unreadCount > 0
                      ? Badge(label: Text('${chat.unreadCount}'))
                      : null,
                  onTap: () => context.push('/chats/${chat.id}'),
                );
              },
            ),
          );
        },
      ),
    );
  }
}
