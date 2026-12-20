import 'dart:async';

import 'package:firebase_core/firebase_core.dart';
import 'package:firebase_messaging/firebase_messaging.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_local_notifications/flutter_local_notifications.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:local_auth/local_auth.dart';

class PushNotificationPayload {
  const PushNotificationPayload({
    required this.title,
    required this.body,
    this.chatId,
  });

  final String title;
  final String body;
  final String? chatId;

  factory PushNotificationPayload.fromRemoteMessage(RemoteMessage message) {
    final chatId = message.data['chatId'] as String? ??
        message.data['chat_id'] as String?;
    return PushNotificationPayload(
      title: message.notification?.title ??
          (message.data['title'] as String?) ??
          'Contexta',
      body: message.notification?.body ??
          (message.data['body'] as String?) ??
          '',
      chatId: (chatId != null && chatId.trim().isNotEmpty) ? chatId.trim() : null,
    );
  }
}

class BiometricAuthService {
  BiometricAuthService({LocalAuthentication? localAuth})
      : _localAuth = localAuth ?? LocalAuthentication();

  final LocalAuthentication _localAuth;

  bool get isSupportedPlatform {
    if (kIsWeb) return false;
    return defaultTargetPlatform == TargetPlatform.android ||
        defaultTargetPlatform == TargetPlatform.iOS;
  }

  Future<bool> isBiometricAvailable() async {
    if (!isSupportedPlatform) return false;
    try {
      final canCheck = await _localAuth.canCheckBiometrics;
      final isSupported = await _localAuth.isDeviceSupported();
      return canCheck || isSupported;
    } catch (_) {
      return false;
    }
  }

  Future<bool> authenticate({required String localizedReason}) async {
    if (!isSupportedPlatform) return true;
    try {
      final available = await isBiometricAvailable();
      if (!available) return false;
      return await _localAuth.authenticate(
        localizedReason: localizedReason,
        options: const AuthenticationOptions(
          biometricOnly: true,
          stickyAuth: true,
        ),
      );
    } catch (_) {
      return false;
    }
  }
}

class PushNotificationsService {
  PushNotificationsService({
    FlutterLocalNotificationsPlugin? localNotifications,
  }) : _localNotifications =
            localNotifications ?? FlutterLocalNotificationsPlugin();

  final FlutterLocalNotificationsPlugin _localNotifications;
  final StreamController<PushNotificationPayload> _incomingController =
      StreamController<PushNotificationPayload>.broadcast();
  final StreamController<String> _deepLinkChatIdController =
      StreamController<String>.broadcast();

  StreamSubscription<RemoteMessage>? _onMessageSub;
  StreamSubscription<RemoteMessage>? _onMessageOpenedAppSub;
  StreamSubscription<String>? _onTokenRefreshSub;

  String? _currentToken;
  String? get currentToken => _currentToken;
  bool _localNotificationsInitialized = false;

  bool get _isNativeLocalNotificationsPlatform {
    if (kIsWeb) return false;
    return defaultTargetPlatform == TargetPlatform.android ||
        defaultTargetPlatform == TargetPlatform.iOS;
  }

  /// Safely initializes native local notifications (and requests Android 13+ permission)
  /// without ever throwing on headless desktop or widget tests.
  Future<void> ensureLocalNotificationsReady() => _initLocalNotifications();

  Stream<PushNotificationPayload> get incomingNotifications =>
      _incomingController.stream;

  /// Испускает `chatId` при нажатии на push-уведомление для перехода в `/chats/:id`.
  Stream<String> get chatDeepLinks => _deepLinkChatIdController.stream;

  bool get _isFirebaseSupported {
    if (kIsWeb) return false;
    return defaultTargetPlatform == TargetPlatform.android ||
        defaultTargetPlatform == TargetPlatform.iOS;
  }

