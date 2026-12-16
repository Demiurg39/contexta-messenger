import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart' as mui;
import 'package:uuid/uuid.dart';

import '../state/chat_controller.dart';
import '../state/twin_memory_controller.dart';

class ChatInfoScreen extends ConsumerWidget {
  const ChatInfoScreen({required this.chatId, super.key});

  final UuidValue chatId;

  @override
  mui.Widget build(mui.BuildContext context, WidgetRef ref) {
    final infoAsync = ref.watch(chatInfoProvider(chatId));
    final twinFraudState = ref.watch(twinAndFraudProvider);
    final toggleMemory = ref.read(memoryToggleProvider);

    return mui.Scaffold(
      appBar: mui.AppBar(
        title: const mui.Text('Информация о чате'),
        actions: [
          mui.IconButton(
            tooltip: 'Обновить',
            icon: const mui.Icon(mui.Icons.refresh),
            onPressed: () {
              ref.invalidate(chatInfoProvider(chatId));
              ref.invalidate(twinAndFraudProvider);
            },
          ),
        ],
      ),
      body: infoAsync.when(
        loading: () => const mui.Center(child: mui.CircularProgressIndicator()),
        error: (err, _) => mui.Center(child: mui.Text('Ошибка: $err')),
        data: (info) {
          final memories = info.memories;

          return mui.ListView(
            padding: const mui.EdgeInsets.all(16),
            children: [
              mui.Card(
                child: mui.Padding(
                  padding: const mui.EdgeInsets.all(16),
                  child: mui.Column(
                    crossAxisAlignment: mui.CrossAxisAlignment.start,
                    children: [
                      mui.Text(
                        info.chat.title,
                        style: mui.Theme.of(context).textTheme.titleLarge,
                      ),
                      const mui.SizedBox(height: 8),
                      mui.Text(
                        'ID чата: ${info.chat.id.uuid}',
                        style: mui.Theme.of(context).textTheme.bodySmall,
                      ),
                    ],
                  ),
                ),
              ),
              const mui.SizedBox(height: 12),
              mui.Card(
                child: mui.ListTile(
                  leading: const mui.Icon(mui.Icons.smart_toy_outlined),
                  title: const mui.Text('Двойник и антифрод'),
                  subtitle: mui.Text(twinFraudState.toString()),
                ),
              ),
              const mui.SizedBox(height: 16),
              mui.Text(
                'Задачи и память (${memories.length})',
                style: mui.Theme.of(context).textTheme.titleMedium,
              ),
              const mui.SizedBox(height: 8),
              if (memories.isEmpty)
                const mui.Card(
                  child: mui.ListTile(
                    leading: mui.Icon(mui.Icons.psychology_outlined),
                    title: mui.Text('Заметок и задач пока нет'),
                  ),
                )
              else
                ...memories.map(
                  (item) => mui.Card(
                    child: mui.CheckboxListTile(
                      value: item.isDone,
                      title: mui.Text(item.content),
                      subtitle: mui.Text(item.id.uuid),
                      onChanged: (checked) async {
                        if (checked == null) return;
                        await toggleMemory(
                          memoryId: item.id,
                          isDone: checked,
                        );
                        ref.invalidate(chatInfoProvider(chatId));
                      },
                    ),
                  ),
                ),
            ],
          );
        },
      ),
    );
  }
}
