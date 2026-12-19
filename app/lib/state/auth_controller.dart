import '../services/secure_token_storage.dart';
import 'dart:async' show unawaited;

import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../data/app_config.dart';
import '../src/rust/frb_generated.dart';
import '../src/rust/third_party/contexta_common/models.dart';
import 'app_providers.dart';
import 'chat_controller.dart';
import 'twin_memory_controller.dart';

const Object _authSentinel = Object();

class AuthSessionState {
  const AuthSessionState({
    this.isAuthenticated = true,
    this.isProfileComplete = true,
    this.pendingPhone,
    this.accessToken,
    this.profile,
    this.isLoading = false,
    this.error,
  });

  final bool isAuthenticated;
  final bool isProfileComplete;
  final String? pendingPhone;
  final String? accessToken;
  final UserProfile? profile;
  final bool isLoading;
  final Object? error;

  AuthSessionState copyWith({
    bool? isAuthenticated,
    bool? isProfileComplete,
    Object? pendingPhone = _authSentinel,
    Object? accessToken = _authSentinel,
    Object? profile = _authSentinel,
    bool? isLoading,
    Object? error = _authSentinel,
  }) {
    return AuthSessionState(
      isAuthenticated: isAuthenticated ?? this.isAuthenticated,
      isProfileComplete: isProfileComplete ?? this.isProfileComplete,
      pendingPhone: identical(pendingPhone, _authSentinel)
          ? this.pendingPhone
          : pendingPhone as String?,
      accessToken: identical(accessToken, _authSentinel)
          ? this.accessToken
          : accessToken as String?,
      profile: identical(profile, _authSentinel)
          ? this.profile
          : profile as UserProfile?,
      isLoading: isLoading ?? this.isLoading,
      error: identical(error, _authSentinel) ? this.error : error,
    );
  }
}

class RouterRefreshNotifier extends ChangeNotifier {
  void notify() => notifyListeners();
}

final routerRefreshNotifierProvider = Provider<RouterRefreshNotifier>((ref) {
  final notifier = RouterRefreshNotifier();
  ref.listen<AuthSessionState>(authControllerProvider, (_, _) {
    notifier.notify();
  });
  ref.onDispose(notifier.dispose);
  return notifier;
});

class AuthController extends Notifier<AuthSessionState> {
  @override
  AuthSessionState build() {
    if (!AppConfig.useMock) {
      Future.microtask(_restoreSession);
      return const AuthSessionState(
        isAuthenticated: false,
        isProfileComplete: false,
      );
    }
    Future.microtask(_loadMockProfile);
    return const AuthSessionState(
      isAuthenticated: true,
      isProfileComplete: true,
    );
  }

  Future<void> _loadMockProfile() async {
    try {
      final me = await ref.read(authRepositoryProvider).getMyProfile();
      state = state.copyWith(
        isAuthenticated: true,
        isProfileComplete: me.isProfileComplete,
        profile: me,
      );
    } catch (_) {
      // Ignore transient startup error in mock mode.
    }
  }

  Future<void> _restoreSession() async {
    final savedToken =
        await ref.read(secureTokenStorageProvider).readAccessToken();
    if (savedToken == null || savedToken.trim().isEmpty) return;

    state = state.copyWith(isLoading: true, error: null);
    try {
      // ignore: invalid_use_of_internal_member
      await RustLib.instance.api.crateApiClientSetAuthToken(token: savedToken);
      final me = await ref.read(authRepositoryProvider).getMyProfile();
      state = state.copyWith(
        isAuthenticated: true,
        isProfileComplete: me.isProfileComplete,
        accessToken: savedToken,
        profile: me,
        isLoading: false,
        error: null,
      );
      _invalidateAccountProviders();
    } catch (_) {
      await ref.read(secureTokenStorageProvider).clearAccessToken();
      state = const AuthSessionState(
        isAuthenticated: false,
        isProfileComplete: false,
      );
    }
  }

  static String? _cleanOptional(String? raw) {
    final trimmed = raw?.trim();
    if (trimmed == null || trimmed.isEmpty) return null;
    return trimmed;
  }

  static String? _cleanUsername(String? raw) {
    final trimmed = raw?.trim().replaceFirst(RegExp(r'^@+'), '');
    if (trimmed == null || trimmed.isEmpty) return null;
    return trimmed;
  }

  void _syncAuthToken(String? token) {
    unawaited(ref.read(secureTokenStorageProvider).writeAccessToken(token));
    if (AppConfig.useMock) return;
    // ignore: invalid_use_of_internal_member
    unawaited(RustLib.instance.api.crateApiClientSetAuthToken(token: token));
  }

  void _clearLocalCache() {
    if (AppConfig.useMock) return;
    // ignore: invalid_use_of_internal_member
    unawaited(RustLib.instance.api.crateApiClientClearLocalCache());
  }

