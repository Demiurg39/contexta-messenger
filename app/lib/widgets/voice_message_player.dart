import 'package:material_ui/material_ui.dart';

import '../models/ui_models.dart';
import '../theme/app_tokens.dart';

class VoiceMessagePlayer extends StatelessWidget {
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
  });

  final VoiceAttachmentModel voice;
  final Color accentColor;
  final Color onAccentColor;
  final Color secondaryColor;
  final VoidCallback onTogglePlay;
  final ValueChanged<double>? onSeekFraction;
  final VoidCallback? onTranscribe;
  final bool isTranscribing;

  String _formatDuration(Duration d) {
    final minutes = d.inMinutes.remainder(60).toString().padLeft(1, '0');
    final seconds = d.inSeconds.remainder(60).toString().padLeft(2, '0');
    return '$minutes:$seconds';
  }

  double _progress() {
    if (voice.duration.inMilliseconds <= 0) return 0;
    return (voice.position.inMilliseconds / voice.duration.inMilliseconds)
        .clamp(0.0, 1.0);
  }

  @override
  Widget build(BuildContext context) {
    final textTheme = Theme.of(context).textTheme;
    final progress = _progress();
    final activeTime = voice.position > Duration.zero ? voice.position : voice.duration;

    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          children: [
            SizedBox(
              width: 38,
              height: 38,
              child: FilledButton(
                onPressed: onTogglePlay,
                style: FilledButton.styleFrom(
                  padding: EdgeInsets.zero,
                  backgroundColor: accentColor,
                  foregroundColor: onAccentColor,
                  shape: const CircleBorder(),
                  elevation: 0,
                ),
                child: Icon(
                  voice.isPlaying ? Icons.pause_rounded : Icons.play_arrow_rounded,
                  size: 22,
                ),
              ),
            ),
            const SizedBox(width: AppSpacing.xs + 2),
            Expanded(
              child: GestureDetector(
                behavior: HitTestBehavior.opaque,
                onTapDown: onSeekFraction == null
                    ? null
                    : (details) {
                  final box = context.findRenderObject() as RenderBox?;
                  if (box == null) return;
                  final fraction = (details.localPosition.dx / box.size.width)
                      .clamp(0.0, 1.0);
                  onSeekFraction!(fraction);
                },
                child: SizedBox(
                  height: 28,
                  child: CustomPaint(
                    painter: _WaveformPainter(
                      bars: voice.waveform,
                      progress: progress,
                      activeColor: accentColor,
                      inactiveColor: secondaryColor.withValues(alpha: 0.35),
                    ),
                  ),
                ),
              ),
            ),
            const SizedBox(width: AppSpacing.xs),
            Text(
              _formatDuration(activeTime),
              style: textTheme.labelSmall?.copyWith(color: secondaryColor),
            ),
          ],
        ),
        if (voice.transcript != null && voice.transcript!.trim().isNotEmpty) ...[
          const SizedBox(height: AppSpacing.xs),
          Container(
            width: double.infinity,
            padding: const EdgeInsets.all(AppSpacing.xs + 2),
            decoration: BoxDecoration(
              color: secondaryColor.withValues(alpha: 0.08),
              borderRadius: BorderRadius.circular(AppRadii.chip),
            ),
            child: Text(
              voice.transcript!,
              style: textTheme.bodySmall?.copyWith(
                color: secondaryColor,
              ),
            ),
          ),
        ] else if (onTranscribe != null) ...[
          const SizedBox(height: AppSpacing.xs),
          Align(
            alignment: Alignment.centerLeft,
            child: InkWell(
              key: const Key('voice_transcribe_button'),
              onTap: isTranscribing ? null : onTranscribe,
              borderRadius: BorderRadius.circular(AppRadii.chip),
              child: Container(
                padding: const EdgeInsets.symmetric(
                  horizontal: 8,
                  vertical: 4,
                ),
                decoration: BoxDecoration(
                  color: secondaryColor.withValues(alpha: 0.08),
                  borderRadius: BorderRadius.circular(AppRadii.chip),
                ),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    if (isTranscribing)
                      SizedBox(
                        width: 12,
                        height: 12,
                        child: CircularProgressIndicator(
                          strokeWidth: 1.5,
                          color: accentColor,
                        ),
                      )
                    else
                      Icon(
                        Icons.subtitles_outlined,
                        size: 14,
                        color: accentColor,
                      ),
                    const SizedBox(width: 5),
                    Text(
                      isTranscribing
                          ? 'Расшифровка...'
                          : 'Транскрибировать',
                      style: textTheme.labelSmall?.copyWith(
                        color: accentColor,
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
        ? const [0.3, 0.65, 0.45, 0.9, 0.5, 0.75, 0.4, 0.85, 0.55, 0.35, 0.7, 0.45]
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