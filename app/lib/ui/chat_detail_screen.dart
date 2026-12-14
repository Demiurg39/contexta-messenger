import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart' as mui;
import 'package:uuid/uuid.dart';

import '../router/app_router.dart';
import '../state/chat_controller.dart';
import '../state/twin_memory_controller.dart';

class ChatDetailScreen extends ConsumerStatefulWidget {
  const ChatDetailScreen({super.key, required this.chatId});

  final UuidValue chatId;

  @override
  ConsumerState<ChatDetailScreen> createState() => _ChatDetailScreenState();
}

class _ChatDetailScreenState extends ConsumerState<ChatDetailScreen> {
  final _textController = mui.TextEditingController();
  bool _sending = false;

  @override
  void dispose() {
    _textController.dispose();
    super.dispose();
  }

  Future<void> _send() async {
    final text = _textController.text.trim();
    if (text.isEmpty || _sending) return;

    setState(() => _sending = true);
    try {
      final query = ChatMessagesQuery(chatId: widget.chatId);
      await ref.read(chatMessagesProvider(query).notifier).sendText(text: text);
      _textController.clear();
    } finally {
      if (mounted) setState(() => _sending = false);
    }
  }

  @override
  mui.Widget build(mui.BuildContext context) {
    final query = ChatMessagesQuery(chatId: widget.chatId);
    final messagesAsync = ref.watch(chatMessagesProvider(query));
    final twinFraudState = ref.watch(twinAndFraudProvider);
    final suggestedDraft = twinFraudState.draftByChat[widget.chatId];

    return mui.Scaffold(
      appBar: mui.AppBar(
        title: mui.Text('Чат ${widget.chatId.uuid.substring(0, 8)}'),
        actions: [
          mui.IconButton(
            tooltip: 'Информация о чате',
            icon: const mui.Icon(mui.Icons.info_outline),
            onPressed: () =>
                context.push(AppRoutes.chatInfoPath(widget.chatId.uuid)),
          ),
        ],
      ),
      body: mui.Column(
        children: [
          if (suggestedDraft != null && suggestedDraft.isNotEmpty)
            mui.Container(
              width: double.infinity,
              margin: const mui.EdgeInsets.fromLTRB(12, 8, 12, 0),
              padding: const mui.EdgeInsets.all(10),
              decoration: mui.BoxDecoration(
                color: mui.Theme.of(context).colorScheme.secondaryContainer,
                borderRadius: mui.BorderRadius.circular(12),
              ),
              child: mui.Row(
                children: [
                  const mui.Icon(mui.Icons.auto_awesome, size: 18),
                  const mui.SizedBox(width: 8),
                  mui.Expanded(
                    child: mui.Text(
                      'Черновик двойника: $suggestedDraft',
                      maxLines: 2,
                      overflow: mui.TextOverflow.ellipsis,
                    ),
                  ),
                  mui.TextButton(
                    onPressed: () {
                      _textController.text = suggestedDraft;
                      ref
                          .read(twinAndFraudProvider.notifier)
                          .consumeDraft(widget.chatId);
                    },
                    child: const mui.Text('Вставить'),
                  ),
                ],
              ),
            ),
          mui.Expanded(
            child: messagesAsync.when(
              loading: () =>
                  const mui.Center(child: mui.CircularProgressIndicator()),
              error: (err, _) => mui.Center(child: mui.Text('Ошибка: $err')),
              data: (messages) {
                if (messages.isEmpty) {
                  return const mui.Center(child: mui.Text('Сообщений пока нет'));
                }
                return mui.ListView.builder(
                  padding: const mui.EdgeInsets.all(12),
                  itemCount: messages.length,
                  itemBuilder: (context, index) {
                    final msg = messages[index];
                    final body = msg.text ??
                        msg.transcript ??
                        msg.attachment?.fileName ??
                        '[Вложение]';
                    return mui.Card(
                      margin: const mui.EdgeInsets.symmetric(vertical: 4),
                      child: mui.ListTile(
                        title: mui.Text(body),
                        subtitle: mui.Text(
                          msg.sentByTwin
                              ? 'Двойник • ${msg.createdAt}'
                              : '${msg.createdAt}',
                        ),
                      ),
                    );
                  },
                );
              },
            ),
          ),
          mui.SafeArea(
            child: mui.Padding(
              padding: const mui.EdgeInsets.all(8),
              child: mui.Row(
                children: [
                  mui.Expanded(
                    child: mui.TextField(
                      controller: _textController,
                      decoration: const mui.InputDecoration(
                        hintText: 'Введите сообщение...',
                        border: mui.OutlineInputBorder(),
                      ),
                      onSubmitted: (_) => _send(),
                    ),
                  ),
                  const mui.SizedBox(width: 8),
                  mui.IconButton.filled(
                    onPressed: _sending ? null : _send,
                    icon: const mui.Icon(mui.Icons.send),
                  ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}
