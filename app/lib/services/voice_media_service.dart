import 'dart:async';
import 'dart:io';
import 'dart:typed_data';

import 'package:audioplayers/audioplayers.dart';
import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:path/path.dart' as p;
import 'package:record/record.dart';

class VoiceRecordingResult {
  const VoiceRecordingResult({
    required this.bytes,
    required this.mimeType,
    required this.durationMs,
    this.filePath,
    this.errorMessage,
  });

  final Uint8List bytes;
  final String mimeType;
  final int durationMs;
  final String? filePath;
  final String? errorMessage;

  bool get hasAudio => errorMessage == null && bytes.isNotEmpty;
}

class VoiceMediaState {
  const VoiceMediaState({
    this.isRecording = false,
    this.recordingDurationMs = 0,
    this.playingMessageId,
    this.isPlaying = false,
    this.playbackPosition = Duration.zero,
    this.playbackDuration = Duration.zero,
    this.playbackSpeed = 1.0,
  });

  final bool isRecording;
  final int recordingDurationMs;
  final String? playingMessageId;
  final bool isPlaying;
  final Duration playbackPosition;
  final Duration playbackDuration;
  final double playbackSpeed;

  VoiceMediaState copyWith({
    bool? isRecording,
    int? recordingDurationMs,
    String? playingMessageId,
    bool clearPlayingMessageId = false,
    bool? isPlaying,
    Duration? playbackPosition,
    Duration? playbackDuration,
    double? playbackSpeed,
  }) {
    return VoiceMediaState(
      isRecording: isRecording ?? this.isRecording,
      recordingDurationMs: recordingDurationMs ?? this.recordingDurationMs,
      playingMessageId: clearPlayingMessageId
          ? null
          : (playingMessageId ?? this.playingMessageId),
      isPlaying: isPlaying ?? this.isPlaying,
      playbackPosition: playbackPosition ?? this.playbackPosition,
      playbackDuration: playbackDuration ?? this.playbackDuration,
      playbackSpeed: playbackSpeed ?? this.playbackSpeed,
    );
  }
}

class VoiceMediaNotifier extends Notifier<VoiceMediaState> {
  final AudioRecorder _recorder = AudioRecorder();
  final AudioPlayer _player = AudioPlayer();

  DateTime? _recordStartedAt;
  String? _activeRecordPath;
  String _activeRecordMime = 'audio/wav';
  String? _activePlaybackPath;
  Timer? _ticker;
  StreamSubscription<PlayerState>? _playerStateSub;
  StreamSubscription<void>? _playerCompleteSub;
  StreamSubscription<Duration>? _positionSub;
  StreamSubscription<Duration>? _durationSub;

  @override
  VoiceMediaState build() {
    _playerStateSub ??= _player.onPlayerStateChanged.listen((playerState) {
      final playing = playerState == PlayerState.playing;
      if (playing != state.isPlaying && state.playingMessageId != null) {
        state = state.copyWith(isPlaying: playing);
      }
    });

    _playerCompleteSub ??= _player.onPlayerComplete.listen((_) {
      unawaited(_cleanupPlaybackFile());
      state = state.copyWith(
        isPlaying: false,
        clearPlayingMessageId: true,
        playbackPosition: Duration.zero,
        playbackDuration: Duration.zero,
      );
    });

    _positionSub ??= _player.onPositionChanged.listen((pos) {
      if (state.playingMessageId != null) {
        state = state.copyWith(playbackPosition: pos);
      }
    });

    _durationSub ??= _player.onDurationChanged.listen((dur) {
      if (state.playingMessageId != null) {
        state = state.copyWith(playbackDuration: dur);
      }
    });

    ref.onDispose(() {
      _ticker?.cancel();
      unawaited(_playerStateSub?.cancel());
      unawaited(_playerCompleteSub?.cancel());
      unawaited(_positionSub?.cancel());
      unawaited(_durationSub?.cancel());
      unawaited(_recorder.dispose());
      unawaited(_player.dispose());
      unawaited(_cleanupPlaybackFile());
    });

    return const VoiceMediaState();
  }

