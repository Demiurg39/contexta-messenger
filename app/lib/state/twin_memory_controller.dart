import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'package:uuid/uuid.dart';

import '../src/rust/api/events.dart';
import '../src/rust/third_party/contexta_common/models.dart';
import 'app_providers.dart';
import 'chat_controller.dart';

const String _kHasSeenSearchOnboarding = 'has_seen_search_onboarding';

class SearchOnboardingNotifier extends Notifier<bool> {
  @override
  bool build() {
    _loadInitial();
    return false;
  }

  Future<void> _loadInitial() async {
    final prefs = await SharedPreferences.getInstance();
    final seen = prefs.getBool(_kHasSeenSearchOnboarding) ?? false;
    if (seen != state) {
      state = seen;
    }
  }

  Future<void> markSeen() async {
    state = true;
    final prefs = await SharedPreferences.getInstance();
    await prefs.setBool(_kHasSeenSearchOnboarding, true);
  }

  Future<void> reset() async {
    state = false;
    final prefs = await SharedPreferences.getInstance();
    await prefs.setBool(_kHasSeenSearchOnboarding, false);
  }
}

final hasSeenSearchOnboardingProvider =
    NotifierProvider<SearchOnboardingNotifier, bool>(
  SearchOnboardingNotifier.new,
);

class SearchState {
  const SearchState({
    this.query = '',
    this.parsed,
    this.response,
    this.isExactMode = false,
    this.isLoading = false,
    this.error,
  });

  final String query;
  final ParsedSearchQuery? parsed;
  final SearchResponseDto? response;
  final bool isExactMode;
  final bool isLoading;
  final Object? error;

  SearchState copyWith({
    String? query,
    ParsedSearchQuery? parsed,
    SearchResponseDto? response,
    bool? isExactMode,
    bool? isLoading,
    Object? error = _sentinel,
  }) {
    return SearchState(
      query: query ?? this.query,
      parsed: parsed ?? this.parsed,
      response: response ?? this.response,
      isExactMode: isExactMode ?? this.isExactMode,
      isLoading: isLoading ?? this.isLoading,
      error: identical(error, _sentinel) ? this.error : error,
    );
  }

  static const Object _sentinel = Object();
}

class SearchControllerNotifier extends Notifier<SearchState> {
  @override
  SearchState build() => const SearchState();

  static bool isQuotedExactQuery(String raw) {
    final trimmed = raw.trim();
    return trimmed.length >= 2 &&
        trimmed.startsWith('"') &&
        trimmed.endsWith('"');
  }

