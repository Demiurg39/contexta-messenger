import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:uuid/uuid.dart';

import '../services/biometric_and_push_service.dart';
import '../src/rust/api/events.dart';
import '../src/rust/third_party/contexta_common/models.dart';
import 'auth_controller.dart';
import 'chat_controller.dart';

/// Tracks which chat screen (if any) is currently visible to suppress redundant foreground notifications.
class ActiveOpenChatNotifier extends Notifier<UuidValue?> {
  @override
  UuidValue? build() {
    ref.watch(authSessionKeyProvider);
    return null;
  }

  void setOpenChat(UuidValue? chatId) {
    state = chatId;
  }

  void clearIfMatches(UuidValue chatId) {
    if (state?.uuid.toLowerCase() == chatId.uuid.toLowerCase()) {
      state = null;
    }
  }
}

final activeOpenChatIdProvider =
    NotifierProvider<ActiveOpenChatNotifier, UuidValue?>(
  ActiveOpenChatNotifier.new,
);

/// Tracks whether the Flutter app is currently in foreground (`AppLifecycleState.resumed`).
class AppResumedNotifier extends Notifier<bool> {
  @override
  bool build() => true;

  void setResumed(bool resumed) {
    if (state != resumed) {
      state = resumed;
    }
  }
}

final appResumedProvider = NotifierProvider<AppResumedNotifier, bool>(
  AppResumedNotifier.new,
);

/// Bridges live WebSocket events and persisted reconnect handoffs into native local notifications
/// (Android / iOS, with desktop & test-safe no-op).
class LocalNotificationsBridge extends Notifier<void> {
  final Set<String> _notifiedHandoffKeys = <String>{};

  @override
  void build() {
    final (isAuthenticated, _, _) = ref.watch(authSessionKeyProvider);
    _notifiedHandoffKeys.clear();
    if (!isAuthenticated) return;

    ref.listen<AsyncValue<ServerEvent>>(serverEventsStreamProvider, (_, next) {
      next.whenData(_handleServerEvent);
    });

    ref.listen<AsyncValue<List<ChatSummary>>>(chatsProvider, (_, next) {
      next.whenData(_checkPersistedHandoffs);
    });
  }

  String _resolveChatTitle(UuidValue chatId) {
    final chats =
        ref.read(chatsProvider).asData?.value ?? const <ChatSummary>[];
    final target = chatId.uuid.toLowerCase();
    for (final c in chats) {
      if (c.id.uuid.toLowerCase() == target) {
        return c.title;
      }
    }
    return 'Chat';
  }

  void _checkPersistedHandoffs(List<ChatSummary> chats) {
    final service = ref.read(pushNotificationsServiceProvider);
    for (final chat in chats) {
      final reason = chat.needsOwnerReason?.trim();
      if (reason == null || reason.isEmpty) continue;
      final key =
          '${chat.id.uuid.toLowerCase()}|${chat.needsOwnerMessageId?.uuid ?? ''}|$reason';
      if (!_notifiedHandoffKeys.add(key)) continue;
      unawaited(
        service.showLocalAlert(
          title: 'Digital Twin needs your reply · ${chat.title}',
          body: reason,
          chatId: chat.id.uuid,
          channelId: 'contexta_twin_handoff',
          channelName: 'Digital Twin Handoffs',
          channelDescription:
              'Notifications when Digital Twin needs your personal reply',
          highPriority: true,
        ),
      );
    }
  }

  void _handleServerEvent(ServerEvent event) {
    final service = ref.read(pushNotificationsServiceProvider);
    if (event case ServerEvent_TwinNeedsOwner(
      :final chatId,
      :final messageId,
      :final reason,
    )) {
      final cleaned =
          reason.trim().isEmpty ? 'Owner reply needed' : reason.trim();
      final key = '${chatId.uuid.toLowerCase()}|${messageId.uuid}|$cleaned';
      _notifiedHandoffKeys.add(key);
      final chatTitle = _resolveChatTitle(chatId);
      unawaited(
        service.showLocalAlert(
          title: 'Digital Twin needs your reply · $chatTitle',
          body: cleaned,
          chatId: chatId.uuid,
          channelId: 'contexta_twin_handoff',
          channelName: 'Digital Twin Handoffs',
          channelDescription:
              'Notifications when Digital Twin needs your personal reply',
          highPriority: true,
        ),
      );
    } else if (event case ServerEvent_FraudAlertRaised(:final alert)) {
      if (alert.isDismissed) return;
      final chatTitle = _resolveChatTitle(alert.chatId);
      unawaited(
        service.showLocalAlert(
          title: '⚠️ Security Warning · $chatTitle',
          body: alert.reason,
          chatId: alert.chatId.uuid,
          channelId: 'contexta_security_alerts',
          channelName: 'Security Warnings',
          channelDescription: 'Real-time Anti-Fraud and security alerts',
          highPriority: true,
        ),
      );
    } else if (event case ServerEvent_MessageReceived(:final message)) {
      final myId = ref.read(authControllerProvider).profile?.id;
      if (myId != null &&
          message.senderId.uuid.toLowerCase() == myId.uuid.toLowerCase()) {
        return;
      }
      final openChatId = ref.read(activeOpenChatIdProvider);
      final isResumed = ref.read(appResumedProvider);
      final isSameOpenChat = openChatId != null &&
          openChatId.uuid.toLowerCase() == message.chatId.uuid.toLowerCase();
      if (isResumed && isSameOpenChat) {
        return;
      }
      final chatTitle = _resolveChatTitle(message.chatId);
      final preview = formatMessagePreview(message);
      unawaited(
        service.showLocalAlert(
          title: chatTitle,
          body: preview,
          chatId: message.chatId.uuid,
          channelId: 'contexta_messages',
          channelName: 'Messages',
          channelDescription: 'Incoming chat messages',
        ),
      );
    }
  }
}

final localNotificationsBridgeProvider =
    NotifierProvider<LocalNotificationsBridge, void>(
  LocalNotificationsBridge.new,
);