  /// Starts microphone recording. Returns `null` on success or a user-facing error message.
  Future<String?> startRecording() async {
    if (state.isRecording) return null;

    try {
      final hasPermission = await _recorder.hasPermission();
      if (!hasPermission) {
        return 'Нет доступа к микрофону. Проверьте разрешения.';
      }

      // Always record 16 kHz mono PCM WAV on native platforms (Linux/Windows/macOS/Android/iOS)
      // so transcription backends (Fish Audio / Whisper) and audioplayers handle the container reliably.
      final useWav = !kIsWeb;
      final ext = useWav ? '.wav' : '.m4a';
      _activeRecordMime = useWav ? 'audio/wav' : 'audio/mp4';
      final filePath = p.join(
        Directory.systemTemp.path,
        'contexta_voice_${DateTime.now().millisecondsSinceEpoch}$ext',
      );

      await _recorder.start(
        RecordConfig(
          encoder: useWav ? AudioEncoder.wav : AudioEncoder.aacLc,
          bitRate: 128000,
          sampleRate: 16000,
          numChannels: 1,
        ),
        path: filePath,
      );

      _recordStartedAt = DateTime.now();
      _activeRecordPath = filePath;
      state = state.copyWith(isRecording: true, recordingDurationMs: 0);

      _ticker?.cancel();
      _ticker = Timer.periodic(const Duration(milliseconds: 250), (_) {
        final started = _recordStartedAt;
        if (started == null) return;
        state = state.copyWith(
          recordingDurationMs: DateTime.now().difference(started).inMilliseconds,
        );
      });
      return null;
    } catch (e) {
      _recordStartedAt = null;
      _activeRecordPath = null;
      state = state.copyWith(isRecording: false, recordingDurationMs: 0);
      return 'Не удалось начать запись аудио: $e';
    }
  }

  /// Stops microphone recording and returns the captured bytes or a descriptive `errorMessage`.
  Future<VoiceRecordingResult> stopRecording() async {
    _ticker?.cancel();
    _ticker = null;

    final started = _recordStartedAt;
    _recordStartedAt = null;
    final elapsed = started == null
        ? state.recordingDurationMs
        : DateTime.now().difference(started).inMilliseconds;

    String? recordedPath = _activeRecordPath;
    _activeRecordPath = null;
    final mime = _activeRecordMime;

    try {
      if (await _recorder.isRecording()) {
        recordedPath = await _recorder.stop() ?? recordedPath;
      }
    } catch (e) {
      state = state.copyWith(isRecording: false, recordingDurationMs: 0);
      if (recordedPath != null) {
        unawaited(_deleteTempFile(recordedPath));
      }
      return VoiceRecordingResult(
        bytes: Uint8List(0),
        mimeType: mime,
        durationMs: elapsed,
        errorMessage: 'Ошибка завершения записи: $e',
      );
    }

    state = state.copyWith(isRecording: false, recordingDurationMs: 0);

    if (elapsed < 300) {
      if (recordedPath != null) {
        unawaited(_deleteTempFile(recordedPath));
      }
      return VoiceRecordingResult(
        bytes: Uint8List(0),
        mimeType: mime,
        durationMs: elapsed,
        errorMessage: 'Запись слишком короткая — удерживайте кнопку дольше.',
      );
    }

    Uint8List bytes = Uint8List(0);
    if (recordedPath != null) {
      try {
        final file = File(recordedPath);
        if (await file.exists()) {
          bytes = await file.readAsBytes();
        }
      } catch (e) {
        unawaited(_deleteTempFile(recordedPath));
        return VoiceRecordingResult(
          bytes: Uint8List(0),
          mimeType: mime,
          durationMs: elapsed,
          errorMessage: 'Не удалось прочитать записанный аудиофайл: $e',
        );
      } finally {
        unawaited(_deleteTempFile(recordedPath));
      }
    }

    final minValidBytes = mime == 'audio/wav' ? 45 : 1;
    if (bytes.length < minValidBytes) {
      return VoiceRecordingResult(
        bytes: Uint8List(0),
        mimeType: mime,
        durationMs: elapsed,
        errorMessage:
            'Аудиозапись пустая. Проверьте микрофон и аудиосервер системы.',
      );
    }

    return VoiceRecordingResult(
      bytes: bytes,
      mimeType: mime,
      durationMs: elapsed.clamp(400, 600000),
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
      // Ignore cancel errors if recorder was not active.
    }

    if (path != null) {
      unawaited(_deleteTempFile(path));
    }
    state = state.copyWith(isRecording: false, recordingDurationMs: 0);
  }

