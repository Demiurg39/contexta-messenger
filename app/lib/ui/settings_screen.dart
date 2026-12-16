import '../services/biometric_and_push_service.dart';
import 'package:flutter/material.dart' as fm;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart' as mui;

import '../router/app_router.dart';
import '../services/platform_services.dart';
import '../src/rust/third_party/contexta_common/models.dart';
import '../state/auth_controller.dart';
import '../state/theme_notifier.dart';
import '../state/twin_memory_controller.dart';

class SettingsScreen extends ConsumerStatefulWidget {
  const SettingsScreen({super.key});

  @override
  ConsumerState<SettingsScreen> createState() => _SettingsScreenState();
}

class _SettingsScreenState extends ConsumerState<SettingsScreen> {
  final _personaController = mui.TextEditingController();
  final _delayController = mui.TextEditingController(text: '15');
  final _tokenController = mui.TextEditingController();

  bool _initializedFromDto = false;
  bool _twinEnabled = false;
  TwinMode _twinMode = TwinMode.values.first;
  bool _saving = false;
  bool _biometricAvailable = false;
  bool _biometricUnlocked = false;

  @override
  void initState() {
    super.initState();
    Future<void>.microtask(_checkBiometrics);
  }

  Future<void> _checkBiometrics() async {
    final bio = ref.read(biometricAuthServiceProvider);
    final available = await bio.isBiometricAvailable();
    if (mounted) {
      setState(() => _biometricAvailable = available);
    }
  }

  Future<void> _authenticateBiometric() async {
    final bio = ref.read(biometricAuthServiceProvider);
    final ok = await bio.authenticate(
      localizedReason: 'Подтвердите вход с помощью биометрии',
    );
    if (!mounted) return;
    setState(() => _biometricUnlocked = ok);
    mui.ScaffoldMessenger.of(context).showSnackBar(
      mui.SnackBar(
        content: mui.Text(
          ok
              ? 'Биометрическая проверка пройдена'
              : 'Биометрия недоступна или отменена',
        ),
      ),
    );
  }

  @override
  void dispose() {
    _personaController.dispose();
    _delayController.dispose();
    _tokenController.dispose();
    super.dispose();
  }

  void _syncOnce(TwinSettingsDto dto) {
    if (_initializedFromDto) return;
    _initializedFromDto = true;
    _twinEnabled = dto.enabled;
    _twinMode = dto.mode;
    _personaController.text = dto.personaPrompt;
    _delayController.text = '${dto.autoReplyDelaySecs}';
  }

  Future<void> _saveTwin() async {
    if (_saving) return;
    setState(() => _saving = true);
    try {
      final delay = int.tryParse(_delayController.text.trim()) ?? 15;
      await ref.read(twinSettingsProvider.notifier).updateSettings(
            enabled: _twinEnabled,
            mode: _twinMode,
            personaPrompt: _personaController.text.trim(),
            autoReplyDelaySecs: delay < 0 ? 0 : delay,
          );
      if (mounted) {
        mui.ScaffoldMessenger.of(context).showSnackBar(
          const mui.SnackBar(content: mui.Text('Настройки двойника сохранены')),
        );
      }
    } finally {
      if (mounted) setState(() => _saving = false);
    }
  }

  Future<void> _registerToken() async {
    final token = _tokenController.text.trim();
    if (token.isEmpty) return;
    await ref.read(pushNotificationsServiceProvider).syncTokenWithBackend(
      token,
      ref.read(platformServicesProvider).registerPushToken,
    );
    if (mounted) {
      mui.ScaffoldMessenger.of(context).showSnackBar(
        const mui.SnackBar(content: mui.Text('Токен устройства зарегистрирован')),
      );
    }
  }

