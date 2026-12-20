import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'package:uuid/uuid.dart';

import '../src/rust/api/events.dart';
import '../src/rust/third_party/contexta_common/models.dart';
import 'app_providers.dart';
import 'auth_controller.dart';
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
  int _requestSeq = 0;

  @override
  SearchState build() {
    ref.watch(authSessionKeyProvider);
    return const SearchState();
  }

  static bool isQuotedExactQuery(String raw) {
    final trimmed = raw.trim();
    return trimmed.length >= 2 &&
        trimmed.startsWith('"') &&
        trimmed.endsWith('"');
  }

  Future<void> runSearch(String rawQuery, {UuidValue? chatId}) async {
    final trimmed = rawQuery.trim();
    if (trimmed.isEmpty) {
      clear();
      return;
    }

    final seq = ++_requestSeq;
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
      if (seq != _requestSeq) return;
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
      if (seq != _requestSeq) return;
      state = state.copyWith(
        isLoading: false,
        error: e,
      );
    }
  }

  void clear() {
    _requestSeq++;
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
    this.needsOwnerByChat = const <UuidValue, String>{},
  });

  final List<FraudAlertDto> fraudAlerts;
  final Set<UuidValue> blockedUserIds;
  final Map<UuidValue, String> draftByChat;
  final Map<UuidValue, String> needsOwnerByChat;

  FraudAlertDto? alertForChat(UuidValue chatId) {
    final target = chatId.uuid.toLowerCase();
    for (final alert in fraudAlerts) {
      if (!alert.isDismissed && alert.chatId.uuid.toLowerCase() == target) {
        return alert;
      }
    }
    return null;
  }

  String? draftForChat(UuidValue chatId) {
    final direct = draftByChat[chatId];
    if (direct != null) return direct;
    final target = chatId.uuid.toLowerCase();
    for (final entry in draftByChat.entries) {
      if (entry.key.uuid.toLowerCase() == target) {
        return entry.value;
      }
    }
    return null;
  }

  String? needsOwnerReasonForChat(UuidValue chatId) {
    final direct = needsOwnerByChat[chatId];
    if (direct != null) return direct;
    final target = chatId.uuid.toLowerCase();
    for (final entry in needsOwnerByChat.entries) {
      if (entry.key.uuid.toLowerCase() == target) {
        return entry.value;
      }
    }
    return null;
  }

  TwinAndFraudState copyWith({
    List<FraudAlertDto>? fraudAlerts,
    Set<UuidValue>? blockedUserIds,
    Map<UuidValue, String>? draftByChat,
    Map<UuidValue, String>? needsOwnerByChat,
  }) {
    return TwinAndFraudState(
      fraudAlerts: fraudAlerts ?? this.fraudAlerts,
      blockedUserIds: blockedUserIds ?? this.blockedUserIds,
      draftByChat: draftByChat ?? this.draftByChat,
      needsOwnerByChat: needsOwnerByChat ?? this.needsOwnerByChat,
    );
  }
}

class TwinAndFraudNotifier extends Notifier<TwinAndFraudState> {
  int _sessionGen = 0;

  @override
  TwinAndFraudState build() {
    final (isAuthenticated, _, _) = ref.watch(authSessionKeyProvider);
    final gen = ++_sessionGen;
    if (!isAuthenticated) {
      return const TwinAndFraudState();
    }
    ref.listen<AsyncValue<ServerEvent>>(serverEventsStreamProvider, (_, next) {
      next.whenData(_onEvent);
    });
    Future.microtask(() => loadAllAlerts(expectedGen: gen));
    return const TwinAndFraudState();
  }

  Future<void> loadAllAlerts({int? expectedGen}) async {
    final gen = expectedGen ?? _sessionGen;
    try {
      final fetched = await ref
          .read(twinAndEventsRepositoryProvider)
          .getFraudAlerts();
      if (gen != _sessionGen) return;
      final active = fetched.where((a) => !a.isDismissed).toList();
      final merged = <FraudAlertDto>[...active];
      final seenIds = active.map((a) => a.id.uuid.toLowerCase()).toSet();
      for (final existing in state.fraudAlerts) {
        if (!existing.isDismissed &&
            seenIds.add(existing.id.uuid.toLowerCase())) {
          merged.add(existing);
        }
      }
      state = state.copyWith(fraudAlerts: merged);
    } catch (_) {
      // Keep live alerts intact if initial fetch fails transiently.
    }
  }