  Future<void> initializeAndSync({
    required Future<void> Function(String token) registerFn,
    String? fallbackToken,
  }) async {
    await _initLocalNotifications();

    if (!_isFirebaseSupported || Firebase.apps.isEmpty) {
      if (fallbackToken != null && fallbackToken.trim().isNotEmpty) {
        await syncTokenWithBackend(fallbackToken, registerFn);
      }
      return;
    }

    final messaging = FirebaseMessaging.instance;
    final settings = await messaging.requestPermission(
      alert: true,
      badge: true,
      sound: true,
      provisional: false,
    );

    final authorized = settings.authorizationStatus ==
            AuthorizationStatus.authorized ||
        settings.authorizationStatus == AuthorizationStatus.provisional;

    if (authorized) {
      final fcmToken = await messaging.getToken();
      if (fcmToken != null && fcmToken.trim().isNotEmpty) {
        await syncTokenWithBackend(fcmToken, registerFn);
      }
    }

    _onTokenRefreshSub ??= messaging.onTokenRefresh.listen((newToken) {
      if (newToken.trim().isNotEmpty) {
        unawaited(syncTokenWithBackend(newToken, registerFn));
      }
    });

    _onMessageSub ??= FirebaseMessaging.onMessage.listen((message) {
      final payload = PushNotificationPayload.fromRemoteMessage(message);
      emitIncomingNotification(payload);
      unawaited(_showForegroundNotification(payload));
    });

    _onMessageOpenedAppSub ??=
        FirebaseMessaging.onMessageOpenedApp.listen((message) {
      final payload = PushNotificationPayload.fromRemoteMessage(message);
      emitIncomingNotification(payload);
      if (payload.chatId != null) {
        emitChatDeepLink(payload.chatId!);
      }
    });

    final initialMessage = await messaging.getInitialMessage();
    if (initialMessage != null) {
      final payload = PushNotificationPayload.fromRemoteMessage(initialMessage);
      if (payload.chatId != null) {
        emitChatDeepLink(payload.chatId!);
      }
    }
  }

  Future<void> _initLocalNotifications() async {
    if (_localNotificationsInitialized || !_isNativeLocalNotificationsPlatform) {
      return;
    }
    try {
      const androidSettings =
          AndroidInitializationSettings('@mipmap/ic_launcher');
      const darwinSettings = DarwinInitializationSettings(
        requestAlertPermission: true,
        requestBadgePermission: true,
        requestSoundPermission: true,
      );

      await _localNotifications.initialize(
        const InitializationSettings(
          android: androidSettings,
          iOS: darwinSettings,
          macOS: darwinSettings,
        ),
        onDidReceiveNotificationResponse: (NotificationResponse response) {
          final payload = response.payload;
          if (payload != null && payload.trim().isNotEmpty) {
            emitChatDeepLink(payload.trim());
          }
        },
      );

      if (defaultTargetPlatform == TargetPlatform.android) {
        final androidPlugin =
            _localNotifications.resolvePlatformSpecificImplementation<
                AndroidFlutterLocalNotificationsPlugin>();
        await androidPlugin?.requestNotificationsPermission();
      }
      _localNotificationsInitialized = true;
    } catch (_) {
      // Desktop / headless test environments without platform channels stay silent no-op.
    }
  }

  /// Shows a native local notification on Android/iOS (safe no-op on desktop/tests) and
  /// always emits the payload onto [incomingNotifications] for observability/testing.
  Future<void> showLocalAlert({
    required String title,
    required String body,
    String? chatId,
    String channelId = 'contexta_messages',
    String channelName = 'Messages',
    String channelDescription = 'Incoming Contexta notifications',
    bool highPriority = false,
  }) async {
    final payload = PushNotificationPayload(
      title: title,
      body: body,
      chatId: chatId,
    );
    emitIncomingNotification(payload);
    if (!_isNativeLocalNotificationsPlatform) return;
    try {
      await _initLocalNotifications();
      final androidDetails = AndroidNotificationDetails(
        channelId,
        channelName,
        channelDescription: channelDescription,
        importance: highPriority ? Importance.max : Importance.high,
        priority: highPriority ? Priority.max : Priority.high,
      );
      const darwinDetails = DarwinNotificationDetails();
      final notificationId =
          Object.hash(channelId, chatId, title, body) & 0x7fffffff;
      await _localNotifications.show(
        notificationId,
        title,
        body,
        NotificationDetails(
          android: androidDetails,
          iOS: darwinDetails,
          macOS: darwinDetails,
        ),
        payload: chatId,
      );
    } catch (_) {
      // Never crash app flow if notification plugin is unavailable.
    }
  }

  Future<void> _showForegroundNotification(
    PushNotificationPayload payload,
  ) async {
    await showLocalAlert(
      title: payload.title,
      body: payload.body,
      chatId: payload.chatId,
    );
  }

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

  void emitChatDeepLink(String chatId) {
    final cleaned = chatId.trim();
    if (cleaned.isNotEmpty && !_deepLinkChatIdController.isClosed) {
      _deepLinkChatIdController.add(cleaned);
    }
  }

  Future<void> dispose() async {
    await _onMessageSub?.cancel();
    await _onMessageOpenedAppSub?.cancel();
    await _onTokenRefreshSub?.cancel();
    await _incomingController.close();
    await _deepLinkChatIdController.close();
  }
}

final biometricAuthServiceProvider = Provider<BiometricAuthService>((ref) {
  return BiometricAuthService();
});

final pushNotificationsServiceProvider = Provider<PushNotificationsService>((ref) {
  final service = PushNotificationsService();
  ref.onDispose(() {
    unawaited(service.dispose());
  });
  return service;
});
