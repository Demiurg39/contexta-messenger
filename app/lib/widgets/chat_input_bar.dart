import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';

import '../theme/app_tokens.dart';
import '../theme/messenger_theme_ext.dart';

class ChatInputBar extends StatefulWidget {
  const ChatInputBar({
    super.key,
    required this.onSendText,
    required this.onVoiceRecorded,
    this.onStartVoiceRecording,
    this.onStopVoiceRecording,
    this.onCancelVoiceRecording,
    this.ghostText,
    this.onGhostTextAccepted,
    this.onGhostTextDismissed,
    this.enabled = true,
  });

  final ValueChanged<String> onSendText;
  final ValueChanged<Duration> onVoiceRecorded;
  final Future<bool> Function()? onStartVoiceRecording;
  final Future<void> Function(Duration elapsed)? onStopVoiceRecording;
  final Future<void> Function()? onCancelVoiceRecording;
  final String? ghostText;
  final ValueChanged<String>? onGhostTextAccepted;
  final VoidCallback? onGhostTextDismissed;
  final bool enabled;

  @override
  State<ChatInputBar> createState() => _ChatInputBarState();
}

class _ChatInputBarState extends State<ChatInputBar> {
  final TextEditingController _controller = TextEditingController();
  final FocusNode _focusNode = FocusNode();

  bool _hasManualInput = false;
  bool _ghostDismissedByTyping = false;
  bool _suppressTypingDismiss = false;
  bool _isRecordingVoice = false;
  bool _cancelVoiceBySwipe = false;
  double _voiceDragDx = 0;
  DateTime? _recordingStartedAt;
  Timer? _recordingTimer;
  int _recordingSeconds = 0;

  String? get _activeGhost {
    if (!widget.enabled) return null;
    if (_hasManualInput || _ghostDismissedByTyping) return null;
    final ghost = widget.ghostText?.trim();
    if (ghost == null || ghost.isEmpty) return null;
    return ghost;
  }

  @override
  void initState() {
    super.initState();
    _controller.addListener(_handleTextChanged);
  }