  Future<void> loadAlertsForChat(UuidValue chatId) async {
    final gen = _sessionGen;
    try {
      final fetched = await ref
          .read(twinAndEventsRepositoryProvider)
          .getFraudAlerts(chatId: chatId);
      if (gen != _sessionGen) return;
      final target = chatId.uuid.toLowerCase();
      final activeForChat = fetched.where((a) => !a.isDismissed).toList();
      final others = state.fraudAlerts
          .where((a) => a.chatId.uuid.toLowerCase() != target)
          .toList();
      state = state.copyWith(fraudAlerts: [...activeForChat, ...others]);
    } catch (_) {
      // Non-fatal: keep existing alerts visible.
    }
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
      setDraft(chatId, suggestedText);
    } else if (event case ServerEvent_TwinNeedsOwner(
      :final chatId,
      :final reason,
    )) {
      final cleaned = reason.trim();
      final target = chatId.uuid.toLowerCase();
      final nextNeeds = Map<UuidValue, String>.from(state.needsOwnerByChat)
        ..removeWhere((key, _) => key.uuid.toLowerCase() == target);
      nextNeeds[chatId] =
          cleaned.isEmpty ? 'Нужен ваш ответ в этом чате' : cleaned;
      state = state.copyWith(needsOwnerByChat: nextNeeds);
    } else if (event case ServerEvent_MessageReceived(:final message)) {
      final myId = ref.read(authControllerProvider).profile?.id;
      if (myId != null &&
          message.senderId.uuid.toLowerCase() == myId.uuid.toLowerCase()) {
        consumeDraft(message.chatId);
        clearNeedsOwner(message.chatId);
      }
    }
  }

  void setDraft(UuidValue chatId, String suggestedText) {
    final cleaned = suggestedText.trim();
    if (cleaned.isEmpty) return;
    final target = chatId.uuid.toLowerCase();
    final nextDrafts = Map<UuidValue, String>.from(state.draftByChat)
      ..removeWhere((key, _) => key.uuid.toLowerCase() == target);
    nextDrafts[chatId] = cleaned;
    state = state.copyWith(draftByChat: nextDrafts);
  }

  void consumeDraft(UuidValue chatId) {
    final target = chatId.uuid.toLowerCase();
    final hasMatch =
        state.draftByChat.keys.any((k) => k.uuid.toLowerCase() == target);
    if (!hasMatch) return;
    final nextDrafts = Map<UuidValue, String>.from(state.draftByChat)
      ..removeWhere((key, _) => key.uuid.toLowerCase() == target);
    state = state.copyWith(draftByChat: nextDrafts);
  }

  void clearNeedsOwner(UuidValue chatId) {
    final target = chatId.uuid.toLowerCase();
    final hasMatch =
        state.needsOwnerByChat.keys.any((k) => k.uuid.toLowerCase() == target);
    if (hasMatch) {
      final nextNeeds = Map<UuidValue, String>.from(state.needsOwnerByChat)
        ..removeWhere((key, _) => key.uuid.toLowerCase() == target);
      state = state.copyWith(needsOwnerByChat: nextNeeds);
    }
    ref.read(chatsProvider.notifier).clearNeedsOwnerLocal(chatId);
  }

  /// Explicitly dismisses a persisted `TwinNeedsOwner` handoff on both client and backend.
  Future<void> dismissNeedsOwner(UuidValue chatId) async {
    clearNeedsOwner(chatId);
    try {
      await ref.read(chatRepositoryProvider).dismissChatHandoff(chatId: chatId);
    } catch (_) {
      // Non-fatal: local dismissal already applied.
    }
  }

  /// Fire-and-forget implicit preference feedback so sending/dismissing never blocks the UI.
  void submitFeedback({
    required UuidValue chatId,
    required String suggestedText,
    String? actualText,
    required TwinFeedbackOutcome outcome,
  }) {
    final cleanedSuggested = suggestedText.trim();
    if (cleanedSuggested.isEmpty) return;
    unawaited(
      ref
          .read(twinAndEventsRepositoryProvider)
          .submitTwinFeedback(
            chatId: chatId.uuid,
            suggestedText: cleanedSuggested,
            actualText: actualText?.trim(),
            outcome: outcome,
          )
          .catchError((_) {}),
    );
  }

  Future<void> dismissAlert(UuidValue alertId) async {
    await ref
        .read(twinAndEventsRepositoryProvider)
        .dismissFraudAlert(alertId: alertId);
    state = state.copyWith(
      fraudAlerts: state.fraudAlerts.where((a) => a.id != alertId).toList(),
    );
  }

  Future<void> blockUser(UuidValue userId, {UuidValue? chatId}) async {
    await ref.read(twinAndEventsRepositoryProvider).blockUser(userId: userId);
    final nextAlerts = chatId == null
        ? state.fraudAlerts
        : state.fraudAlerts
            .where(
              (a) => a.chatId.uuid.toLowerCase() != chatId.uuid.toLowerCase(),
            )
            .toList();
    state = state.copyWith(
      blockedUserIds: {...state.blockedUserIds, userId},
      fraudAlerts: nextAlerts,
    );
    if (chatId != null) {
      ref.read(chatsProvider.notifier).setChatBlockedLocal(chatId, true);
    }
  }

  Future<void> unblockUser(UuidValue userId, {UuidValue? chatId}) async {
    await ref.read(twinAndEventsRepositoryProvider).unblockUser(userId: userId);
    final nextBlocked = Set<UuidValue>.from(state.blockedUserIds)
      ..removeWhere((id) => id.uuid.toLowerCase() == userId.uuid.toLowerCase());
    state = state.copyWith(blockedUserIds: nextBlocked);
    if (chatId != null) {
      ref.read(chatsProvider.notifier).setChatBlockedLocal(chatId, false);
    }
  }
}