  @override
  mui.Widget build(mui.BuildContext context) {
    final themeState = ref.watch(themeNotifierProvider);
    final twinAsync = ref.watch(twinSettingsProvider);

    return mui.Scaffold(
      appBar: mui.AppBar(title: const mui.Text('Настройки и ИИ-двойник')),
      body: mui.ListView(
        padding: const mui.EdgeInsets.all(16),
        children: [
          mui.ListTile(
            contentPadding: mui.EdgeInsets.zero,
            leading: const mui.Icon(mui.Icons.person_outline),
            title: const mui.Text('Профиль'),
            trailing: const mui.Icon(mui.Icons.chevron_right),
            onTap: () => context.push(AppRoutes.profile),
          ),
          mui.ListTile(
            contentPadding: mui.EdgeInsets.zero,
            leading: const mui.Icon(mui.Icons.contacts_outlined),
            title: const mui.Text('Контакты'),
            trailing: const mui.Icon(mui.Icons.chevron_right),
            onTap: () => context.push(AppRoutes.contacts),
          ),
          const mui.Divider(height: 24),
          mui.Text(
            'Тема оформления',
            style: mui.Theme.of(context).textTheme.titleMedium,
          ),
          const mui.SizedBox(height: 8),
          mui.SegmentedButton<fm.ThemeMode>(
            segments: const [
              mui.ButtonSegment(
                value: fm.ThemeMode.system,
                label: mui.Text('Система'),
                icon: mui.Icon(mui.Icons.brightness_auto),
              ),
              mui.ButtonSegment(
                value: fm.ThemeMode.light,
                label: mui.Text('Светлая'),
                icon: mui.Icon(mui.Icons.light_mode),
              ),
              mui.ButtonSegment(
                value: fm.ThemeMode.dark,
                label: mui.Text('Тёмная'),
                icon: mui.Icon(mui.Icons.dark_mode),
              ),
            ],
            selected: {themeState.themeMode},
            onSelectionChanged: (selection) {
              ref
                  .read(themeNotifierProvider.notifier)
                  .setThemeMode(selection.first);
            },
          ),
          const mui.SizedBox(height: 8),
          mui.SwitchListTile(
            contentPadding: mui.EdgeInsets.zero,
            title: const mui.Text('Показывать @username в шапке'),
            value: themeState.showUsernameInHeader,
            onChanged: (val) => ref
                .read(themeNotifierProvider.notifier)
                .setShowUsernameInHeader(val),
          ),
          mui.SwitchListTile(
            contentPadding: mui.EdgeInsets.zero,
            title: const mui.Text('Системная палитра Material You'),
            value: themeState.useDynamicColor,
            onChanged: (val) => ref
                .read(themeNotifierProvider.notifier)
                .setUseDynamicColor(val),
          ),
          const mui.Divider(height: 32),
          mui.Text(
            'ИИ-двойник',
            style: mui.Theme.of(context).textTheme.titleMedium,
          ),
          const mui.SizedBox(height: 8),
          twinAsync.when(
            loading: () =>
                const mui.Center(child: mui.CircularProgressIndicator()),
            error: (err, _) => mui.Text('Ошибка настроек двойника: $err'),
            data: (dto) {
              _syncOnce(dto);
              return mui.Column(
                crossAxisAlignment: mui.CrossAxisAlignment.stretch,
                children: [
                  mui.SwitchListTile(
                    contentPadding: mui.EdgeInsets.zero,
                    title: const mui.Text('Включить автоответ двойника'),
                    value: _twinEnabled,
                    onChanged: (val) => setState(() => _twinEnabled = val),
                  ),
                  const mui.SizedBox(height: 8),
                  mui.DropdownButtonFormField<TwinMode>(
                    initialValue: _twinMode,
                    decoration: const mui.InputDecoration(
                      labelText: 'Режим двойника',
                      border: mui.OutlineInputBorder(),
                    ),
                    items: TwinMode.values
                        .map(
                          (m) => mui.DropdownMenuItem(
                            value: m,
                            child: mui.Text(m.name),
                          ),
                        )
                        .toList(),
                    onChanged: (val) {
                      if (val != null) setState(() => _twinMode = val);
                    },
                  ),
                  const mui.SizedBox(height: 12),
                  mui.TextField(
                    controller: _delayController,
                    keyboardType: mui.TextInputType.number,
                    decoration: const mui.InputDecoration(
                      labelText: 'Задержка автоответа (сек)',
                      border: mui.OutlineInputBorder(),
                    ),
                  ),
                  const mui.SizedBox(height: 12),
                  mui.TextField(
                    controller: _personaController,
                    maxLines: 3,
                    decoration: const mui.InputDecoration(
                      labelText: 'Промпт / стиль поведения',
                      border: mui.OutlineInputBorder(),
                    ),
                  ),
                  const mui.SizedBox(height: 12),
                  mui.FilledButton(
                    onPressed: _saving ? null : _saveTwin,
                    child: const mui.Text('Сохранить настройки двойника'),
                  ),
                ],
              );
            },
          ),
          const mui.Divider(height: 32),
          mui.Text(
            'Устройство и сессия',
            style: mui.Theme.of(context).textTheme.titleMedium,
          ),
          const mui.SizedBox(height: 8),
          mui.Row(
            children: [
              mui.Expanded(
                child: mui.TextField(
                  controller: _tokenController,
                  decoration: const mui.InputDecoration(
                    hintText: 'Push token (опционально)',
                    border: mui.OutlineInputBorder(),
                  ),
                ),
              ),
              const mui.SizedBox(width: 8),
              mui.OutlinedButton(
                onPressed: _registerToken,
                child: const mui.Text('Регистрация'),
              ),
            ],
          ),
          const mui.SizedBox(height: 12),
          mui.OutlinedButton.icon(
            onPressed: _authenticateBiometric,
            icon: const mui.Icon(mui.Icons.fingerprint),
            label: mui.Text(
              _biometricUnlocked
                  ? 'Биометрия подтверждена (проверить снова)'
                  : _biometricAvailable
                      ? 'Проверить биометрию'
                      : 'Биометрия / защита сессии',
            ),
          ),
          const mui.SizedBox(height: 16),
          mui.OutlinedButton.icon(
            onPressed: () => ref.read(authControllerProvider.notifier).logout(),
            icon: const mui.Icon(mui.Icons.logout),
            label: const mui.Text('Выйти из аккаунта'),
          ),
        ],
      ),
    );
  }
}