  String _extensionForMime(String mimeType) {
    final lower = mimeType.toLowerCase();
    if (lower.contains('wav')) return '.wav';
    if (lower.contains('ogg') || lower.contains('opus')) return '.ogg';
    if (lower.contains('mpeg') || lower.contains('mp3')) return '.mp3';
    if (lower.contains('webm')) return '.webm';
    return '.m4a';
  }

  /// Toggles audio playback for a voice message. Returns `null` on success or an error string.
  Future<String?> togglePlayVoice({
    required String messageId,
    required Uint8List audioBytes,
    String mimeType = 'audio/ogg',
    int estimatedDurationMs = 3000,
  }) async {
    if (state.isPlaying && state.playingMessageId == messageId) {
      await stopPlayback();
      return null;
    }
    if (audioBytes.isEmpty) {
      return 'Аудиофайл пустой или повреждён.';
    }

    await stopPlayback();
    final ext = _extensionForMime(mimeType);
    final tempPath = p.join(
      Directory.systemTemp.path,
      'contexta_play_${DateTime.now().microsecondsSinceEpoch}$ext',
    );

    state = state.copyWith(
      playingMessageId: messageId,
      isPlaying: true,
      playbackPosition: Duration.zero,
      playbackDuration: Duration(milliseconds: estimatedDurationMs),
    );

    try {
      final tempFile = File(tempPath);
      await tempFile.writeAsBytes(audioBytes, flush: true);
      _activePlaybackPath = tempPath;
      await _player.play(DeviceFileSource(tempPath));
      if (state.playbackSpeed != 1.0) {
        try {
          await _player.setPlaybackRate(state.playbackSpeed);
        } catch (_) {
          // Ignore unsupported playback rate on platforms without rate control.
        }
      }
      return null;
    } catch (e) {
      await _cleanupPlaybackFile();
      state = state.copyWith(
        isPlaying: false,
        clearPlayingMessageId: true,
        playbackPosition: Duration.zero,
        playbackDuration: Duration.zero,
      );
      return 'Не удалось воспроизвести голосовое сообщение: $e';
    }
  }

  Future<void> seekToFraction(String messageId, double fraction) async {
    if (state.playingMessageId != messageId) return;
    final totalMs = state.playbackDuration.inMilliseconds;
    if (totalMs <= 0) return;
    final target = Duration(
      milliseconds: (totalMs * fraction.clamp(0.0, 1.0)).round(),
    );
    try {
      await _player.seek(target);
      state = state.copyWith(playbackPosition: target);
    } catch (_) {
      // Ignore seek failures on unseekable streams.
    }
  }

  Future<void> cyclePlaybackSpeed() async {
    final next = state.playbackSpeed < 1.25
        ? 1.5
        : (state.playbackSpeed < 1.75 ? 2.0 : 1.0);
    state = state.copyWith(playbackSpeed: next);
    if (state.isPlaying) {
      try {
        await _player.setPlaybackRate(next);
      } catch (_) {
        // Ignore unsupported playback rate on platforms without rate control.
      }
    }
  }

  Future<void> stopPlayback() async {
    try {
      await _player.stop();
    } catch (_) {
      // Ignore stop errors when player is idle.
    }
    await _cleanupPlaybackFile();
    state = state.copyWith(
      isPlaying: false,
      clearPlayingMessageId: true,
      playbackPosition: Duration.zero,
      playbackDuration: Duration.zero,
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
      // Ignore temp cleanup errors.
    }
  }
}

final voiceMediaProvider =
    NotifierProvider<VoiceMediaNotifier, VoiceMediaState>(
  VoiceMediaNotifier.new,
);