  Future<void> runSearch(String rawQuery, {UuidValue? chatId}) async {
    final trimmed = rawQuery.trim();
    if (trimmed.isEmpty) {
      state = const SearchState();
      return;
    }

    final exactByQuotes = isQuotedExactQuery(trimmed);

    state = state.copyWith(
      query: rawQuery,
      isExactMode: exactByQuotes,
      isLoading: true,
      error: null,
    );

    try {
      final repo = ref.read(searchAndMemoryRepositoryProvider);
      final parsed = await repo.parseQuery(raw: rawQuery);
      final response = await repo.search(query: rawQuery, chatId: chatId);
      final resolvedExact =
          exactByQuotes || parsed.mode == SearchQueryMode.exact;

      state = state.copyWith(
        query: rawQuery,
        parsed: parsed,
        response: response,
        isExactMode: resolvedExact,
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

class TwinDraftSuggestion {
  const TwinDraftSuggestion({
    required this.chatId,
    required this.suggestedText,
  });

  final UuidValue chatId;
  final String suggestedText;
}

class TwinAndFraudState {
  const TwinAndFraudState({
    this.fraudAlerts = const <FraudAlertDto>[],
    this.blockedUserIds = const <UuidValue>{},
    this.draftByChat = const <UuidValue, String>{},
  });

  final List<FraudAlertDto> fraudAlerts;
  final Set<UuidValue> blockedUserIds;
  final Map<UuidValue, String> draftByChat;

  TwinAndFraudState copyWith({
    List<FraudAlertDto>? fraudAlerts,
    Set<UuidValue>? blockedUserIds,
    Map<UuidValue, String>? draftByChat,
  }) {
    return TwinAndFraudState(
      fraudAlerts: fraudAlerts ?? this.fraudAlerts,
      blockedUserIds: blockedUserIds ?? this.blockedUserIds,
      draftByChat: draftByChat ?? this.draftByChat,
    );
  }
}

class TwinAndFraudNotifier extends Notifier<TwinAndFraudState> {
  @override
  TwinAndFraudState build() {
    ref.onDispose(() {
      for (final timer in _draftDebounceTimers.values) {
        timer.cancel();
      }
      _draftDebounceTimers.clear();
      _pendingDrafts.clear();
    });
    ref.listen<AsyncValue<ServerEvent>>(serverEventsStreamProvider, (_, next) {
      next.whenData(_onEvent);
    });
    return const TwinAndFraudState();
  }

  void _onEvent(ServerEvent event) {
    if (event case ServerEvent_FraudAlertRaised(:final alert)) {
      if (alert.isDismissed) return;
      final exists = state.fraudAlerts.any((item) => item.id == alert.id);
      if (!exists) {
        state = state.copyWith(
          fraudAlerts: [alert, ...state.fraudAlerts],
        );
      }
    } else if (event case ServerEvent_TwinDraftSuggested(
      :final chatId,
      :final suggestedText,
    )) {
      _scheduleDraftUpdate(chatId, suggestedText);
    }
  }

  final Map<UuidValue, Timer> _draftDebounceTimers = <UuidValue, Timer>{};
  final Map<UuidValue, String> _pendingDrafts = <UuidValue, String>{};

  void _scheduleDraftUpdate(UuidValue chatId, String suggestedText) {
    _pendingDrafts[chatId] = suggestedText;
    _draftDebounceTimers[chatId]?.cancel();
    _draftDebounceTimers[chatId] = Timer(const Duration(milliseconds: 250), () {
      final text = _pendingDrafts.remove(chatId);
      _draftDebounceTimers.remove(chatId);
      if (text == null) return;
      final nextDrafts = Map<UuidValue, String>.from(state.draftByChat);
      nextDrafts[chatId] = text;
      state = state.copyWith(draftByChat: nextDrafts);
    });
  }

  void consumeDraft(UuidValue chatId) {
    _draftDebounceTimers[chatId]?.cancel();
    _draftDebounceTimers.remove(chatId);
    _pendingDrafts.remove(chatId);
    if (!state.draftByChat.containsKey(chatId)) return;
    final nextDrafts = Map<UuidValue, String>.from(state.draftByChat);
    nextDrafts.remove(chatId);
    state = state.copyWith(draftByChat: nextDrafts);
  }

  Future<void> dismissAlert(UuidValue alertId) async {
    await ref
        .read(twinAndEventsRepositoryProvider)
        .dismissFraudAlert(alertId: alertId);
    state = state.copyWith(
      fraudAlerts: state.fraudAlerts.where((a) => a.id != alertId).toList(),
    );
  }

  Future<void> blockUser(UuidValue userId) async {
    await ref.read(twinAndEventsRepositoryProvider).blockUser(userId: userId);
    state = state.copyWith(
      blockedUserIds: {...state.blockedUserIds, userId},
    );
  }
}

final twinAndFraudProvider =
    NotifierProvider<TwinAndFraudNotifier, TwinAndFraudState>(
  TwinAndFraudNotifier.new,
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
    await ref.read(twinAndFraudProvider.notifier).dismissAlert(alertId);
  }

  Future<void> blockUser(UuidValue userId) async {
    await ref.read(twinAndFraudProvider.notifier).blockUser(userId);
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
        ref.invalidate(chatInfoProvider);
      }
    });
  });

  return ({required memoryId, required isDone}) => ref
      .read(searchAndMemoryRepositoryProvider)
      .toggleMemoryDone(memoryId: memoryId, isDone: isDone);
});
