import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../services/platform_services.dart';
import '../src/rust/third_party/contexta_common/models.dart';
import '../state/theme_notifier.dart';
import '../state/twin_memory_controller.dart';

class SettingsScreen extends ConsumerStatefulWidget {
  const SettingsScreen({super.key});

  @override
  ConsumerState<SettingsScreen> createState() => _SettingsScreenState();
}

class _SettingsScreenState extends ConsumerState<SettingsScreen> {
  final _personaController = TextEditingController();
  final _delayController = TextEditingController(text: '15');
  final _tokenController = TextEditingController();

  bool _initializedFromDto = false;
  bool _twinEnabled = false;
  TwinMode _twinMode = TwinMode.values.first;
  bool _saving = false;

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
        ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(content: Text('Настройки двойника сохранены')),
        );
      }
    } finally {
      if (mounted) setState(() => _saving = false);
    }
  }

  Future<void> _registerToken() async {
    final token = _tokenController.text.trim();
    if (token.isEmpty) return;
    await ref.read(platformServicesProvider).registerPushToken(token);
    if (mounted) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(content: Text('Токен устройства зарегистрирован')),
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    final themeMode = ref.watch(themeNotifierProvider);
    final twinAsync = ref.watch(twinSettingsProvider);

    return Scaffold(
      appBar: AppBar(title: const Text('Настройки и ИИ-двойник')),
      body: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          Text('Тема оформления', style: Theme.of(context).textTheme.titleMedium),
          const SizedBox(height: 8),
          SegmentedButton<ThemeMode>(
            segments: const [
              ButtonSegment(
                value: ThemeMode.system,
                label: Text('Система'),
                icon: Icon(Icons.brightness_auto),
              ),
              ButtonSegment(
                value: ThemeMode.light,
                label: Text('Светлая'),
                icon: Icon(Icons.light_mode),
              ),
              ButtonSegment(
                value: ThemeMode.dark,
                label: Text('Тёмная'),
                icon: Icon(Icons.dark_mode),
              ),
            ],
            selected: {themeMode},
            onSelectionChanged: (selection) {
              ref.read(themeNotifierProvider.notifier).setThemeMode(selection.first);
            },
          ),
          const Divider(height: 32),
          Text('ИИ-двойник', style: Theme.of(context).textTheme.titleMedium),
          const SizedBox(height: 8),
          twinAsync.when(
            loading: () => const Center(child: CircularProgressIndicator()),
            error: (err, _) => Text('Ошибка настроек двойника: $err'),
            data: (dto) {
              _syncOnce(dto);
              return Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  SwitchListTile(
                    contentPadding: EdgeInsets.zero,
                    title: const Text('Включить автоответ двойника'),
                    value: _twinEnabled,
                    onChanged: (val) => setState(() => _twinEnabled = val),
                  ),
                  const SizedBox(height: 8),
                  DropdownButtonFormField<TwinMode>(
                    initialValue: _twinMode,
                    decoration: const InputDecoration(
                      labelText: 'Режим двойника',
                      border: OutlineInputBorder(),
                    ),
                    items: TwinMode.values
                        .map(
                          (m) => DropdownMenuItem(
                            value: m,
                            child: Text(m.name),
                          ),
                        )
                        .toList(),
                    onChanged: (val) {
                      if (val != null) setState(() => _twinMode = val);
                    },
                  ),
                  const SizedBox(height: 12),
                  TextField(
                    controller: _delayController,
                    keyboardType: TextInputType.number,
                    decoration: const InputDecoration(
                      labelText: 'Задержка автоответа (сек)',
                      border: OutlineInputBorder(),
                    ),
                  ),
                  const SizedBox(height: 12),
                  TextField(
                    controller: _personaController,
                    maxLines: 3,
                    decoration: const InputDecoration(
                      labelText: 'Промпт / стиль поведения',
                      border: OutlineInputBorder(),
                    ),
                  ),
                  const SizedBox(height: 12),
                  FilledButton(
                    onPressed: _saving ? null : _saveTwin,
                    child: const Text('Сохранить настройки двойника'),
                  ),
                ],
              );
            },
          ),
          const Divider(height: 32),
          Text('Устройство', style: Theme.of(context).textTheme.titleMedium),
          const SizedBox(height: 8),
          Row(
            children: [
              Expanded(
                child: TextField(
                  controller: _tokenController,
                  decoration: const InputDecoration(
                    hintText: 'Push token (опционально)',
                    border: OutlineInputBorder(),
                  ),
                ),
              ),
              const SizedBox(width: 8),
              OutlinedButton(
                onPressed: _registerToken,
                child: const Text('Регистрация'),
              ),
            ],
          ),
        ],
      ),
    );
  }
}
