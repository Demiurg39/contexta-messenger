import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:uuid/uuid.dart';

import '../../router/app_router.dart';
import '../../state/chat_controller.dart';
import '../../state/twin_memory_controller.dart';
import '../search/search_screen.dart';
import 'ui_mappers.dart';

class ConnectedSearchScreen extends ConsumerWidget {
  const ConnectedSearchScreen({
    super.key,
    this.chatId,
    this.scopeLabel,
  });

  final UuidValue? chatId;
  final String? scopeLabel;

  void _openCompositeHit(
    BuildContext context,
    WidgetRef ref,
    String compositeId,
  ) {
    final parts = compositeId.split(':');
    if (parts.length != 2) return;
    final chatUuid = UuidValue.fromString(parts[0]);
    final msgUuid = UuidValue.fromString(parts[1]);
    ref
        .read(chatMessagesProvider(ChatMessagesQuery(chatId: chatUuid)).notifier)
        .requestScrollToMessage(msgUuid);
    context.push(AppRoutes.chatDetailPath(chatUuid.uuid));
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final searchState = ref.watch(searchControllerProvider);
    final seenOnboarding = ref.watch(hasSeenSearchOnboardingProvider);

    final response = searchState.response;
    final matches =
        response?.results.map(mapSearchResult).toList() ?? const [];
    final citationsSource = response == null
        ? const <SearchCitationModel>[]
        : (response.citations.isNotEmpty
                ? response.citations
                : response.results.take(3))
            .map(mapSearchCitation)
            .toList();

    return SearchScreen(
      scopeLabel: scopeLabel,
      isLoading: searchState.isLoading,
      hasSubmitted: searchState.query.trim().isNotEmpty,
      showFirstOpenTooltip: !seenOnboarding,
      onDismissTooltip: () =>
          ref.read(hasSeenSearchOnboardingProvider.notifier).markSeen(),
      onSearchSubmitted: (query) => ref
          .read(searchControllerProvider.notifier)
          .runSearch(query, chatId: chatId),
      onClear: () => ref.read(searchControllerProvider.notifier).clear(),
      aiAnswerText: response?.aiAnswer,
      citations: citationsSource,
      matches: matches,
      onSelectMatch: (item) => _openCompositeHit(context, ref, item.id),
      onSelectCitation: (id) => _openCompositeHit(context, ref, id),
    );
  }
}
