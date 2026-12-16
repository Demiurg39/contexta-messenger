import 'package:material_ui/material_ui.dart';

enum ChatThemeId {
  neutralDefault,
  cobalt,
  sage,
  lavender,
  terracotta,
  graphite,
}

@immutable
class ChatThemeColors {
  const ChatThemeColors({
    required this.outgoingBubble,
    required this.onOutgoingBubble,
    required this.accent,
    required this.onAccent,
    required this.subtleTint,
  });

  final Color outgoingBubble;
  final Color onOutgoingBubble;
  final Color accent;
  final Color onAccent;
  final Color subtleTint;
}

@immutable
class ChatThemePreset {
  const ChatThemePreset({
    required this.id,
    required this.name,
    required this.swatchColor,
    required this.light,
    required this.dark,
  });

  final ChatThemeId id;
  final String name;
  final Color swatchColor;
  final ChatThemeColors light;
  final ChatThemeColors dark;

  ChatThemeColors resolve(Brightness brightness) =>
      brightness == Brightness.dark ? dark : light;
}

abstract final class ChatThemes {
  static const List<ChatThemePreset> all = [
    ChatThemePreset(
      id: ChatThemeId.neutralDefault,
      name: 'По умолчанию',
      swatchColor: Color(0xFF475569),
      light: ChatThemeColors(
        outgoingBubble: Color(0xFFE8EEF5),
        onOutgoingBubble: Color(0xFF131C26),
        accent: Color(0xFF3B5978),
        onAccent: Color(0xFFFFFFFF),
        subtleTint: Color(0xFFF8FAFC),
      ),
      dark: ChatThemeColors(
        outgoingBubble: Color(0xFF1F2B38),
        onOutgoingBubble: Color(0xFFE6EEF7),
        accent: Color(0xFF8FB3D9),
        onAccent: Color(0xFF0D1B2A),
        subtleTint: Color(0xFF0B0F14),
      ),
    ),
    ChatThemePreset(
      id: ChatThemeId.cobalt,
      name: 'Кобальт',
      swatchColor: Color(0xFF3B63D1),
      light: ChatThemeColors(
        outgoingBubble: Color(0xFFE2E9FF),
        onOutgoingBubble: Color(0xFF101B3D),
        accent: Color(0xFF3B63D1),
        onAccent: Color(0xFFFFFFFF),
        subtleTint: Color(0xFFF6F8FF),
      ),
      dark: ChatThemeColors(
        outgoingBubble: Color(0xFF1E2B52),
        onOutgoingBubble: Color(0xFFE3EAFF),
        accent: Color(0xFF8AA6FF),
        onAccent: Color(0xFF0B173D),
        subtleTint: Color(0xFF090D1A),
      ),
    ),
    ChatThemePreset(
      id: ChatThemeId.sage,
      name: 'Шалфей',
      swatchColor: Color(0xFF2E7D6B),
      light: ChatThemeColors(
        outgoingBubble: Color(0xFFDDF1EC),
        onOutgoingBubble: Color(0xFF0E2923),
        accent: Color(0xFF2E7D6B),
        onAccent: Color(0xFFFFFFFF),
        subtleTint: Color(0xFFF5FBF9),
      ),
      dark: ChatThemeColors(
        outgoingBubble: Color(0xFF18362F),
        onOutgoingBubble: Color(0xFFDCF2EC),
        accent: Color(0xFF7FD1BE),
        onAccent: Color(0xFF07211B),
        subtleTint: Color(0xFF081210),
      ),
    ),
    ChatThemePreset(
      id: ChatThemeId.lavender,
      name: 'Лаванда',
      swatchColor: Color(0xFF6D5BD0),
      light: ChatThemeColors(
        outgoingBubble: Color(0xFFEAE6FF),
        onOutgoingBubble: Color(0xFF1D1542),
        accent: Color(0xFF6D5BD0),
        onAccent: Color(0xFFFFFFFF),
        subtleTint: Color(0xFFF9F7FF),
      ),
      dark: ChatThemeColors(
        outgoingBubble: Color(0xFF2B2252),
        onOutgoingBubble: Color(0xFFEAE5FF),
        accent: Color(0xFFB5A8FF),
        onAccent: Color(0xFF180F42),
        subtleTint: Color(0xFF0D0A1A),
      ),
    ),
    ChatThemePreset(
      id: ChatThemeId.terracotta,
      name: 'Терракота',
      swatchColor: Color(0xFFC2593F),
      light: ChatThemeColors(
        outgoingBubble: Color(0xFFFCE6E0),
        onOutgoingBubble: Color(0xFF38150D),
        accent: Color(0xFFC2593F),
        onAccent: Color(0xFFFFFFFF),
        subtleTint: Color(0xFFFFF8F6),
      ),
      dark: ChatThemeColors(
        outgoingBubble: Color(0xFF422119),
        onOutgoingBubble: Color(0xFFFCE5DF),
        accent: Color(0xFFF49D87),
        onAccent: Color(0xFF331109),
        subtleTint: Color(0xFF140B09),
      ),
    ),
    ChatThemePreset(
      id: ChatThemeId.graphite,
      name: 'Графит',
      swatchColor: Color(0xFF52525B),
      light: ChatThemeColors(
        outgoingBubble: Color(0xFFEAEAEE),
        onOutgoingBubble: Color(0xFF18181B),
        accent: Color(0xFF3F3F46),
        onAccent: Color(0xFFFFFFFF),
        subtleTint: Color(0xFFFAFAFB),
      ),
      dark: ChatThemeColors(
        outgoingBubble: Color(0xFF27272A),
        onOutgoingBubble: Color(0xFFF4F4F5),
        accent: Color(0xFFA1A1AA),
        onAccent: Color(0xFF121214),
        subtleTint: Color(0xFF09090B),
      ),
    ),
  ];

  static ChatThemePreset byId(ChatThemeId id) {
    return all.firstWhere(
          (p) => p.id == id,
      orElse: () => all.first,
    );
  }
}