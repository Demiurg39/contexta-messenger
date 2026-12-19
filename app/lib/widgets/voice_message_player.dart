import 'package:material_ui/material_ui.dart';

import '../models/ui_models.dart';
import '../theme/app_tokens.dart';

class VoiceMessagePlayer extends StatefulWidget {
  const VoiceMessagePlayer({
    super.key,
    required this.voice,
    required this.accentColor,
    required this.onAccentColor,
    required this.secondaryColor,
    required this.onTogglePlay,
    this.onSeekFraction,
    this.onTranscribe,
    this.isTranscribing = false,
    this.transcriptionError,
    this.playbackSpeed = 1.0,
    this.onCyclePlaybackSpeed,
  });

  final VoiceAttachmentModel voice;
  final Color accentColor;
  final Color onAccentColor;
  final Color secondaryColor;
  final VoidCallback onTogglePlay;
  final ValueChanged<double>? onSeekFraction;
  final VoidCallback? onTranscribe;
  final bool isTranscribing;
  final String? transcriptionError;
  final double playbackSpeed;
  final VoidCallback? onCyclePlaybackSpeed;

  @override
  State<VoiceMessagePlayer> createState() => _VoiceMessagePlayerState();
}

class _VoiceMessagePlayerState extends State<VoiceMessagePlayer> {
  static const int _kCollapseCharThreshold = 140;

  bool _transcriptExpanded = false;
  double _localSpeed = 1.0;

  double get _effectiveSpeed =>
      widget.onCyclePlaybackSpeed != null ? widget.playbackSpeed : _localSpeed;

  void _handleCycleSpeed() {
    if (widget.onCyclePlaybackSpeed != null) {
      widget.onCyclePlaybackSpeed!();
    } else {
      setState(() {
        _localSpeed = _localSpeed < 1.25
            ? 1.5
            : (_localSpeed < 1.75 ? 2.0 : 1.0);
      });
    }
  }

  String _formatSpeed(double speed) {
    if (speed == 1.5) return '1.5x';
    if (speed >= 2.0) return '2x';
    return '1x';
  }

  String _formatDuration(Duration d) {
    final minutes = d.inMinutes.remainder(60).toString().padLeft(1, '0');
    final seconds = d.inSeconds.remainder(60).toString().padLeft(2, '0');
    return '$minutes:$seconds';
  }

  double _progress() {
    if (widget.voice.duration.inMilliseconds <= 0) return 0;
    return (widget.voice.position.inMilliseconds /
            widget.voice.duration.inMilliseconds)
        .clamp(0.0, 1.0);
  }

