import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../models/ui_models.dart';
import '../theme/app_tokens.dart';
import '../theme/messenger_theme_ext.dart';
import 'ghost_text_helper.dart';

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
    this.onTextChanged,
    this.onRequestLocalCompletion,
    this.onRequestServerSuggestion,
    this.onPredictiveServerSuggestion,
    this.enablePredictiveGhostText = false,
    this.replyingTo,
    this.onCancelReply,
    this.editingMessage,
    this.onCancelEdit,
    this.onSubmitEdit,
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
  final ValueChanged<String>? onTextChanged;
  final Future<String?> Function(String prefix)? onRequestLocalCompletion;
  final Future<String?> Function(String draftPrefix)? onRequestServerSuggestion;
  final Future<String?> Function(String draftPrefix)?
      onPredictiveServerSuggestion;
  final bool enablePredictiveGhostText;
  final ReplyPreviewModel? replyingTo;
  final VoidCallback? onCancelReply;
  final EditingMessageModel? editingMessage;
  final VoidCallback? onCancelEdit;
  final ValueChanged<String>? onSubmitEdit;
  final bool enabled;

  @override
  State<ChatInputBar> createState() => _ChatInputBarState();
}

class _ChatInputBarState extends State<ChatInputBar> {
  final TextEditingController _controller = TextEditingController();
  final FocusNode _focusNode = FocusNode();

  bool _hasManualInput = false;
  bool _serverDraftDismissed = false;
  bool _localCompletionDismissed = false;
  String? _localCompletion;
  Timer? _localDebounce;
  int _localRequestSeq = 0;
  Timer? _predictiveDebounce;
  DateTime? _lastPredictiveAt;
  bool _isRequestingServerSuggestion = false;

  bool _isRecordingVoice = false;
  bool _cancelVoiceBySwipe = false;
  double _voiceDragDx = 0;
  DateTime? _recordingStartedAt;
  Timer? _recordingTimer;
  int _recordingSeconds = 0;