  @override
  void didUpdateWidget(covariant ChatInputBar oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.ghostText != widget.ghostText &&
        (widget.ghostText?.trim().isNotEmpty ?? false)) {
      _ghostDismissedByTyping = false;
    }
  }

  void _handleTextChanged() {
    final nowHasText = _controller.text.isNotEmpty;
    if (nowHasText && !_ghostDismissedByTyping && !_suppressTypingDismiss) {
      _ghostDismissedByTyping = true;
      widget.onGhostTextDismissed?.call();
    }
    if (nowHasText != _hasManualInput) {
      setState(() => _hasManualInput = nowHasText);
    }
  }

  void _acceptGhost() {
    final ghost = _activeGhost;
    if (ghost == null) return;
    _suppressTypingDismiss = true;
    try {
      _controller.text = ghost;
      _controller.selection = TextSelection.collapsed(offset: ghost.length);
    } finally {
      _suppressTypingDismiss = false;
    }
    _focusNode.requestFocus();
    widget.onGhostTextAccepted?.call(ghost);
    setState(() {
      _hasManualInput = true;
      _ghostDismissedByTyping = true;
    });
  }

  void _dismissGhost() {
    if (_activeGhost == null) return;
    setState(() => _ghostDismissedByTyping = true);
    widget.onGhostTextDismissed?.call();
  }

  void _submitText() {
    final text = _controller.text.trim();
    if (text.isEmpty || !widget.enabled) return;
    _suppressTypingDismiss = true;
    try {
      _controller.clear();
    } finally {
      _suppressTypingDismiss = false;
    }
    setState(() {
      _hasManualInput = false;
      _ghostDismissedByTyping = false;
    });
    _focusNode.requestFocus();
    widget.onSendText(text);
  }

  Future<void> _startRecording() async {
    if (!widget.enabled || _isRecordingVoice) return;
    if (widget.onStartVoiceRecording != null) {
      final started = await widget.onStartVoiceRecording!();
      if (!started || !mounted) return;
    }
    _recordingTimer?.cancel();
    setState(() {
      _isRecordingVoice = true;
      _cancelVoiceBySwipe = false;
      _voiceDragDx = 0;
      _recordingStartedAt = DateTime.now();
      _recordingSeconds = 0;
    });
    _recordingTimer = Timer.periodic(const Duration(seconds: 1), (_) {
      if (!mounted || !_isRecordingVoice) return;
      if (_recordingSeconds < 3599) {
        setState(() => _recordingSeconds += 1);
      }
    });
  }

  void _updateRecordingDrag(double dx) {
    if (!_isRecordingVoice) return;
    setState(() {
      _voiceDragDx = dx.clamp(-140.0, 0.0);
      _cancelVoiceBySwipe = _voiceDragDx < -56;
    });
  }

  Future<void> _finishRecording() async {
    if (!_isRecordingVoice) return;
    final started = _recordingStartedAt;
    final shouldCancel = _cancelVoiceBySwipe;
    _recordingTimer?.cancel();
    _recordingTimer = null;
    setState(() {
      _isRecordingVoice = false;
      _cancelVoiceBySwipe = false;
      _voiceDragDx = 0;
      _recordingStartedAt = null;
      _recordingSeconds = 0;
    });
    if (shouldCancel || started == null) {
      if (widget.onCancelVoiceRecording != null) {
        await widget.onCancelVoiceRecording!();
      }
      return;
    }
    final elapsed = DateTime.now().difference(started);
    final effective =
        elapsed.inMilliseconds < 400 ? const Duration(seconds: 1) : elapsed;
    if (widget.onStopVoiceRecording != null) {
      await widget.onStopVoiceRecording!(effective);
    } else {
      widget.onVoiceRecorded(effective);
    }
  }

  String _recordingLabel() {
    if (_cancelVoiceBySwipe) return 'Отпустите для отмены';
    final m = (_recordingSeconds ~/ 60).toString();
    final s = (_recordingSeconds % 60).toString().padLeft(2, '0');
    return '$m:$s · Свайп влево — отмена';
  }

  @override
  void dispose() {
    _recordingTimer?.cancel();
    _controller.removeListener(_handleTextChanged);
    _controller.dispose();
    _focusNode.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final textTheme = Theme.of(context).textTheme;
    final ext = context.messengerExt;
    final ghost = _activeGhost;

    return SafeArea(
      top: false,
      minimum: const EdgeInsets.fromLTRB(
        AppSpacing.sm,
        AppSpacing.xxs + 2,
        AppSpacing.sm,
        AppSpacing.xs + 2,
      ),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (ghost != null && !_isRecordingVoice)
            Padding(
              padding: const EdgeInsets.only(bottom: AppSpacing.xs),
              child: Material(
                color: ext.twinBadgeBg.withValues(alpha: 0.72),
                shape: RoundedRectangleBorder(
                  borderRadius: BorderRadius.circular(AppRadii.chip),
                  side: BorderSide(color: ext.twinIndicator.withValues(alpha: 0.35)),
                ),
                child: InkWell(
                  key: const Key('ghost_text_chip'),
                  onTap: _acceptGhost,
                  borderRadius: BorderRadius.circular(AppRadii.chip),
                  child: Padding(
                    padding: const EdgeInsets.fromLTRB(10, 6, 4, 6),
                    child: Row(
                      children: [
                        Icon(
                          Icons.auto_awesome_rounded,
                          size: 16,
                          color: ext.twinIndicator,
                        ),
                        const SizedBox(width: 8),
                        Expanded(
                          child: Text(
                            ghost,
                            maxLines: 2,
                            overflow: TextOverflow.ellipsis,
                            style: textTheme.bodySmall?.copyWith(
                              color: ext.twinBadgeFg,
                              fontStyle: FontStyle.italic,
                            ),
                          ),
                        ),
                        const SizedBox(width: 6),
                        Container(
                          padding: const EdgeInsets.symmetric(
                            horizontal: 6,
                            vertical: 2,
                          ),
                          decoration: BoxDecoration(
                            color: scheme.surface.withValues(alpha: 0.75),
                            borderRadius: BorderRadius.circular(6),
                          ),
                          child: Text(
                            'Tab',
                            style: textTheme.labelSmall?.copyWith(
                              color: ext.twinIndicator,
                              fontWeight: FontWeight.w600,
                            ),
                          ),
                        ),
                        IconButton(
                          key: const Key('ghost_text_dismiss'),
                          onPressed: _dismissGhost,
                          icon: const Icon(Icons.close_rounded, size: 16),
                          color: ext.twinBadgeFg,
                          tooltip: 'Скрыть подсказку',
                          constraints: const BoxConstraints(
                            minWidth: 28,
                            minHeight: 28,
                          ),
                          padding: EdgeInsets.zero,
                          visualDensity: VisualDensity.compact,
                        ),
                      ],
                    ),
                  ),
                ),
              ),
            ),
          Row(
        crossAxisAlignment: CrossAxisAlignment.end,
        children: [
          Expanded(
            child: _isRecordingVoice
                ? Transform.translate(
              offset: Offset(_voiceDragDx, 0),
              child: Container(
                height: 46,
                padding: const EdgeInsets.symmetric(horizontal: AppSpacing.md),
                decoration: BoxDecoration(
                  color: _cancelVoiceBySwipe
                      ? scheme.errorContainer
                      : scheme.surfaceContainerHigh,
                  borderRadius: AppRadii.composerRadius,
                  border: Border.all(
                    color: _cancelVoiceBySwipe
                        ? scheme.error
                        : ext.hairlineBorder,
                  ),
                ),
                child: Row(
                  children: [
                    Icon(
                      _cancelVoiceBySwipe
                          ? Icons.delete_outline_rounded
                          : Icons.fiber_manual_record_rounded,
                      size: 18,
                      color: _cancelVoiceBySwipe
                          ? scheme.onErrorContainer
                          : scheme.error,
                    ),
                    const SizedBox(width: AppSpacing.xs),
                    Expanded(
                      child: Text(
                        _recordingLabel(),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: textTheme.bodyMedium?.copyWith(
                          color: _cancelVoiceBySwipe
                              ? scheme.onErrorContainer
                              : scheme.onSurface,
                          fontWeight: FontWeight.w500,
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            )
                : Focus(
              onKeyEvent: (node, event) {
                if (event is KeyDownEvent &&
                    event.logicalKey == LogicalKeyboardKey.tab &&
                    ghost != null) {
                  _acceptGhost();
                  return KeyEventResult.handled;
                }
                return KeyEventResult.ignored;
              },
              child: GestureDetector(
                onHorizontalDragEnd: ghost == null
                    ? null
                    : (details) {
                  if ((details.primaryVelocity ?? 0) > 120) {
                    _acceptGhost();
                  }
                },
                child: TextField(
                  controller: _controller,
                  focusNode: _focusNode,
                  enabled: widget.enabled,
                  minLines: 1,
                  maxLines: 5,
                  textInputAction: TextInputAction.send,
                  onSubmitted: (_) => _submitText(),
                  style: textTheme.bodyMedium,
                  decoration: InputDecoration(
                    hintText: ghost ?? 'Сообщение',
                    hintStyle: textTheme.bodyMedium?.copyWith(
                      color: ghost != null
                          ? ext.ghostText
                          : scheme.onSurfaceVariant.withValues(alpha: 0.7),
                      fontStyle: ghost != null ? FontStyle.italic : FontStyle.normal,
                    ),
                    contentPadding: const EdgeInsets.symmetric(
                      horizontal: AppSpacing.md,
                      vertical: AppSpacing.sm,
                    ),
                  ),
                ),
              ),
            ),
          ),
          const SizedBox(width: AppSpacing.xxs + 2),
          if (_hasManualInput)
            SizedBox(
              width: 44,
              height: 44,
              child: FilledButton(
                onPressed: widget.enabled ? _submitText : null,
                style: FilledButton.styleFrom(
                  padding: EdgeInsets.zero,
                  shape: const CircleBorder(),
                ),
                child: const Icon(Icons.arrow_upward_rounded, size: 20),
              ),
            )
          else
            GestureDetector(
              onTap: () {
                if (!_isRecordingVoice) {
                  _startRecording();
                } else {
                  _finishRecording();
                }
              },
              onLongPressStart: (_) => _startRecording(),
              onLongPressMoveUpdate: (details) =>
                  _updateRecordingDrag(details.offsetFromOrigin.dx),
              onLongPressEnd: (_) => _finishRecording(),
              child: AnimatedContainer(
                duration: AppDurations.fast,
                width: 44,
                height: 44,
                decoration: BoxDecoration(
                  color: _isRecordingVoice
                      ? scheme.error
                      : scheme.surfaceContainerHigh,
                  shape: BoxShape.circle,
                  border: Border.all(
                    color: _isRecordingVoice ? scheme.error : ext.hairlineBorder,
                  ),
                ),
                child: Icon(
                  _isRecordingVoice ? Icons.stop_rounded : Icons.mic_none_rounded,
                  size: 20,
                  color: _isRecordingVoice ? scheme.onError : scheme.onSurface,
                ),
              ),
            ),
        ],
      ),
        ],
      ),
    );
  }
}