import 'dart:async';
import 'dart:typed_data';

import 'package:flutter_riverpod/flutter_riverpod.dart';

class VoiceRecordingResult {
  const VoiceRecordingResult({
    required this.bytes,
    required this.mimeType,
    required this.durationMs,
  });

  final Uint8List bytes;
  final String mimeType;
  final int durationMs;
}

class VoiceMediaState {
  const VoiceMediaState({
    this.isRecording = false,
    this.recordingDurationMs = 0,
    this.playingMessageId,
    this.isPlaying = false,
  });

  final bool isRecording;
  final int recordingDurationMs;
  final String? playingMessageId;
  final bool isPlaying;

  VoiceMediaState copyWith({
    bool? isRecording,
    int? recordingDurationMs,
    String? playingMessageId,
    bool clearPlayingMessageId = false,
    bool? isPlaying,
  }) {
    return VoiceMediaState(
      isRecording: isRecording ?? this.isRecording,
      recordingDurationMs: recordingDurationMs ?? this.recordingDurationMs,
      playingMessageId: clearPlayingMessageId
          ? null
          : (playingMessageId ?? this.playingMessageId),
      isPlaying: isPlaying ?? this.isPlaying,
    );
  }
}

class VoiceMediaNotifier extends Notifier<VoiceMediaState> {
  DateTime? _recordStartedAt;
  Timer? _ticker;
  Timer? _playbackTimer;

  @override
  VoiceMediaState build() {
    ref.onDispose(() {
      _ticker?.cancel();
      _playbackTimer?.cancel();
    });
    return const VoiceMediaState();
  }

  Future<void> startRecording() async {
    if (state.isRecording) return;
    _recordStartedAt = DateTime.now();
    state = state.copyWith(isRecording: true, recordingDurationMs: 0);
    _ticker?.cancel();
    _ticker = Timer.periodic(const Duration(milliseconds: 200), (_) {
      final started = _recordStartedAt;
      if (started == null) return;
      state = state.copyWith(
        recordingDurationMs: DateTime.now().difference(started).inMilliseconds,
      );
    });
  }

  Future<VoiceRecordingResult?> stopRecording() async {
    if (!state.isRecording) return null;
    _ticker?.cancel();
    _ticker = null;
    final started = _recordStartedAt;
    _recordStartedAt = null;
    final elapsed = started == null
        ? state.recordingDurationMs
        : DateTime.now().difference(started).inMilliseconds;
    state = state.copyWith(isRecording: false, recordingDurationMs: 0);
    if (elapsed < 250) return null;
    return VoiceRecordingResult(
      bytes: Uint8List(0),
      mimeType: 'audio/mp4',
      durationMs: elapsed,
    );
  }

  Future<void> cancelRecording() async {
    _ticker?.cancel();
    _ticker = null;
    _recordStartedAt = null;
    state = state.copyWith(isRecording: false, recordingDurationMs: 0);
  }

  Future<void> togglePlayVoice({
    required String messageId,
    required Uint8List audioBytes,
    int estimatedDurationMs = 3000,
  }) async {
    if (state.isPlaying && state.playingMessageId == messageId) {
      await stopPlayback();
      return;
    }
    if (audioBytes.isEmpty) return;

    _playbackTimer?.cancel();
    state = state.copyWith(
      playingMessageId: messageId,
      isPlaying: true,
    );

    final safeMs = estimatedDurationMs.clamp(500, 600000);
    _playbackTimer = Timer(Duration(milliseconds: safeMs), () {
      state = state.copyWith(
        isPlaying: false,
        clearPlayingMessageId: true,
      );
    });
  }

  Future<void> stopPlayback() async {
    _playbackTimer?.cancel();
    _playbackTimer = null;
    state = state.copyWith(
      isPlaying: false,
      clearPlayingMessageId: true,
    );
  }
}

final voiceMediaProvider =
    NotifierProvider<VoiceMediaNotifier, VoiceMediaState>(
  VoiceMediaNotifier.new,
);
