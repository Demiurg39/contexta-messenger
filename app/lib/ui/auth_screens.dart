import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart' as mui;

import '../router/app_router.dart';
import '../state/auth_controller.dart';

class AuthPhoneScreen extends ConsumerStatefulWidget {
  const AuthPhoneScreen({super.key});

  @override
  ConsumerState<AuthPhoneScreen> createState() => _AuthPhoneScreenState();
}

class _AuthPhoneScreenState extends ConsumerState<AuthPhoneScreen> {
  final _phoneController = mui.TextEditingController(text: '+996555000111');

  @override
  void dispose() {
    _phoneController.dispose();
    super.dispose();
  }

  Future<void> _submit() async {
    final phone = _phoneController.text.trim();
    if (phone.isEmpty) return;

    await ref.read(authControllerProvider.notifier).requestOtp(phone);
    final err = ref.read(authControllerProvider).error;
    if (!mounted || err != null) return;
    context.push(AppRoutes.authOtp);
  }

  @override
  mui.Widget build(mui.BuildContext context) {
    final authState = ref.watch(authControllerProvider);

    return mui.Scaffold(
      appBar: mui.AppBar(title: const mui.Text('Вход в Contexta')),
      body: mui.Padding(
        padding: const mui.EdgeInsets.all(16),
        child: mui.Column(
          crossAxisAlignment: mui.CrossAxisAlignment.stretch,
          children: [
            const mui.Text(
              'Введите номер телефона, чтобы получить код подтверждения.',
            ),
            const mui.SizedBox(height: 16),
            mui.TextField(
              controller: _phoneController,
              keyboardType: mui.TextInputType.phone,
              decoration: const mui.InputDecoration(
                labelText: 'Номер телефона',
                hintText: '+996555000111',
                border: mui.OutlineInputBorder(),
              ),
              onSubmitted: (_) => _submit(),
            ),
            if (authState.error != null) ...[
              const mui.SizedBox(height: 8),
              mui.Text(
                'Ошибка: ${authState.error}',
                style: mui.TextStyle(
                  color: mui.Theme.of(context).colorScheme.error,
                ),
              ),
            ],
            const mui.SizedBox(height: 16),
            mui.FilledButton(
              onPressed: authState.isLoading ? null : _submit,
              child: authState.isLoading
                  ? const mui.SizedBox(
                      width: 18,
                      height: 18,
                      child: mui.CircularProgressIndicator(strokeWidth: 2),
                    )
                  : const mui.Text('Получить код'),
            ),
          ],
        ),
      ),
    );
  }
}

class AuthOtpScreen extends ConsumerStatefulWidget {
  const AuthOtpScreen({super.key});

  @override
  ConsumerState<AuthOtpScreen> createState() => _AuthOtpScreenState();
}

class _AuthOtpScreenState extends ConsumerState<AuthOtpScreen> {
  final _codeController = mui.TextEditingController(text: '1234');

  @override
  void dispose() {
    _codeController.dispose();
    super.dispose();
  }

  Future<void> _verify() async {
    final code = _codeController.text.trim();
    if (code.isEmpty) return;

    final authState = ref.read(authControllerProvider);
    final phone = authState.pendingPhone ?? '+996555000111';

    final result = await ref
        .read(authControllerProvider.notifier)
        .verifyOtp(phone: phone, code: code);
    if (!mounted || result == null) return;

    if (!result.user.isProfileComplete) {
      context.go(AppRoutes.authProfileSetup);
    } else {
      context.go(AppRoutes.chats);
    }
  }

