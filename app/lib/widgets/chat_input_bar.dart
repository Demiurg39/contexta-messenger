import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';

import '../theme/app_tokens.dart';
import '../theme/messenger_theme_ext.dart';

class ChatInputBar extends StatefulWidget {
  const ChatInputBar({
    super.key,
    required this.onSendText,
    required this.onAttachPressed,
    required this.onVoiceRecorded,
    this.ghostText,
    this.onGhostTextAccepted,
    this.onGhostTextDismissed,
    this.enabled = true,
  });

  final ValueChanged<String> onSendText;
  final VoidCallback onAttachPressed;
  final ValueChanged<Duration> onVoiceRecorded;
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
  bool _isRecordingVoice = false;
  bool _cancelVoiceBySwipe = false;
  double _voiceDragDx = 0;
  DateTime? _recordingStartedAt;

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
    if (oldWidget.ghostText != widget.ghostText) {
      _ghostDismissedByTyping = false;
    }
  }

  void _handleTextChanged() {
    final nowHasText = _controller.text.isNotEmpty;
    if (nowHasText && !_ghostDismissedByTyping) {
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
    _controller.text = ghost;
    _controller.selection = TextSelection.collapsed(offset: ghost.length);
    _focusNode.requestFocus();
    widget.onGhostTextAccepted?.call(ghost);
    setState(() {
      _hasManualInput = true;
      _ghostDismissedByTyping = true;
    });
  }

  void _submitText() {
    final text = _controller.text.trim();
    if (text.isEmpty || !widget.enabled) return;
    widget.onSendText(text);
    _controller.clear();
    setState(() {
      _hasManualInput = false;
      _ghostDismissedByTyping = false;
    });
  }

  void _startRecording() {
    if (!widget.enabled || _isRecordingVoice) return;
    setState(() {
      _isRecordingVoice = true;
      _cancelVoiceBySwipe = false;
      _voiceDragDx = 0;
      _recordingStartedAt = DateTime.now();
    });
  }

  void _updateRecordingDrag(double dx) {
    if (!_isRecordingVoice) return;
    setState(() {
      _voiceDragDx = dx.clamp(-140.0, 0.0);
      _cancelVoiceBySwipe = _voiceDragDx < -56;
    });
  }

  void _finishRecording() {
    if (!_isRecordingVoice) return;
    final started = _recordingStartedAt;
    final shouldCancel = _cancelVoiceBySwipe;
    setState(() {
      _isRecordingVoice = false;
      _cancelVoiceBySwipe = false;
      _voiceDragDx = 0;
      _recordingStartedAt = null;
    });
    if (shouldCancel || started == null) return;
    final elapsed = DateTime.now().difference(started);
    widget.onVoiceRecorded(
      elapsed.inMilliseconds < 400 ? const Duration(seconds: 1) : elapsed,
    );
  }

  String _recordingLabel() {
    if (_cancelVoiceBySwipe) return 'Отпустите для отмены';
    final started = _recordingStartedAt;
    if (started == null) return '0:01 · Свайп влево — отмена';
    final sec = DateTime.now().difference(started).inSeconds.clamp(0, 3599);
    final m = (sec ~/ 60).toString();
    final s = (sec % 60).toString().padLeft(2, '0');
    return '$m:$s · Свайп влево — отмена';
  }

  @override
  void dispose() {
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
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.end,
        children: [
          IconButton(
            onPressed: widget.enabled && !_isRecordingVoice ? widget.onAttachPressed : null,
            icon: const Icon(Icons.attach_file_rounded),
            color: scheme.onSurfaceVariant,
            tooltip: 'Вложение',
          ),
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
                child: Stack(
                  alignment: Alignment.centerLeft,
                  children: [
                    if (ghost != null)
                      IgnorePointer(
                        child: Padding(
                          padding: const EdgeInsets.symmetric(
                            horizontal: AppSpacing.md + 1,
                            vertical: AppSpacing.sm,
                          ),
                          child: Text(
                            ghost,
                            maxLines: 2,
                            overflow: TextOverflow.ellipsis,
                            style: textTheme.bodyMedium?.copyWith(
                              color: ext.ghostText,
                              fontStyle: FontStyle.italic,
                            ),
                          ),
                        ),
                      ),
                    TextField(
                      controller: _controller,
                      focusNode: _focusNode,
                      enabled: widget.enabled,
                      minLines: 1,
                      maxLines: 5,
                      textInputAction: TextInputAction.send,
                      onSubmitted: (_) => _submitText(),
                      style: textTheme.bodyMedium,
                      decoration: InputDecoration(
                        hintText: ghost == null ? 'Сообщение' : null,
                        hintStyle: textTheme.bodyMedium?.copyWith(
                          color: scheme.onSurfaceVariant.withValues(alpha: 0.7),
                        ),
                        filled: true,
                        fillColor: Colors.transparent,
                        contentPadding: const EdgeInsets.symmetric(
                          horizontal: AppSpacing.md,
                          vertical: AppSpacing.sm,
                        ),
                      ),
                    ),
                    if (ghost != null)
                      Positioned(
                        right: 6,
                        child: Material(
                          color: scheme.secondaryContainer,
                          borderRadius: BorderRadius.circular(AppRadii.chip),
                          child: InkWell(
                            onTap: _acceptGhost,
                            borderRadius: BorderRadius.circular(AppRadii.chip),
                            child: Padding(
                              padding: const EdgeInsets.symmetric(
                                horizontal: 8,
                                vertical: 4,
                              ),
                              child: Text(
                                'Подставить',
                                style: textTheme.labelSmall?.copyWith(
                                  color: scheme.onSecondaryContainer,
                                  fontWeight: FontWeight.w600,
                                ),
                              ),
                            ),
                          ),
                        ),
                      ),
                  ],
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
    );
  }
}