final twinAndFraudProvider =
    NotifierProvider<TwinAndFraudNotifier, TwinAndFraudState>(
  TwinAndFraudNotifier.new,
);

class TwinSettingsNotifier extends AsyncNotifier<TwinSettingsDto> {
  @override
  Future<TwinSettingsDto> build() {
    // Re-fetch real Twin settings whenever the authenticated session changes.
    ref.watch(authSessionKeyProvider);
    return ref.read(twinAndEventsRepositoryProvider).getTwinSettings();
  }

  /// Refreshes Twin settings from the backend without blanking out already-loaded UI.
  Future<void> refresh() async {
    try {
      final fetched =
          await ref.read(twinAndEventsRepositoryProvider).getTwinSettings();
      state = AsyncData(fetched);
    } catch (err, st) {
      if (!state.hasValue) {
        state = AsyncError(err, st);
      }
    }
  }

  Future<void> updateSettings({
    required bool enabled,
    required bool ghostTextEnabled,
    required bool autoReplyWhenOffline,
    required String personaPrompt,
    String? activeFrom,
    String? activeUntil,
    required int autoReplyDelaySecs,
  }) async {
    final previous = state.asData?.value;
    final derivedMode = !enabled
        ? TwinMode.off
        : autoReplyWhenOffline
            ? TwinMode.autoReply
            : ghostTextEnabled
                ? TwinMode.suggest
                : TwinMode.off;

    // Optimistic update so switches respond instantaneously without a full-screen spinner.
    final optimistic = TwinSettingsDto(
      enabled: enabled,
      mode: derivedMode,
      ghostTextEnabled: ghostTextEnabled,
      autoReplyWhenOffline: autoReplyWhenOffline,
      personaPrompt: personaPrompt,
      activeFrom: activeFrom,
      activeUntil: activeUntil,
      autoReplyDelaySecs: autoReplyDelaySecs,
      updatedAt: DateTime.now(),
    );
    state = AsyncData(optimistic);

    try {
      final saved =
          await ref.read(twinAndEventsRepositoryProvider).updateTwinSettings(
                enabled: enabled,
                mode: derivedMode,
                ghostTextEnabled: ghostTextEnabled,
                autoReplyWhenOffline: autoReplyWhenOffline,
                personaPrompt: personaPrompt,
                activeFrom: activeFrom,
                activeUntil: activeUntil,
                autoReplyDelaySecs: autoReplyDelaySecs,
              );
      state = AsyncData(saved);
    } catch (_) {
      if (previous != null) {
        state = AsyncData(previous);
      }
      rethrow;
    }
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
