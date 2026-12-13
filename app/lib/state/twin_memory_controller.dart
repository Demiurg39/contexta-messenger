import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:uuid/uuid.dart';

import '../src/rust/api/events.dart';
import '../src/rust/third_party/contexta_common/models.dart';
import 'app_providers.dart';
import 'chat_controller.dart';

class SearchState {
  const SearchState({
    this.query = '',
    this.parsed,
    this.response,
    this.isLoading = false,
    this.error,
  });

  final String query;
  final ParsedSearchQuery? parsed;
  final SearchResponseDto? response;
  final bool isLoading;
  final Object? error;

  SearchState copyWith({
    String? query,
    ParsedSearchQuery? parsed,
    SearchResponseDto? response,
    bool? isLoading,
    Object? error = _sentinel,
  }) {
    return SearchState(
      query: query ?? this.query,
      parsed: parsed ?? this.parsed,
      response: response ?? this.response,
      isLoading: isLoading ?? this.isLoading,
      error: identical(error, _sentinel) ? this.error : error,
    );
  }

  static const Object _sentinel = Object();
}

class SearchControllerNotifier extends Notifier<SearchState> {
  @override
  SearchState build() => const SearchState();

  Future<void> runSearch(String rawQuery, {UuidValue? chatId}) async {
    final trimmed = rawQuery.trim();
    if (trimmed.isEmpty) {
      state = const SearchState();
      return;
    }

    state = state.copyWith(
      query: rawQuery,
      isLoading: true,
      error: null,
    );

    try {
      final repo = ref.read(searchAndMemoryRepositoryProvider);
      final parsed = await repo.parseQuery(raw: rawQuery);
      final response = await repo.search(query: rawQuery, chatId: chatId);
      state = state.copyWith(
        query: rawQuery,
        parsed: parsed,
        response: response,
        isLoading: false,
        error: null,
      );
    } catch (e) {
      state = state.copyWith(
        isLoading: false,
        error: e,
      );
    }
  }

  void clear() {
    state = const SearchState();
  }
}

final searchControllerProvider =
    NotifierProvider<SearchControllerNotifier, SearchState>(
  SearchControllerNotifier.new,
);

class TwinSettingsNotifier extends AsyncNotifier<TwinSettingsDto> {
  @override
  Future<TwinSettingsDto> build() {
    return ref.read(twinAndEventsRepositoryProvider).getTwinSettings();
  }

  Future<void> updateSettings({
    required bool enabled,
    required TwinMode mode,
    required String personaPrompt,
    String? activeFrom,
    String? activeUntil,
    required int autoReplyDelaySecs,
  }) async {
    state = const AsyncLoading();
    state = await AsyncValue.guard(
      () => ref.read(twinAndEventsRepositoryProvider).updateTwinSettings(
            enabled: enabled,
            mode: mode,
            personaPrompt: personaPrompt,
            activeFrom: activeFrom,
            activeUntil: activeUntil,
            autoReplyDelaySecs: autoReplyDelaySecs,
          ),
    );
  }

  Future<void> dismissAlert(UuidValue alertId) async {
    await ref
        .read(twinAndEventsRepositoryProvider)
        .dismissFraudAlert(alertId: alertId);
  }

  Future<void> blockUser(UuidValue userId) async {
    await ref.read(twinAndEventsRepositoryProvider).blockUser(userId: userId);
  }
}

final twinSettingsProvider =
    AsyncNotifierProvider<TwinSettingsNotifier, TwinSettingsDto>(
  TwinSettingsNotifier.new,
);

final memoryToggleProvider = Provider<Future<MemoryItemDto> Function({
  required UuidValue memoryId,
  required bool isDone,
})>((ref) {
  ref.listen<AsyncValue<ServerEvent>>(serverEventsStreamProvider, (_, next) {
    next.whenData((event) {
      if (event case ServerEvent_MemoryUpdated()) {
        ref.invalidate(searchControllerProvider);
      }
    });
  });

  return ({required memoryId, required isDone}) => ref
      .read(searchAndMemoryRepositoryProvider)
      .toggleMemoryDone(memoryId: memoryId, isDone: isDone);
});