  GhostSuggestion? get _activeSuggestion {
    if (!widget.enabled || _isRecordingVoice) return null;
    final effectiveServer = _serverDraftDismissed ? null : widget.ghostText;
    final effectiveLocal = _localCompletionDismissed ? null : _localCompletion;
    return computeGhostSuggestion(
      typed: _controller.text,
      serverDraft: effectiveServer,
      localSuggestion: effectiveLocal,
    );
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
      _serverDraftDismissed = false;
    }
    if (oldWidget.editingMessage?.messageId !=
        widget.editingMessage?.messageId) {
      if (widget.editingMessage != null) {
        final orig = widget.editingMessage!.originalText;
        _controller.value = TextEditingValue(
          text: orig,
          selection: TextSelection.collapsed(offset: orig.length),
        );
        _focusNode.requestFocus();
      } else if (oldWidget.editingMessage != null) {
        _controller.clear();
      }
    }
    if (oldWidget.replyingTo?.messageId != widget.replyingTo?.messageId &&
        widget.replyingTo != null) {
      _focusNode.requestFocus();
    }
  }

  void _handleTextChanged() {
    final text = _controller.text;
    final nowHasText = text.isNotEmpty;
    widget.onTextChanged?.call(text);

    _localCompletionDismissed = false;
    final effectiveServer = _serverDraftDismissed ? null : widget.ghostText;
    final serverMatch = computeGhostSuggestion(
      typed: text,
      serverDraft: effectiveServer,
    );

    if (serverMatch != null && serverMatch.isFromServer) {
      _localDebounce?.cancel();
      _predictiveDebounce?.cancel();
      _localRequestSeq++;
      _localCompletion = null;
    } else if (widget.onRequestLocalCompletion != null &&
        text.trim().runes.length >= 3) {
      _scheduleLocalCompletion(text);
      _schedulePredictiveSuggestion(text);
    } else {
      _localDebounce?.cancel();
      _predictiveDebounce?.cancel();
      _localRequestSeq++;
      _localCompletion = null;
    }

    setState(() {
      _hasManualInput = nowHasText;
    });
  }

  void _schedulePredictiveSuggestion(String draftText) {
    _predictiveDebounce?.cancel();
    if (!widget.enablePredictiveGhostText ||
        widget.editingMessage != null ||
        _isRecordingVoice ||
        _isRequestingServerSuggestion) {
      return;
    }
    final callback =
        widget.onPredictiveServerSuggestion ?? widget.onRequestServerSuggestion;
    if (callback == null) return;
    if (draftText.trim().runes.length < 12) return;

    _predictiveDebounce = Timer(const Duration(milliseconds: 1200), () async {
      if (!mounted || _controller.text != draftText) return;
      if (_activeSuggestion != null || _isRequestingServerSuggestion) return;
      final now = DateTime.now();
      if (_lastPredictiveAt != null &&
          now.difference(_lastPredictiveAt!) < const Duration(seconds: 8)) {
        return;
      }
      _lastPredictiveAt = now;
      _serverDraftDismissed = false;
      try {
        await callback(draftText);
      } catch (_) {
        // Predictive ghost-text is strictly best-effort and silent on error.
      }
    });
  }

  void _scheduleLocalCompletion(String prefix) {
    _localDebounce?.cancel();
    final seq = ++_localRequestSeq;
    _localDebounce = Timer(const Duration(milliseconds: 80), () async {
      try {
        final result = await widget.onRequestLocalCompletion!(prefix);
        if (!mounted || seq != _localRequestSeq) return;
        if (_controller.text != prefix) return;
        final cleaned = result?.trim();
        if (cleaned != _localCompletion) {
          setState(() => _localCompletion = cleaned);
        }
      } catch (_) {
        // Local autocomplete is best-effort and must never surface errors.
      }
    });
  }

  void _acceptGhost() {
    final suggestion = _activeSuggestion;
    if (suggestion == null) return;
    _localDebounce?.cancel();
    _localRequestSeq++;
    _localCompletion = null;
    _controller.value = TextEditingValue(
      text: suggestion.fullText,
      selection: TextSelection.collapsed(offset: suggestion.fullText.length),
    );
    _focusNode.requestFocus();
    if (suggestion.isFromServer) {
      widget.onGhostTextAccepted?.call(suggestion.fullText);
    }
    setState(() {
      _hasManualInput = suggestion.fullText.isNotEmpty;
    });
  }

  void _dismissGhost() {
    final suggestion = _activeSuggestion;
    if (suggestion == null) return;
    if (suggestion.isFromServer) {
      setState(() => _serverDraftDismissed = true);
      widget.onGhostTextDismissed?.call();
    } else {
      _localDebounce?.cancel();
      _localRequestSeq++;
      setState(() {
        _localCompletionDismissed = true;
        _localCompletion = null;
      });
    }
  }

  Future<void> _triggerOnDemandSuggestion() async {
    if (!widget.enabled ||
        _isRequestingServerSuggestion ||
        widget.onRequestServerSuggestion == null) {
      return;
    }
    setState(() {
      _isRequestingServerSuggestion = true;
      _serverDraftDismissed = false;
    });
    try {
      await widget.onRequestServerSuggestion!(_controller.text);
    } finally {
      if (mounted) {
        setState(() => _isRequestingServerSuggestion = false);
      }
    }
  }

  void _submitText() {
    final text = _controller.text.trim();
    if (text.isEmpty || !widget.enabled) return;
    _localDebounce?.cancel();
    _localRequestSeq++;
    _localCompletion = null;
    final isEditing = widget.editingMessage != null && widget.onSubmitEdit != null;
    _controller.clear();
    setState(() {
      _hasManualInput = false;
      _serverDraftDismissed = false;
      _localCompletionDismissed = false;
    });
    _focusNode.requestFocus();
    if (isEditing) {
      widget.onSubmitEdit!(text);
    } else {
      widget.onSendText(text);
    }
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
    _localDebounce?.cancel();
    _predictiveDebounce?.cancel();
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
    final suggestion = _activeSuggestion;
    final typed = _controller.text;
    final showInlineOverlay = suggestion != null &&
        typed.isNotEmpty &&
        !typed.contains('\n') &&
        !suggestion.inlineSuffix.contains('\n');
    final hasSuggestButton = widget.onRequestServerSuggestion != null;
    final rightPadding = hasSuggestButton ? 44.0 : AppSpacing.md;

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
          if (widget.editingMessage != null && !_isRecordingVoice)
            Padding(
              padding: const EdgeInsets.only(bottom: AppSpacing.xs),
              child: Container(
                key: const Key('editing_banner'),
                padding: const EdgeInsets.fromLTRB(10, 6, 4, 6),
                decoration: BoxDecoration(
                  color: scheme.secondaryContainer.withValues(alpha: 0.65),
                  borderRadius: BorderRadius.circular(AppRadii.chip),
                  border: Border(
                    left: BorderSide(color: scheme.primary, width: 3),
                  ),
                ),
                child: Row(
                  children: [
                    Icon(Icons.edit_outlined, size: 16, color: scheme.primary),
                    const SizedBox(width: 8),
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          Text(
                            'Редактирование',
                            style: textTheme.labelSmall?.copyWith(
                              color: scheme.primary,
                              fontWeight: FontWeight.w700,
                            ),
                          ),
                          Text(
                            widget.editingMessage!.originalText,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: textTheme.bodySmall?.copyWith(
                              color: scheme.onSecondaryContainer,
                            ),
                          ),
                        ],
                      ),
                    ),
                    IconButton(
                      key: const Key('cancel_edit_button'),
                      onPressed: widget.onCancelEdit,
                      icon: const Icon(Icons.close_rounded, size: 16),
                      tooltip: 'Отменить редактирование',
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
            )
          else if (widget.replyingTo != null && !_isRecordingVoice)
            Padding(
              padding: const EdgeInsets.only(bottom: AppSpacing.xs),
              child: Container(
                key: const Key('reply_preview_banner'),
                padding: const EdgeInsets.fromLTRB(10, 6, 4, 6),
                decoration: BoxDecoration(
                  color: scheme.surfaceContainerHigh,
                  borderRadius: BorderRadius.circular(AppRadii.chip),
                  border: Border(
                    left: BorderSide(color: scheme.primary, width: 3),
                  ),
                ),
                child: Row(
                  children: [
                    Icon(Icons.reply_rounded, size: 16, color: scheme.primary),
                    const SizedBox(width: 8),
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          Text(
                            'Ответ для ${widget.replyingTo!.senderLabel}',
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: textTheme.labelSmall?.copyWith(
                              color: scheme.primary,
                              fontWeight: FontWeight.w700,
                            ),
                          ),
                          Text(
                            widget.replyingTo!.snippet,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: textTheme.bodySmall?.copyWith(
                              color: scheme.onSurfaceVariant,
                            ),
                          ),
                        ],
                      ),
                    ),
                    IconButton(
                      key: const Key('cancel_reply_button'),
                      onPressed: widget.onCancelReply,
                      icon: const Icon(Icons.close_rounded, size: 16),
                      tooltip: 'Отменить ответ',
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
          if (suggestion != null &&
              widget.editingMessage == null &&
              !_isRecordingVoice)
            Padding(
              padding: const EdgeInsets.only(bottom: AppSpacing.xs),
              child: Material(
                color: ext.twinBadgeBg.withValues(alpha: 0.72),
                shape: RoundedRectangleBorder(
                  borderRadius: BorderRadius.circular(AppRadii.chip),
                  side: BorderSide(
                    color: ext.twinIndicator.withValues(alpha: 0.35),
                  ),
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
                          suggestion.isFromServer
                              ? Icons.auto_awesome_rounded
                              : Icons.bolt_rounded,
                          size: 16,
                          color: ext.twinIndicator,
                        ),
                        const SizedBox(width: 8),
                        Expanded(
                          child: Text(
                            suggestion.fullText,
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
                            'Tab / тап — принять',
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
                          padding: const EdgeInsets.symmetric(
                            horizontal: AppSpacing.md,
                          ),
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
                          if (event is KeyDownEvent) {
                            if (suggestion != null &&
                                widget.editingMessage == null) {
                              if (event.logicalKey == LogicalKeyboardKey.tab) {
                                _acceptGhost();
                                return KeyEventResult.handled;
                              }
                              if (event.logicalKey ==
                                  LogicalKeyboardKey.escape) {
                                _dismissGhost();
                                return KeyEventResult.handled;
                              }
                            } else if (event.logicalKey ==
                                LogicalKeyboardKey.escape) {
                              if (widget.editingMessage != null) {
                                widget.onCancelEdit?.call();
                                return KeyEventResult.handled;
                              }
                              if (widget.replyingTo != null) {
                                widget.onCancelReply?.call();
                                return KeyEventResult.handled;
                              }
                            }
                          }
                          return KeyEventResult.ignored;
                        },
                        child: GestureDetector(
                          onHorizontalDragEnd: suggestion == null
                              ? null
                              : (details) {
                                  if ((details.primaryVelocity ?? 0) > 120) {
                                    _acceptGhost();
                                  }
                                },
                          child: Stack(
                            alignment: Alignment.centerLeft,
                            children: [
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
                                  hintText: suggestion != null && typed.isEmpty
                                      ? suggestion.fullText
                                      : 'Сообщение',
                                  hintStyle: textTheme.bodyMedium?.copyWith(
                                    color: suggestion != null && typed.isEmpty
                                        ? ext.ghostText
                                        : scheme.onSurfaceVariant
                                            .withValues(alpha: 0.7),
                                    fontStyle:
                                        suggestion != null && typed.isEmpty
                                            ? FontStyle.italic
                                            : FontStyle.normal,
                                  ),
                                  contentPadding: EdgeInsets.fromLTRB(
                                    AppSpacing.md,
                                    AppSpacing.sm,
                                    rightPadding,
                                    AppSpacing.sm,
                                  ),
                                  suffixIcon: hasSuggestButton
                                      ? IconButton(
                                          key: const Key('twin_suggest_button'),
                                          onPressed: widget.enabled &&
                                                  !_isRequestingServerSuggestion
                                              ? _triggerOnDemandSuggestion
                                              : null,
                                          tooltip: 'Подсказка двойника',
                                          icon: _isRequestingServerSuggestion
                                              ? SizedBox(
                                                  width: 16,
                                                  height: 16,
                                                  child:
                                                      CircularProgressIndicator(
                                                    strokeWidth: 2,
                                                    color: ext.twinIndicator,
                                                  ),
                                                )
                                              : Icon(
                                                  Icons.auto_awesome_rounded,
                                                  size: 18,
                                                  color: ext.twinIndicator,
                                                ),
                                        )
                                      : null,
                                ),
                              ),
                              if (showInlineOverlay)
                                Positioned.fill(
                                  child: IgnorePointer(
                                    child: Align(
                                      alignment: Alignment.centerLeft,
                                      child: Padding(
                                        padding: EdgeInsets.fromLTRB(
                                          AppSpacing.md + 1.5,
                                          AppSpacing.sm,
                                          rightPadding,
                                          AppSpacing.sm,
                                        ),
                                        child: Builder(
                                          builder: (_) {
                                            final spans =
                                                formatInlineOverlaySpans(
                                              typed,
                                              suggestion.inlineSuffix,
                                            );
                                            return Text.rich(
                                              key: const Key(
                                                'ghost_text_inline_overlay',
                                              ),
                                              TextSpan(
                                                style: textTheme.bodyMedium,
                                                children: [
                                                  TextSpan(
                                                    text: spans.typedOverlay,
                                                    style: const TextStyle(
                                                      color: Colors.transparent,
                                                    ),
                                                  ),
                                                  TextSpan(
                                                    text: spans.suffixOverlay,
                                                    style: TextStyle(
                                                      color: ext.ghostText,
                                                    ),
                                                  ),
                                                ],
                                              ),
                                              maxLines: 1,
                                              overflow: TextOverflow.clip,
                                            );
                                          },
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
                    child: Icon(
                  widget.editingMessage != null
                      ? Icons.check_rounded
                      : Icons.arrow_upward_rounded,
                  size: 20,
                ),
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
                        color: _isRecordingVoice
                            ? scheme.error
                            : ext.hairlineBorder,
                      ),
                    ),
                    child: Icon(
                      _isRecordingVoice
                          ? Icons.stop_rounded
                          : Icons.mic_none_rounded,
                      size: 20,
                      color:
                          _isRecordingVoice ? scheme.onError : scheme.onSurface,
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
