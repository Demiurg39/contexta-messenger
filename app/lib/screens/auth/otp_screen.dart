import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';

import '../../theme/app_tokens.dart';
import '../../theme/messenger_theme_ext.dart';

class OtpScreen extends StatefulWidget {
  const OtpScreen({
    super.key,
    required this.phoneNumber,
    required this.onVerifyCode,
    required this.onResendCode,
    required this.onChangePhone,
    this.codeLength = 6,
    this.resendSeconds = 45,
    this.isLoading = false,
    this.errorText,
  });

  final String phoneNumber;
  final ValueChanged<String> onVerifyCode;
  final VoidCallback onResendCode;
  final VoidCallback onChangePhone;
  final int codeLength;
  final int resendSeconds;
  final bool isLoading;
  final String? errorText;

  @override
  State<OtpScreen> createState() => _OtpScreenState();
}

class _OtpScreenState extends State<OtpScreen> {
  late final List<TextEditingController> _controllers;
  late final List<FocusNode> _focusNodes;
  Timer? _timer;
  late int _secondsLeft;
  String? _localError;

  @override
  void initState() {
    super.initState();
    _controllers = List.generate(
      widget.codeLength,
          (_) => TextEditingController(),
    );
    _focusNodes = List.generate(widget.codeLength, (_) => FocusNode());
    _startTimer();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted && _focusNodes.isNotEmpty) {
        _focusNodes.first.requestFocus();
      }
    });
  }

  void _startTimer() {
    _timer?.cancel();
    setState(() => _secondsLeft = widget.resendSeconds);
    _timer = Timer.periodic(const Duration(seconds: 1), (t) {
      if (!mounted) {
        t.cancel();
        return;
      }
      if (_secondsLeft <= 1) {
        t.cancel();
        setState(() => _secondsLeft = 0);
      } else {
        setState(() => _secondsLeft -= 1);
      }
    });
  }

  String get _currentCode => _controllers.map((c) => c.text).join();

  void _onDigitChanged(int index, String raw) {
    if (_localError != null) {
      setState(() => _localError = null);
    }

    final digits = raw.replaceAll(RegExp(r'\D'), '');
    if (digits.length > 1) {
      for (var i = 0; i < widget.codeLength; i++) {
        _controllers[i].text = i < digits.length ? digits[i] : '';
      }
      final target = digits.length.clamp(0, widget.codeLength - 1);
      _focusNodes[target].requestFocus();
      if (digits.length >= widget.codeLength) {
        _submit();
      }
      return;
    }

    _controllers[index].text = digits;
    _controllers[index].selection =
        TextSelection.collapsed(offset: digits.length);

    if (digits.isNotEmpty) {
      if (index + 1 < widget.codeLength) {
        _focusNodes[index + 1].requestFocus();
      } else {
        _focusNodes[index].unfocus();
        _submit();
      }
    } else if (index > 0) {
      _focusNodes[index - 1].requestFocus();
    }
  }

  void _submit() {
    if (widget.isLoading) return;
    final code = _currentCode;
    if (code.length < widget.codeLength) {
      setState(() => _localError = 'Введите код полностью');
      return;
    }
    setState(() => _localError = null);
    widget.onVerifyCode(code);
  }

  void _handleResend() {
    if (_secondsLeft > 0 || widget.isLoading) return;
    for (final c in _controllers) {
      c.clear();
    }
    _focusNodes.first.requestFocus();
    _startTimer();
    widget.onResendCode();
  }

  @override
  void dispose() {
    _timer?.cancel();
    for (final c in _controllers) {
      c.dispose();
    }
    for (final f in _focusNodes) {
      f.dispose();
    }
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final textTheme = Theme.of(context).textTheme;
    final ext = context.messengerExt;

    final activeError = _localError ?? widget.errorText;

    return Scaffold(
      appBar: AppBar(
        leading: IconButton(
          onPressed: widget.isLoading ? null : widget.onChangePhone,
          icon: const Icon(Icons.arrow_back_rounded),
          tooltip: 'Изменить номер',
        ),
      ),
      body: SafeArea(
        child: Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 420),
            child: Padding(
              padding: const EdgeInsets.all(AppSpacing.lg),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Text('Код из СМС', style: textTheme.headlineSmall),
                  const SizedBox(height: AppSpacing.xs),
                  Row(
                    children: [
                      Flexible(
                        child: Text(
                          'Отправили на ${widget.phoneNumber}',
                          style: textTheme.bodyMedium?.copyWith(
                            color: scheme.onSurfaceVariant,
                          ),
                        ),
                      ),
                      TextButton(
                        onPressed: widget.isLoading ? null : widget.onChangePhone,
                        child: const Text('Изменить'),
                      ),
                    ],
                  ),
                  const SizedBox(height: AppSpacing.lg),
                  Row(
                    mainAxisAlignment: MainAxisAlignment.spaceBetween,
                    children: List.generate(widget.codeLength, (index) {
                      return SizedBox(
                        width: 46,
                        height: 54,
                        child: TextField(
                          controller: _controllers[index],
                          focusNode: _focusNodes[index],
                          enabled: !widget.isLoading,
                          textAlign: TextAlign.center,
                          keyboardType: TextInputType.number,
                          style: textTheme.headlineSmall,
                          inputFormatters: [
                            FilteringTextInputFormatter.digitsOnly,
                          ],
                          onChanged: (v) => _onDigitChanged(index, v),
                          decoration: InputDecoration(
                            contentPadding: EdgeInsets.zero,
                            enabledBorder: OutlineInputBorder(
                              borderRadius: BorderRadius.circular(AppRadii.card),
                              borderSide: BorderSide(
                                color: activeError != null
                                    ? scheme.error
                                    : ext.hairlineBorder,
                              ),
                            ),
                            focusedBorder: OutlineInputBorder(
                              borderRadius: BorderRadius.circular(AppRadii.card),
                              borderSide: BorderSide(
                                color: activeError != null
                                    ? scheme.error
                                    : scheme.primary,
                                width: 1.6,
                              ),
                            ),
                          ),
                        ),
                      );
                    }),
                  ),
                  if (activeError != null && activeError.isNotEmpty) ...[
                    const SizedBox(height: AppSpacing.sm),
                    Text(
                      activeError,
                      style: textTheme.bodySmall?.copyWith(color: scheme.error),
                    ),
                  ],
                  const SizedBox(height: AppSpacing.lg),
                  SizedBox(
                    height: 50,
                    child: FilledButton(
                      onPressed: widget.isLoading ? null : _submit,
                      style: FilledButton.styleFrom(
                        shape: RoundedRectangleBorder(
                          borderRadius: AppRadii.composerRadius,
                        ),
                      ),
                      child: widget.isLoading
                          ? SizedBox(
                        width: 20,
                        height: 20,
                        child: CircularProgressIndicator(
                          strokeWidth: 2.2,
                          color: scheme.onPrimary,
                        ),
                      )
                          : const Text('Подтвердить'),
                    ),
                  ),
                  const SizedBox(height: AppSpacing.md),
                  Center(
                    child: _secondsLeft > 0
                        ? Text(
                      'Отправить повторно через $_secondsLeft с',
                      style: textTheme.bodySmall,
                    )
                        : TextButton(
                      onPressed: _handleResend,
                      child: const Text('Отправить код повторно'),
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}