import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../state/twin_memory_controller.dart';

class SearchScreen extends ConsumerStatefulWidget {
  const SearchScreen({super.key});

  @override
  ConsumerState<SearchScreen> createState() => _SearchScreenState();
}

class _SearchScreenState extends ConsumerState<SearchScreen> {
  final _queryController = TextEditingController();

  @override
  void dispose() {
    _queryController.dispose();
    super.dispose();
  }

  Future<void> _submit() async {
    await ref
        .read(searchControllerProvider.notifier)
        .runSearch(_queryController.text);
  }

  @override
  Widget build(BuildContext context) {
    final searchState = ref.watch(searchControllerProvider);
    final toggleMemory = ref.watch(memoryToggleProvider);

    return Scaffold(
      appBar: AppBar(title: const Text('Поиск и память')),
      body: Padding(
        padding: const EdgeInsets.all(12),
        child: Column(
          children: [
            Row(
              children: [
                Expanded(
                  child: TextField(
                    controller: _queryController,
                    decoration: const InputDecoration(
                      hintText: 'Найти сообщения или задачи в памяти...',
                      border: OutlineInputBorder(),
                    ),
                    onSubmitted: (_) => _submit(),
                  ),
                ),
                const SizedBox(width: 8),
                IconButton.filled(
                  onPressed: _submit,
                  icon: const Icon(Icons.search),
                ),
                if (searchState.query.isNotEmpty) ...[
                  const SizedBox(width: 4),
                  IconButton(
                    tooltip: 'Очистить',
                    onPressed: () {
                      _queryController.clear();
                      ref.read(searchControllerProvider.notifier).clear();
                    },
                    icon: const Icon(Icons.clear),
                  ),
                ],
              ],
            ),
            if (searchState.parsed != null) ...[
              const SizedBox(height: 8),
              Align(
                alignment: Alignment.centerLeft,
                child: Text(
                  'Распознано: ${searchState.parsed}',
                  style: Theme.of(context).textTheme.bodySmall,
                ),
              ),
            ],
            const SizedBox(height: 12),
            Expanded(
              child: searchState.isLoading
                  ? const Center(child: CircularProgressIndicator())
                  : searchState.error != null
                      ? Center(child: Text('Ошибка поиска: ${searchState.error}'))
                      : searchState.response == null
                          ? const Center(
                              child: Text('Введите запрос для поиска'),
                            )
                          : _SearchResultsList(
                              response: searchState.response!,
                              onToggleMemory: (id, done) async {
                                await toggleMemory(memoryId: id, isDone: done);
                                await _submit();
                              },
                            ),
            ),
          ],
        ),
      ),
    );
  }
}

class _SearchResultsList extends StatelessWidget {
  const _SearchResultsList({
    required this.response,
    required this.onToggleMemory,
  });

  final dynamic response;
  final Future<void> Function(dynamic id, bool isDone) onToggleMemory;

  @override
  Widget build(BuildContext context) {
    final messages = (response.messages as List?) ?? const [];
    final memories = (response.memories as List?) ?? const [];

    if (messages.isEmpty && memories.isEmpty) {
      return const Center(child: Text('Ничего не найдено'));
    }

    return ListView(
      children: [
        if (memories.isNotEmpty) ...[
          Text(
            'Память (${memories.length})',
            style: Theme.of(context).textTheme.titleMedium,
          ),
          const SizedBox(height: 4),
          ...memories.map((item) {
            final title = item.title ?? item.content ?? item.text ?? '$item';
            final isDone = (item.isDone as bool?) ?? false;
            return Card(
              child: CheckboxListTile(
                value: isDone,
                title: Text('$title'),
                onChanged: (val) {
                  if (val != null) {
                    onToggleMemory(item.id, val);
                  }
                },
              ),
            );
          }),
          const SizedBox(height: 12),
        ],
        if (messages.isNotEmpty) ...[
          Text(
            'Сообщения (${messages.length})',
            style: Theme.of(context).textTheme.titleMedium,
          ),
          const SizedBox(height: 4),
          ...messages.map((msg) {
            final body = msg.text ??
                msg.transcript ??
                msg.attachment?.fileName ??
                '$msg';
            return Card(
              child: ListTile(
                title: Text('$body'),
                subtitle: Text('${msg.createdAt ?? ''}'),
              ),
            );
          }),
        ],
      ],
    );
  }
}
