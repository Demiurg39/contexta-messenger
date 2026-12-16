import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart' as mui;

import '../state/twin_memory_controller.dart';

class TwinSettingsScreen extends ConsumerWidget {
  const TwinSettingsScreen({super.key});

  @override
  mui.Widget build(mui.BuildContext context, WidgetRef ref) {
    final twinFraudState = ref.watch(twinAndFraudProvider);

    return mui.Scaffold(
      appBar: mui.AppBar(
        title: const mui.Text('Настройки двойника'),
        actions: [
          mui.IconButton(
            tooltip: 'Обновить',
            icon: const mui.Icon(mui.Icons.refresh),
            onPressed: () => ref.invalidate(twinAndFraudProvider),
          ),
        ],
      ),
      body: mui.ListView(
        padding: const mui.EdgeInsets.all(16),
        children: [
          mui.Card(
            child: mui.ListTile(
              leading: const mui.Icon(mui.Icons.smart_toy_outlined),
              title: const mui.Text('Состояние двойника и антифрода'),
              subtitle: mui.Text(twinFraudState.toString()),
            ),
          ),
          const mui.SizedBox(height: 16),
          mui.FilledButton.tonal(
            onPressed: () {
              ref.invalidate(twinAndFraudProvider);
              mui.ScaffoldMessenger.of(context).showSnackBar(
                const mui.SnackBar(
                  content: mui.Text('Состояние двойника обновлено'),
                ),
              );
            },
            child: const mui.Text('Синхронизировать настройки'),
          ),
        ],
      ),
    );
  }
}
