import 'dart:async';
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:just_audio/just_audio.dart';
import 'package:path/path.dart' as p;
import 'package:record/record.dart';

class VoiceRecordingResult {
  const VoiceRecordingResult({
    required this.bytes,
    required this.mimeType,
    required this.durationMs,
    this.filePath,
  });

  final Uint8List bytes;
  final String mimeType;
  final int durationMs;
  final String? filePath;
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
  final AudioRecorder _recorder = AudioRecorder();
  final AudioPlayer _player = AudioPlayer();

  DateTime? _recordStartedAt;
  String? _activeRecordPath;
  String? _activePlaybackPath;
  Timer? _ticker;
  StreamSubscription<PlayerState>? _playerSub;

  @override
  VoiceMediaState build() {
    _playerSub ??= _player.playerStateStream.listen((playerState) {
      if (playerState.processingState == ProcessingState.completed) {
        unawaited(_cleanupPlaybackFile());
        state = state.copyWith(
          isPlaying: false,
          clearPlayingMessageId: true,
        );
      } else {
        final playing = playerState.playing &&
            playerState.processingState != ProcessingState.idle;
        if (playing != state.isPlaying && state.playingMessageId != null) {
          state = state.copyWith(isPlaying: playing);
        }
      }
    });

    ref.onDispose(() {
      _ticker?.cancel();
      unawaited(_playerSub?.cancel());
      unawaited(_recorder.dispose());
      unawaited(_player.dispose());
      unawaited(_cleanupPlaybackFile());
    });

    return const VoiceMediaState();
  }

  Future<void> startRecording() async {
    if (state.isRecording) return;

    _recordStartedAt = DateTime.now();
    _activeRecordPath = null;
    state = state.copyWith(isRecording: true, recordingDurationMs: 0);

    try {
      final hasPermission = await _recorder.hasPermission();
      if (hasPermission) {
        final filePath = p.join(
          Directory.systemTemp.path,
          'contexta_voice_${DateTime.now().millisecondsSinceEpoch}.m4a',
        );
        await _recorder.start(
          const RecordConfig(
            encoder: AudioEncoder.aacLc,
            bitRate: 128000,
            sampleRate: 44100,
          ),
          path: filePath,
        );
        _activeRecordPath = filePath;
      }
    } catch (_) {
      _activeRecordPath = null;
    }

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

    String? recordedPath = _activeRecordPath;
    _activeRecordPath = null;

    try {
      if (await _recorder.isRecording()) {
        recordedPath = await _recorder.stop() ?? recordedPath;
      }
    } catch (_) {
      // Игнорируем ошибку остановки при отсутствии активного захвата
    }

    state = state.copyWith(isRecording: false, recordingDurationMs: 0);
    if (elapsed < 250) {
      if (recordedPath != null) {
        unawaited(_deleteTempFile(recordedPath));
      }
      return null;
    }

    Uint8List bytes = Uint8List(0);
    if (recordedPath != null) {
      try {
        final file = File(recordedPath);
        if (await file.exists()) {
          bytes = await file.readAsBytes();
        }
      } catch (_) {
        bytes = Uint8List(0);
      } finally {
        unawaited(_deleteTempFile(recordedPath));
      }
    }

    return VoiceRecordingResult(
      bytes: bytes,
      mimeType: 'audio/mp4',
      durationMs: elapsed,
      filePath: recordedPath,
    );
  }

  Future<void> cancelRecording() async {
    _ticker?.cancel();
    _ticker = null;
    _recordStartedAt = null;
    final path = _activeRecordPath;
    _activeRecordPath = null;

    try {
      if (await _recorder.isRecording()) {
        await _recorder.cancel();
      }
    } catch (_) {
      // Игнорируем ошибку отмены записи
    }

    if (path != null) {
      unawaited(_deleteTempFile(path));
    }
    state = state.copyWith(isRecording: false, recordingDurationMs: 0);
  }

  String _extensionForMime(String mimeType) {
    final lower = mimeType.toLowerCase();
    if (lower.contains('ogg') || lower.contains('opus')) return '.ogg';
    if (lower.contains('wav')) return '.wav';
    if (lower.contains('mpeg') || lower.contains('mp3')) return '.mp3';
    return '.m4a';
  }

  Future<void> togglePlayVoice({
    required String messageId,
    required Uint8List audioBytes,
    String mimeType = 'audio/mp4',
    int estimatedDurationMs = 3000,
  }) async {
    if (state.isPlaying && state.playingMessageId == messageId) {
      await stopPlayback();
      return;
    }
    if (audioBytes.isEmpty) return;

    await _cleanupPlaybackFile();
    final ext = _extensionForMime(mimeType);
    final tempPath = p.join(
      Directory.systemTemp.path,
      'contexta_play_${DateTime.now().microsecondsSinceEpoch}$ext',
    );

    state = state.copyWith(
      playingMessageId: messageId,
      isPlaying: true,
    );

    try {
      final tempFile = File(tempPath);
      await tempFile.writeAsBytes(audioBytes, flush: true);
      _activePlaybackPath = tempPath;
      await _player.setFilePath(tempPath);
      await _player.play();
    } catch (_) {
      await _cleanupPlaybackFile();
      state = state.copyWith(
        isPlaying: false,
        clearPlayingMessageId: true,
      );
    }
  }

  Future<void> stopPlayback() async {
    try {
      await _player.stop();
    } catch (_) {
      // Игнорируем ошибку остановки плеера
    }
    await _cleanupPlaybackFile();
    state = state.copyWith(
      isPlaying: false,
      clearPlayingMessageId: true,
    );
  }

  Future<void> _cleanupPlaybackFile() async {
    final path = _activePlaybackPath;
    _activePlaybackPath = null;
    if (path != null) {
      await _deleteTempFile(path);
    }
  }

  Future<void> _deleteTempFile(String path) async {
    try {
      final file = File(path);
      if (await file.exists()) {
        await file.delete();
      }
    } catch (_) {
      // Игнорируем ошибки очистки временного файла
    }
  }
}

final voiceMediaProvider =
    NotifierProvider<VoiceMediaNotifier, VoiceMediaState>(
  VoiceMediaNotifier.new,
);
