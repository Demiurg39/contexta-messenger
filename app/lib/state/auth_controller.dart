import '../services/secure_token_storage.dart';
import 'dart:async' show unawaited;

import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../data/app_config.dart';
import '../src/rust/frb_generated.dart';
import '../src/rust/third_party/contexta_common/models.dart';
import 'app_providers.dart';

const Object _authSentinel = Object();

class AuthSessionState {
  const AuthSessionState({
    this.isAuthenticated = true,
    this.isProfileComplete = true,
    this.sessionEpoch = 0,
    this.pendingPhone,
    this.accessToken,
    this.profile,
    this.isLoading = false,
    this.error,
  });

  final bool isAuthenticated;
  final bool isProfileComplete;

  /// Monotonically incremented whenever the authenticated account changes (login, logout, restore)
  /// so downstream providers react cleanly without circular `ref.invalidate(...)` calls.
  final int sessionEpoch;
  final String? pendingPhone;
  final String? accessToken;
  final UserProfile? profile;
  final bool isLoading;
  final Object? error;

  AuthSessionState copyWith({
    bool? isAuthenticated,
    bool? isProfileComplete,
    int? sessionEpoch,
    Object? pendingPhone = _authSentinel,
    Object? accessToken = _authSentinel,
    Object? profile = _authSentinel,
    bool? isLoading,
    Object? error = _authSentinel,
  }) {
    return AuthSessionState(
      isAuthenticated: isAuthenticated ?? this.isAuthenticated,
      isProfileComplete: isProfileComplete ?? this.isProfileComplete,
      sessionEpoch: sessionEpoch ?? this.sessionEpoch,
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
        sessionEpoch: state.sessionEpoch + 1,
        accessToken: savedToken,
        profile: me,
        isLoading: false,
        error: null,
      );
    } catch (_) {
      await ref.read(secureTokenStorageProvider).clearAccessToken();
      state = AuthSessionState(
        isAuthenticated: false,
        isProfileComplete: false,
        sessionEpoch: state.sessionEpoch + 1,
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

  void clearError() {
    if (state.error != null) {
      state = state.copyWith(error: null);
    }
  }

  Future<void> requestOtp(String phone) async {
    final trimmed = phone.trim();
    if (trimmed.isEmpty) return;

    state = state.copyWith(isLoading: true, error: null, pendingPhone: trimmed);
    try {
      await ref.read(authRepositoryProvider).requestOtp(phone: trimmed);
      state = state.copyWith(isLoading: false, pendingPhone: trimmed, error: null);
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
      final accountChanged = previousUserId != result.user.id;
      if (accountChanged && !AppConfig.useMock) {
        // ignore: invalid_use_of_internal_member
        await RustLib.instance.api.crateApiClientClearLocalCache();
      }
      _syncAuthToken(result.accessToken);
      state = state.copyWith(
        isAuthenticated: true,
        isProfileComplete: result.user.isProfileComplete,
        sessionEpoch: accountChanged ? state.sessionEpoch + 1 : state.sessionEpoch,
        pendingPhone: null,
        accessToken: result.accessToken,
        profile: result.user,
        isLoading: false,
        error: null,
      );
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
    state = state.copyWith(isAuthenticated: value, error: null);
  }

  /// Logs out cleanly without circular `ref.invalidate` calls: disconnects WS, clears secure token
  /// and local SQLite cache (via `setAuthToken(null)`), and bumps `sessionEpoch` so all downstream
  /// account-scoped providers reset reactively.
  void logout() {
    unawaited(ref.read(twinAndEventsRepositoryProvider).disconnectEvents());
    unawaited(ref.read(secureTokenStorageProvider).clearAccessToken());
    if (!AppConfig.useMock) {
      // ignore: invalid_use_of_internal_member
      unawaited(RustLib.instance.api.crateApiClientLogout());
    }
    state = AuthSessionState(
      isAuthenticated: false,
      isProfileComplete: false,
      sessionEpoch: state.sessionEpoch + 1,
      error: null,
    );
  }
}

final authControllerProvider =
    NotifierProvider<AuthController, AuthSessionState>(AuthController.new);

/// Acyclic session identity watched by all account-scoped providers (`ChatsNotifier`,
/// `ContactsNotifier`, `PresenceAndTypingNotifier`, `TwinAndFraudNotifier`, etc.).
/// Changes strictly on login, logout, session restore, or account switch — never on profile edits.
final authSessionKeyProvider = Provider<(bool, int, String?)>((ref) {
  return ref.watch(
    authControllerProvider.select(
      (s) => (
        s.isAuthenticated,
        s.sessionEpoch,
        AppConfig.useMock ? null : s.profile?.id.uuid,
      ),
    ),
  );
});

final isAuthenticatedProvider = Provider<bool>(
  (ref) => ref.watch(authControllerProvider).isAuthenticated,
);

final isProfileCompleteProvider = Provider<bool>(
  (ref) => ref.watch(authControllerProvider).isProfileComplete,
);