  @override
  Widget build(BuildContext context) {
    final textTheme = Theme.of(context).textTheme;
    final progress = _progress();
    final activeTime = widget.voice.position > Duration.zero
        ? widget.voice.position
        : widget.voice.duration;
    final transcript = widget.voice.transcript?.trim();
    final hasTranscript = transcript != null && transcript.isNotEmpty;
    final isLongTranscript =
        hasTranscript && transcript.length > _kCollapseCharThreshold;

    return ConstrainedBox(
      constraints: const BoxConstraints(minWidth: 210, maxWidth: 316),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisSize: MainAxisSize.min,
        children: [
          Row(
            children: [
              SizedBox(
                width: 36,
                height: 36,
                child: FilledButton(
                  onPressed: widget.onTogglePlay,
                  style: FilledButton.styleFrom(
                    padding: EdgeInsets.zero,
                    backgroundColor: widget.accentColor,
                    foregroundColor: widget.onAccentColor,
                    shape: const CircleBorder(),
                    elevation: 0,
                  ),
                  child: Icon(
                    widget.voice.isPlaying
                        ? Icons.pause_rounded
                        : Icons.play_arrow_rounded,
                    size: 20,
                  ),
                ),
              ),
              const SizedBox(width: AppSpacing.xs + 2),
              Expanded(
                child: LayoutBuilder(
                  builder: (context, constraints) {
                    return GestureDetector(
                      behavior: HitTestBehavior.opaque,
                      onTapDown: widget.onSeekFraction == null
                          ? null
                          : (details) {
                              if (constraints.maxWidth <= 0) return;
                              final fraction = (details.localPosition.dx /
                                      constraints.maxWidth)
                                  .clamp(0.0, 1.0);
                              widget.onSeekFraction!(fraction);
                            },
                      child: SizedBox(
                        height: 26,
                        child: CustomPaint(
                          painter: _WaveformPainter(
                            bars: widget.voice.waveform,
                            progress: progress,
                            activeColor: widget.accentColor,
                            inactiveColor:
                                widget.secondaryColor.withValues(alpha: 0.35),
                          ),
                        ),
                      ),
                    );
                  },
                ),
              ),
              const SizedBox(width: AppSpacing.xs),
              Text(
                _formatDuration(activeTime),
                style: textTheme.labelSmall?.copyWith(
                  color: widget.secondaryColor,
                ),
              ),
              const SizedBox(width: 6),
              InkWell(
                key: const Key('voice_speed_button'),
                onTap: _handleCycleSpeed,
                borderRadius: BorderRadius.circular(8),
                child: Container(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 6,
                    vertical: 2,
                  ),
                  decoration: BoxDecoration(
                    color: widget.secondaryColor.withValues(alpha: 0.12),
                    borderRadius: BorderRadius.circular(8),
                  ),
                  child: Text(
                    _formatSpeed(_effectiveSpeed),
                    style: textTheme.labelSmall?.copyWith(
                      color: widget.secondaryColor,
                      fontWeight: FontWeight.w600,
                      fontSize: 10.5,
                    ),
                  ),
                ),
              ),
            ],
          ),
          if (hasTranscript) ...[
            const SizedBox(height: AppSpacing.xs),
            Container(
              width: double.infinity,
              padding: const EdgeInsets.all(AppSpacing.xs + 2),
              decoration: BoxDecoration(
                color: widget.secondaryColor.withValues(alpha: 0.08),
                borderRadius: BorderRadius.circular(AppRadii.chip),
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                mainAxisSize: MainAxisSize.min,
                children: [
                  Text(
                    transcript,
                    maxLines: isLongTranscript && !_transcriptExpanded ? 3 : null,
                    overflow: isLongTranscript && !_transcriptExpanded
                        ? TextOverflow.ellipsis
                        : TextOverflow.visible,
                    style: textTheme.bodySmall?.copyWith(
                      color: widget.secondaryColor,
                    ),
                  ),
                  if (isLongTranscript) ...[
                    const SizedBox(height: 4),
                    GestureDetector(
                      key: const Key('voice_transcript_toggle'),
                      onTap: () => setState(
                        () => _transcriptExpanded = !_transcriptExpanded,
                      ),
                      child: Text(
                        _transcriptExpanded
                            ? 'Свернуть'
                            : 'Показать полностью',
                        style: textTheme.labelSmall?.copyWith(
                          color: widget.accentColor,
                          fontWeight: FontWeight.w600,
                        ),
                      ),
                    ),
                  ],
                ],
              ),
            ),
          ] else if (widget.transcriptionError != null &&
              !widget.isTranscribing) ...[
            const SizedBox(height: AppSpacing.xs),
            Container(
              key: const Key('voice_transcription_error'),
              width: double.infinity,
              padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 6),
              decoration: BoxDecoration(
                color: Theme.of(context)
                    .colorScheme
                    .errorContainer
                    .withValues(alpha: 0.55),
                borderRadius: BorderRadius.circular(AppRadii.chip),
              ),
              child: Row(
                children: [
                  Icon(
                    Icons.error_outline_rounded,
                    size: 14,
                    color: Theme.of(context).colorScheme.error,
                  ),
                  const SizedBox(width: 6),
                  Expanded(
                    child: Text(
                      widget.transcriptionError!,
                      style: textTheme.labelSmall?.copyWith(
                        color: Theme.of(context).colorScheme.onErrorContainer,
                      ),
                    ),
                  ),
                  if (widget.onTranscribe != null) ...[
                    const SizedBox(width: 6),
                    InkWell(
                      key: const Key('voice_transcribe_retry_button'),
                      onTap: widget.onTranscribe,
                      borderRadius: BorderRadius.circular(6),
                      child: Padding(
                        padding: const EdgeInsets.symmetric(
                          horizontal: 6,
                          vertical: 2,
                        ),
                        child: Text(
                          'Повторить',
                          style: textTheme.labelSmall?.copyWith(
                            color: widget.accentColor,
                            fontWeight: FontWeight.w700,
                          ),
                        ),
                      ),
                    ),
                  ],
                ],
              ),
            ),
          ] else if (widget.onTranscribe != null) ...[
            const SizedBox(height: AppSpacing.xs),
            Align(
              alignment: Alignment.centerLeft,
              child: InkWell(
                key: const Key('voice_transcribe_button'),
                onTap: widget.isTranscribing ? null : widget.onTranscribe,
                borderRadius: BorderRadius.circular(AppRadii.chip),
                child: Container(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 8,
                    vertical: 4,
                  ),
                  decoration: BoxDecoration(
                    color: widget.secondaryColor.withValues(alpha: 0.08),
                    borderRadius: BorderRadius.circular(AppRadii.chip),
                  ),
                  child: Row(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      if (widget.isTranscribing)
                        SizedBox(
                          width: 12,
                          height: 12,
                          child: CircularProgressIndicator(
                            strokeWidth: 1.5,
                            color: widget.accentColor,
                          ),
                        )
                      else
                        Icon(
                          Icons.subtitles_outlined,
                          size: 14,
                          color: widget.accentColor,
                        ),
                      const SizedBox(width: 5),
                      Text(
                        widget.isTranscribing
                            ? 'Расшифровка...'
                            : 'Транскрибировать',
                        style: textTheme.labelSmall?.copyWith(
                          color: widget.accentColor,
                          fontWeight: FontWeight.w600,
                        ),
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ],
        ],
      ),
    );
  }
}

class _WaveformPainter extends CustomPainter {
  const _WaveformPainter({
    required this.bars,
    required this.progress,
    required this.activeColor,
    required this.inactiveColor,
  });