  /// Invalidates all account-scoped in-memory Riverpod providers so logging out
  /// or switching accounts never leaks the previous user's chats, contacts, or presence.
  void _invalidateAccountProviders() {
    ref.invalidate(chatsProvider);
    ref.invalidate(contactsProvider);
    ref.invalidate(presenceAndTypingProvider);
    ref.invalidate(chatThreadsProvider);
    ref.invalidate(twinAndFraudProvider);
    ref.invalidate(twinSettingsProvider);
    ref.invalidate(voiceTranscriptionProvider);
    ref.invalidate(chatSelectionProvider);
    ref.invalidate(searchControllerProvider);
    ref.invalidate(chatMessagesProvider);
    ref.invalidate(chatInfoProvider);
    ref.invalidate(serverEventsStreamProvider);
    ref.invalidate(wsConnectionStateProvider);
  }

  Future<void> requestOtp(String phone) async {
    final trimmed = phone.trim();
    if (trimmed.isEmpty) return;

    state = state.copyWith(isLoading: true, error: null, pendingPhone: trimmed);
    try {
      await ref.read(authRepositoryProvider).requestOtp(phone: trimmed);
      state = state.copyWith(isLoading: false, pendingPhone: trimmed);
    } catch (e) {
      state = state.copyWith(isLoading: false, error: e);
    }
  }

  Future<AuthResultDto?> verifyOtp({
    required String phone,
    required String code,
  }) async {
    state = state.copyWith(isLoading: true, error: null);
    try {
      final previousUserId = state.profile?.id;
      final result = await ref
          .read(authRepositoryProvider)
          .verifyOtp(phone: phone.trim(), code: code.trim());
      if (previousUserId == null || previousUserId != result.user.id) {
        if (!AppConfig.useMock) {
          // ignore: invalid_use_of_internal_member
          await RustLib.instance.api.crateApiClientClearLocalCache();
        }
      }
      _syncAuthToken(result.accessToken);
      state = state.copyWith(
        isAuthenticated: true,
        isProfileComplete: result.user.isProfileComplete,
        pendingPhone: null,
        accessToken: result.accessToken,
        profile: result.user,
        isLoading: false,
        error: null,
      );
      _invalidateAccountProviders();
      return result;
    } catch (e) {
      state = state.copyWith(isLoading: false, error: e);
      return null;
    }
  }

  Future<UserProfile?> completeProfile({
    required String firstName,
    String? lastName,
    String? username,
    String? bio,
    String? birthday,
    String? avatarUrl,
    UserGender? gender,
  }) async {
    state = state.copyWith(isLoading: true, error: null);
    try {
      final updated = await ref.read(authRepositoryProvider).completeProfile(
            firstName: firstName.trim(),
            lastName: _cleanOptional(lastName),
            username: _cleanUsername(username),
            bio: _cleanOptional(bio),
            birthday: _cleanOptional(birthday),
            avatarUrl: _cleanOptional(avatarUrl),
            gender: gender,
          );
      state = state.copyWith(
        isAuthenticated: true,
        isProfileComplete: updated.isProfileComplete,
        profile: updated,
        isLoading: false,
        error: null,
      );
      return updated;
    } catch (e) {
      state = state.copyWith(isLoading: false, error: e);
      return null;
    }
  }

  Future<UserProfile?> updateProfile({
    String? firstName,
    String? lastName,
    String? username,
    String? bio,
    String? birthday,
    String? avatarUrl,
    UserGender? gender,
  }) async {
    state = state.copyWith(isLoading: true, error: null);
    try {
      final updated = await ref.read(authRepositoryProvider).updateProfile(
            firstName: _cleanOptional(firstName),
            lastName: _cleanOptional(lastName),
            username: _cleanUsername(username),
            bio: _cleanOptional(bio),
            birthday: _cleanOptional(birthday),
            avatarUrl: _cleanOptional(avatarUrl),
            gender: gender,
          );
      state = state.copyWith(
        isProfileComplete: updated.isProfileComplete,
        profile: updated,
        isLoading: false,
        error: null,
      );
      return updated;
    } catch (e) {
      state = state.copyWith(isLoading: false, error: e);
      return null;
    }
  }

  Future<void> refreshProfile() async {
    state = state.copyWith(isLoading: true, error: null);
    try {
      final me = await ref.read(authRepositoryProvider).getMyProfile();
      state = state.copyWith(
        isAuthenticated: true,
        isProfileComplete: me.isProfileComplete,
        profile: me,
        isLoading: false,
        error: null,
      );
    } catch (e) {
      state = state.copyWith(isLoading: false, error: e);
    }
  }

  void setAuthenticated(bool value) {
    state = state.copyWith(isAuthenticated: value);
  }

  void logout() {
    unawaited(ref.read(twinAndEventsRepositoryProvider).disconnectEvents());
    _syncAuthToken(null);
    unawaited(ref.read(secureTokenStorageProvider).clearAccessToken());
    _clearLocalCache();
    state = const AuthSessionState(
      isAuthenticated: false,
      isProfileComplete: false,
    );
    _invalidateAccountProviders();
  }
}

final authControllerProvider =
    NotifierProvider<AuthController, AuthSessionState>(AuthController.new);

final isAuthenticatedProvider = Provider<bool>(
  (ref) => ref.watch(authControllerProvider).isAuthenticated,
);

final isProfileCompleteProvider = Provider<bool>(
  (ref) => ref.watch(authControllerProvider).isProfileComplete,
);