  @override
  mui.Widget build(mui.BuildContext context) {
    final authState = ref.watch(authControllerProvider);
    final phone = authState.pendingPhone ?? '+996555000111';

    return mui.Scaffold(
      appBar: mui.AppBar(title: const mui.Text('Подтверждение кода')),
      body: mui.Padding(
        padding: const mui.EdgeInsets.all(16),
        child: mui.Column(
          crossAxisAlignment: mui.CrossAxisAlignment.stretch,
          children: [
            mui.Text('Код отправлен на номер $phone.'),
            const mui.SizedBox(height: 16),
            mui.TextField(
              controller: _codeController,
              keyboardType: mui.TextInputType.number,
              decoration: const mui.InputDecoration(
                labelText: 'OTP-код',
                hintText: '1234',
                border: mui.OutlineInputBorder(),
              ),
              onSubmitted: (_) => _verify(),
            ),
            if (authState.error != null) ...[
              const mui.SizedBox(height: 8),
              mui.Text(
                'Ошибка: ${authState.error}',
                style: mui.TextStyle(
                  color: mui.Theme.of(context).colorScheme.error,
                ),
              ),
            ],
            const mui.SizedBox(height: 16),
            mui.FilledButton(
              onPressed: authState.isLoading ? null : _verify,
              child: authState.isLoading
                  ? const mui.SizedBox(
                      width: 18,
                      height: 18,
                      child: mui.CircularProgressIndicator(strokeWidth: 2),
                    )
                  : const mui.Text('Подтвердить'),
            ),
          ],
        ),
      ),
    );
  }
}

class AuthProfileSetupScreen extends ConsumerStatefulWidget {
  const AuthProfileSetupScreen({super.key});

  @override
  ConsumerState<AuthProfileSetupScreen> createState() =>
      _AuthProfileSetupScreenState();
}

class _AuthProfileSetupScreenState
    extends ConsumerState<AuthProfileSetupScreen> {
  final _firstNameController = mui.TextEditingController();
  final _lastNameController = mui.TextEditingController();
  final _usernameController = mui.TextEditingController();
  final _bioController = mui.TextEditingController();

  @override
  void dispose() {
    _firstNameController.dispose();
    _lastNameController.dispose();
    _usernameController.dispose();
    _bioController.dispose();
    super.dispose();
  }

  Future<void> _save() async {
    final firstName = _firstNameController.text.trim();
    if (firstName.isEmpty) return;

    final updated = await ref
        .read(authControllerProvider.notifier)
        .completeProfile(
          firstName: firstName,
          lastName: _lastNameController.text.trim().isEmpty
              ? null
              : _lastNameController.text.trim(),
          username: _usernameController.text.trim().isEmpty
              ? null
              : _usernameController.text.trim(),
          bio: _bioController.text.trim().isEmpty
              ? null
              : _bioController.text.trim(),
        );
    if (!mounted || updated == null) return;
    context.go(AppRoutes.chats);
  }

  @override
  mui.Widget build(mui.BuildContext context) {
    final authState = ref.watch(authControllerProvider);

    return mui.Scaffold(
      appBar: mui.AppBar(title: const mui.Text('Настройка профиля')),
      body: mui.ListView(
        padding: const mui.EdgeInsets.all(16),
        children: [
          mui.TextField(
            controller: _firstNameController,
            decoration: const mui.InputDecoration(
              labelText: 'Имя *',
              border: mui.OutlineInputBorder(),
            ),
          ),
          const mui.SizedBox(height: 12),
          mui.TextField(
            controller: _lastNameController,
            decoration: const mui.InputDecoration(
              labelText: 'Фамилия',
              border: mui.OutlineInputBorder(),
            ),
          ),
          const mui.SizedBox(height: 12),
          mui.TextField(
            controller: _usernameController,
            decoration: const mui.InputDecoration(
              labelText: 'Username',
              hintText: 'daniyar_dev',
              border: mui.OutlineInputBorder(),
            ),
          ),
          const mui.SizedBox(height: 12),
          mui.TextField(
            controller: _bioController,
            maxLines: 2,
            decoration: const mui.InputDecoration(
              labelText: 'О себе',
              border: mui.OutlineInputBorder(),
            ),
          ),
          if (authState.error != null) ...[
            const mui.SizedBox(height: 8),
            mui.Text(
              'Ошибка: ${authState.error}',
              style: mui.TextStyle(
                color: mui.Theme.of(context).colorScheme.error,
              ),
            ),
          ],
          const mui.SizedBox(height: 16),
          mui.FilledButton(
            onPressed: authState.isLoading ? null : _save,
            child: authState.isLoading
                ? const mui.SizedBox(
                    width: 18,
                    height: 18,
                    child: mui.CircularProgressIndicator(strokeWidth: 2),
                  )
                : const mui.Text('Сохранить и продолжить'),
          ),
        ],
      ),
    );
  }
}