  final List<double> bars;
  final double progress;
  final Color activeColor;
  final Color inactiveColor;

  @override
  void paint(Canvas canvas, Size size) {
    final samples = bars.isEmpty
        ? const [
            0.3,
            0.65,
            0.45,
            0.9,
            0.5,
            0.75,
            0.4,
            0.85,
            0.55,
            0.35,
            0.7,
            0.45,
          ]
        : bars;

    const barWidth = 3.0;
    const gap = 2.5;
    final step = barWidth + gap;
    final maxBars = (size.width / step).floor().clamp(1, samples.length);

    final activePaint = Paint()
      ..color = activeColor
      ..strokeCap = StrokeCap.round
      ..strokeWidth = barWidth;

    final inactivePaint = Paint()
      ..color = inactiveColor
      ..strokeCap = StrokeCap.round
      ..strokeWidth = barWidth;

    for (var i = 0; i < maxBars; i++) {
      final amp = samples[i % samples.length].clamp(0.18, 1.0);
      final barHeight = (size.height - 6) * amp;
      final x = i * step + barWidth / 2;
      final top = (size.height - barHeight) / 2;
      final bottom = top + barHeight;

      final barFraction = i / maxBars;
      final paint = barFraction <= progress ? activePaint : inactivePaint;
      canvas.drawLine(Offset(x, top), Offset(x, bottom), paint);
    }
  }

  @override
  bool shouldRepaint(covariant _WaveformPainter oldDelegate) {
    return oldDelegate.progress != progress ||
        oldDelegate.bars != bars ||
        oldDelegate.activeColor != activeColor ||
        oldDelegate.inactiveColor != inactiveColor;
  }
}
