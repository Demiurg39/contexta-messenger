import 'package:material_ui/material_ui.dart';

@immutable
class ThreadColorSpec {
  const ThreadColorSpec({
    required this.index,
    required this.label,
    required this.color,
    required this.softContainer,
    required this.onSoftContainer,
  });

  final int index;
  final String label;
  final Color color;
  final Color softContainer;
  final Color onSoftContainer;
}

@immutable
class ThreadPalette {
  const ThreadPalette._();

  static const int count = 8;

  static const List<Color> _lightColors = [
    Color(0xFF1E6F68), // 0: глубокий бирюзово-изумрудный
    Color(0xFF3A5A98), // 1: спокойный кобальт
    Color(0xFF8C4A6E), // 2: приглушённый ягодно-сливовый
    Color(0xFF9A5B2A), // 3: тёплая охра / медь
    Color(0xFF4B6B3E), // 4: оливково-шалфейный
    Color(0xFF634E8C), // 5: мягкий фиолетово-сливовый
    Color(0xFF2B6CB0), // 6: чистый синий
    Color(0xFFB0413E), // 7: терракотово-красный
  ];

  static const List<Color> _darkColors = [
    Color(0xFF64C7BC), // 0
    Color(0xFF88A9E8), // 1
    Color(0xFFD88CB4), // 2
    Color(0xFFE5A46B), // 3
    Color(0xFF9AC286), // 4
    Color(0xFFB49CE6), // 5
    Color(0xFF77B5F5), // 6
    Color(0xFFE88683), // 7
  ];

  static List<ThreadColorSpec> specs({required bool isDark}) {
    final base = isDark ? _darkColors : _lightColors;
    const names = [
      'Ветка 1',
      'Ветка 2',
      'Ветка 3',
      'Ветка 4',
      'Ветка 5',
      'Ветка 6',
      'Ветка 7',
      'Ветка 8',
    ];

    return List<ThreadColorSpec>.generate(count, (i) {
      final c = base[i];
      return ThreadColorSpec(
        index: i,
        label: names[i],
        color: c,
        softContainer: c.withValues(alpha: isDark ? 0.16 : 0.12),
        onSoftContainer: isDark ? c : c.withValues(alpha: 0.92),
      );
    });
  }

  static ThreadColorSpec specAt(int colorIdx, {required bool isDark}) {
    final list = specs(isDark: isDark);
    final safeIdx = ((colorIdx % count) + count) % count;
    return list[safeIdx];
  }
}