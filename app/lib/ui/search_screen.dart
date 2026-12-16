import 'package:flutter/widgets.dart' as fw;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart' as mui;

import '../router/app_router.dart';
import '../src/rust/third_party/contexta_common/models.dart';
import '../state/twin_memory_controller.dart';

class SearchScreen extends ConsumerStatefulWidget {
  const SearchScreen({super.key});

  @override
  ConsumerState<SearchScreen> createState() => _SearchScreenState();
}

class _SearchScreenState extends ConsumerState<SearchScreen> {
  final _queryController = mui.TextEditingController();

  @override
  void dispose() {
    _queryController.dispose();
    super.dispose();
  }

  Future<void> _submit() async {
    await ref.read(hasSeenSearchOnboardingProvider.notifier).markSeen();
    await ref
        .read(searchControllerProvider.notifier)
        .runSearch(_queryController.text);
  }

  @override
  fw.Widget build(fw.BuildContext context) {
    final searchState = ref.watch(searchControllerProvider);
    final hasSeenOnboarding = ref.watch(hasSeenSearchOnboardingProvider);

    return mui.Scaffold(
      appBar: mui.AppBar(title: const mui.Text('Поиск и память')),
      body: mui.Padding(
        padding: const mui.EdgeInsets.all(12),
        child: mui.Column(
          children: [
            if (!hasSeenOnboarding)
              mui.Card(
                margin: const mui.EdgeInsets.only(bottom: 10),
                child: mui.ListTile(
                  leading: const mui.Icon(mui.Icons.tips_and_updates),
                  title: const mui.Text('Совет по поиску'),
                  subtitle: const mui.Text(
                    'Обычный запрос ищет по смыслу, а запрос в кавычках "фраза" — точное совпадение.',
                  ),
                  trailing: mui.TextButton(
                    onPressed: () => ref
                        .read(hasSeenSearchOnboardingProvider.notifier)
                        .markSeen(),
                    child: const mui.Text('Понятно'),
                  ),
                ),
              ),
            mui.Row(
              children: [
                mui.Expanded(
                  child: mui.TextField(
                    controller: _queryController,
                    decoration: const mui.InputDecoration(
                      hintText: 'Найти сообщения или "точную фразу"...',
                      border: mui.OutlineInputBorder(),
                    ),
                    onSubmitted: (_) => _submit(),
                  ),
                ),
                const mui.SizedBox(width: 8),
                mui.IconButton.filled(
                  onPressed: _submit,
                  icon: const mui.Icon(mui.Icons.search),
                ),
                if (searchState.query.isNotEmpty) ...[
                  const mui.SizedBox(width: 4),
                  mui.IconButton(
                    tooltip: 'Очистить',
                    onPressed: () {
                      _queryController.clear();
                      ref.read(searchControllerProvider.notifier).clear();
                    },
                    icon: const mui.Icon(mui.Icons.clear),
                  ),
                ],
              ],
            ),
            if (searchState.parsed != null) ...[
              const mui.SizedBox(height: 8),
              mui.Align(
                alignment: mui.Alignment.centerLeft,
                child: mui.Text(
                  searchState.isExactMode
                      ? 'Режим: точное совпадение ("${searchState.parsed!.query}")'
                      : 'Режим: семантический (${searchState.parsed!.query})',
                  style: mui.Theme.of(context).textTheme.bodySmall,
                ),
              ),
            ],
            const mui.SizedBox(height: 12),
            mui.Expanded(
              child: searchState.isLoading
                  ? const mui.Center(child: mui.CircularProgressIndicator())
                  : searchState.error != null
                      ? mui.Center(
                          child: mui.Text('Ошибка поиска: ${searchState.error}'),
                        )
                      : searchState.response == null
                          ? const mui.Center(
                              child: mui.Text('Введите запрос для поиска'),
                            )
                          : _SearchResultsList(
                              response: searchState.response!,
                            ),
            ),
          ],
        ),
      ),
    );
  }
}

class _SearchResultsList extends fw.StatelessWidget {
  const _SearchResultsList({required this.response});

  final SearchResponseDto response;

  @override
  fw.Widget build(fw.BuildContext context) {
    final results = response.results;

    if (results.isEmpty) {
      return const mui.Center(child: mui.Text('Ничего не найдено'));
    }

    return mui.ListView(
      children: [
        if (response.aiAnswer != null && response.aiAnswer!.isNotEmpty) ...[
          mui.Card(
            child: mui.Padding(
              padding: const mui.EdgeInsets.all(12),
              child: mui.Text(response.aiAnswer!),
            ),
          ),
          const mui.SizedBox(height: 8),
        ],
        ...results.map((item) {
          final msg = item.message;
          final body = item.snippet ??
              msg.text ??
              msg.transcript ??
              msg.attachment?.fileName ??
              '[Сообщение]';
          return mui.Card(
            margin: const mui.EdgeInsets.symmetric(vertical: 4),
            child: mui.ListTile(
              title: mui.Text(body),
              subtitle: mui.Text('${item.chatTitle} • ${msg.createdAt}'),
              onTap: () =>
                  context.push(AppRoutes.chatDetailPath(msg.chatId.uuid)),
            ),
          );
        }),
      ],
    );
  }
}
