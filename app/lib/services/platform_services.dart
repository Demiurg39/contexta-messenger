import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:uuid/uuid.dart';

import '../domain/repositories.dart';
import '../state/app_providers.dart';

class PlatformServices {
  PlatformServices({
    required MessageRepository messageRepository,
    required TwinAndEventsRepository twinAndEventsRepository,
  })  : _messageRepository = messageRepository,
        _twinAndEventsRepository = twinAndEventsRepository;

  final MessageRepository _messageRepository;
  final TwinAndEventsRepository _twinAndEventsRepository;

  String currentPlatformName() {
    if (kIsWeb) return 'web';
    return switch (defaultTargetPlatform) {
      TargetPlatform.android => 'android',
      TargetPlatform.iOS => 'ios',
      TargetPlatform.linux ||
      TargetPlatform.macOS ||
      TargetPlatform.windows =>
        'desktop',
      TargetPlatform.fuchsia => 'desktop',
    };
  }

  Future<void> registerPushToken(String token) async {
    final trimmed = token.trim();
    if (trimmed.isEmpty) return;

    await _twinAndEventsRepository.registerDevice(
      platform: currentPlatformName(),
      token: trimmed,
    );
  }

  Future<Uint8List> downloadAttachment(UuidValue attachmentId) {
    return _messageRepository.downloadAttachment(attachmentId: attachmentId);
  }

  Future<void> copyToClipboard(String text) {
    return Clipboard.setData(ClipboardData(text: text));
  }
}

final platformServicesProvider = Provider<PlatformServices>((ref) {
  return PlatformServices(
    messageRepository: ref.watch(messageRepositoryProvider),
    twinAndEventsRepository: ref.watch(twinAndEventsRepositoryProvider),
  );
});