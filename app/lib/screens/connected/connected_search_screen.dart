import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:uuid/uuid.dart';

import '../../router/app_router.dart';
import '../../state/chat_controller.dart';
import '../../state/twin_memory_controller.dart';
import '../search/search_screen.dart';
import 'ui_mappers.dart';

class ConnectedSearchScreen extends ConsumerStatefulWidget {
  const ConnectedSearchScreen({
    super.key,
    this.chatId,
    this.scopeLabel,
  });

  final UuidValue? chatId;
  final String? scopeLabel;

  @override
  ConsumerState<ConnectedSearchScreen> createState() =>
      _ConnectedSearchScreenState();
}

class _ConnectedSearchScreenState extends ConsumerState<ConnectedSearchScreen> {
  Timer? _debounce;

  @override
  void dispose() {
    _debounce?.cancel();
    super.dispose();
  }

  void _onQueryChanged(String value) {
    _debounce?.cancel();
    if (value.trim().isEmpty) {
      ref.read(searchControllerProvider.notifier).clear();
      return;
    }
    _debounce = Timer(const Duration(milliseconds: 280), () {
      if (!mounted) return;
      ref
          .read(searchControllerProvider.notifier)
          .runSearch(value, chatId: widget.chatId);
    });
  }

  void _openCompositeHit(String compositeId) {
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
  Widget build(BuildContext context) {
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
      scopeLabel: widget.scopeLabel,
      isLoading: searchState.isLoading,
      showFirstOpenTooltip: !seenOnboarding,
      onDismissTooltip: () =>
          ref.read(hasSeenSearchOnboardingProvider.notifier).markSeen(),
      onQueryChanged: _onQueryChanged,
      aiAnswerText: response?.aiAnswer,
      citations: citationsSource,
      matches: matches,
      onSelectMatch: (item) => _openCompositeHit(item.id),
      onSelectCitation: _openCompositeHit,
    );
  }
}
