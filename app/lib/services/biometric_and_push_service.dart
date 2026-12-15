import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

class PushNotificationPayload {
  const PushNotificationPayload({
    required this.title,
    required this.body,
    this.chatId,
  });

  final String title;
  final String body;
  final String? chatId;
}

class BiometricAuthService {
  const BiometricAuthService();

  bool get isSupportedPlatform {
    if (kIsWeb) return false;
    return defaultTargetPlatform == TargetPlatform.android ||
        defaultTargetPlatform == TargetPlatform.iOS;
  }

  Future<bool> isBiometricAvailable() async {
    if (!isSupportedPlatform) return false;
    return false;
  }

  Future<bool> authenticate({required String localizedReason}) async {
    if (!isSupportedPlatform) return true;
    return false;
  }
}

class PushNotificationsService {
  final StreamController<PushNotificationPayload> _incomingController =
      StreamController<PushNotificationPayload>.broadcast();

  String? _currentToken;
  String? get currentToken => _currentToken;

  Stream<PushNotificationPayload> get incomingNotifications =>
      _incomingController.stream;

  void setDeviceToken(String? token) {
    final cleaned = token?.trim();
    _currentToken = (cleaned == null || cleaned.isEmpty) ? null : cleaned;
  }

  Future<void> syncTokenWithBackend(
    String token,
    Future<void> Function(String token) registerFn,
  ) async {
    final cleaned = token.trim();
    if (cleaned.isEmpty) return;
    setDeviceToken(cleaned);
    await registerFn(cleaned);
  }

  void emitIncomingNotification(PushNotificationPayload payload) {
    if (!_incomingController.isClosed) {
      _incomingController.add(payload);
    }
  }

  Future<void> dispose() async {
    await _incomingController.close();
  }
}

final biometricAuthServiceProvider = Provider<BiometricAuthService>((ref) {
  return const BiometricAuthService();
});

final pushNotificationsServiceProvider = Provider<PushNotificationsService>((ref) {
  final service = PushNotificationsService();
  ref.onDispose(() {
    unawaited(service.dispose());
  });
  return service;
});
