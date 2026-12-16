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
      return const AuthSessionState(
        isAuthenticated: false,
        isProfileComplete: false,
      );
    }
    return const AuthSessionState(
      isAuthenticated: true,
      isProfileComplete: true,
    );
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
      final result = await ref
          .read(authRepositoryProvider)
          .verifyOtp(phone: phone.trim(), code: code.trim());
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
  }) async {
    state = state.copyWith(isLoading: true, error: null);
    try {
      final updated = await ref.read(authRepositoryProvider).completeProfile(
            firstName: firstName.trim(),
            lastName: lastName?.trim(),
            username: username?.trim(),
            bio: bio?.trim(),
            birthday: birthday?.trim(),
            avatarUrl: avatarUrl,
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
  }) async {
    state = state.copyWith(isLoading: true, error: null);
    try {
      final updated = await ref.read(authRepositoryProvider).updateProfile(
            firstName: firstName?.trim(),
            lastName: lastName?.trim(),
            username: username?.trim(),
            bio: bio?.trim(),
            birthday: birthday?.trim(),
            avatarUrl: avatarUrl,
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
    _syncAuthToken(null);
    unawaited(ref.read(secureTokenStorageProvider).clearAccessToken());
    _clearLocalCache();
    state = const AuthSessionState(
      isAuthenticated: false,
      isProfileComplete: false,
    );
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
