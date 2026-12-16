import 'package:material_ui/material_ui.dart';

@immutable
class MessengerThemeExtension extends ThemeExtension<MessengerThemeExtension> {
  const MessengerThemeExtension({
    required this.outgoingBubble,
    required this.onOutgoingBubble,
    required this.incomingBubble,
    required this.onIncomingBubble,
    required this.hairlineBorder,
    required this.ghostText,
    required this.twinBadgeBg,
    required this.twinBadgeFg,
    required this.twinIndicator,
    required this.fraudBannerBg,
    required this.fraudBannerFg,
    required this.fraudBannerBorder,
    required this.navCapsuleBg,
    required this.navCapsuleBorder,
  });

  final Color outgoingBubble;
  final Color onOutgoingBubble;
  final Color incomingBubble;
  final Color onIncomingBubble;
  final Color hairlineBorder;
  final Color ghostText;
  final Color twinBadgeBg;
  final Color twinBadgeFg;
  final Color twinIndicator;
  final Color fraudBannerBg;
  final Color fraudBannerFg;
  final Color fraudBannerBorder;
  final Color navCapsuleBg;
  final Color navCapsuleBorder;

  factory MessengerThemeExtension.light(ColorScheme scheme) {
    return MessengerThemeExtension(
      outgoingBubble: scheme.primaryContainer,
      onOutgoingBubble: scheme.onPrimaryContainer,
      incomingBubble: const Color(0xFFFFFFFF),
      onIncomingBubble: scheme.onSurface,
      hairlineBorder: const Color(0xFFE3DFD7),
      ghostText: scheme.onSurfaceVariant.withValues(alpha: 0.52),
      twinBadgeBg: scheme.secondaryContainer,
      twinBadgeFg: scheme.onSecondaryContainer,
      twinIndicator: scheme.primary,
      fraudBannerBg: scheme.errorContainer,
      fraudBannerFg: scheme.onErrorContainer,
      fraudBannerBorder: scheme.error.withValues(alpha: 0.28),
      navCapsuleBg: const Color(0xF2FBF9F5),
      navCapsuleBorder: const Color(0xFFE3DFD7),
    );
  }

  factory MessengerThemeExtension.dark(
      ColorScheme scheme, {
        required bool isAmoled,
      }) {
    final incoming = isAmoled ? const Color(0xFF141518) : const Color(0xFF1C1F26);
    final border = isAmoled ? const Color(0xFF262930) : const Color(0xFF2B303B);
    final navBg = isAmoled
        ? const Color(0xEB090A0C)
        : const Color(0xEB15181F);

    return MessengerThemeExtension(
      outgoingBubble: scheme.primaryContainer,
      onOutgoingBubble: scheme.onPrimaryContainer,
      incomingBubble: incoming,
      onIncomingBubble: scheme.onSurface,
      hairlineBorder: border,
      ghostText: scheme.onSurfaceVariant.withValues(alpha: 0.55),
      twinBadgeBg: scheme.secondaryContainer,
      twinBadgeFg: scheme.onSecondaryContainer,
      twinIndicator: scheme.primary,
      fraudBannerBg: scheme.errorContainer,
      fraudBannerFg: scheme.onErrorContainer,
      fraudBannerBorder: scheme.error.withValues(alpha: 0.36),
      navCapsuleBg: navBg,
      navCapsuleBorder: border,
    );
  }

  @override
  MessengerThemeExtension copyWith({
    Color? outgoingBubble,
    Color? onOutgoingBubble,
    Color? incomingBubble,
    Color? onIncomingBubble,
    Color? hairlineBorder,
    Color? ghostText,
    Color? twinBadgeBg,
    Color? twinBadgeFg,
    Color? twinIndicator,
    Color? fraudBannerBg,
    Color? fraudBannerFg,
    Color? fraudBannerBorder,
    Color? navCapsuleBg,
    Color? navCapsuleBorder,
  }) {
    return MessengerThemeExtension(
      outgoingBubble: outgoingBubble ?? this.outgoingBubble,
      onOutgoingBubble: onOutgoingBubble ?? this.onOutgoingBubble,
      incomingBubble: incomingBubble ?? this.incomingBubble,
      onIncomingBubble: onIncomingBubble ?? this.onIncomingBubble,
      hairlineBorder: hairlineBorder ?? this.hairlineBorder,
      ghostText: ghostText ?? this.ghostText,
      twinBadgeBg: twinBadgeBg ?? this.twinBadgeBg,
      twinBadgeFg: twinBadgeFg ?? this.twinBadgeFg,
      twinIndicator: twinIndicator ?? this.twinIndicator,
      fraudBannerBg: fraudBannerBg ?? this.fraudBannerBg,
      fraudBannerFg: fraudBannerFg ?? this.fraudBannerFg,
      fraudBannerBorder: fraudBannerBorder ?? this.fraudBannerBorder,
      navCapsuleBg: navCapsuleBg ?? this.navCapsuleBg,
      navCapsuleBorder: navCapsuleBorder ?? this.navCapsuleBorder,
    );
  }

  @override
  MessengerThemeExtension lerp(
      ThemeExtension<MessengerThemeExtension>? other,
      double t,
      ) {
    if (other is! MessengerThemeExtension) return this;
    return MessengerThemeExtension(
      outgoingBubble: Color.lerp(outgoingBubble, other.outgoingBubble, t)!,
      onOutgoingBubble:
      Color.lerp(onOutgoingBubble, other.onOutgoingBubble, t)!,
      incomingBubble: Color.lerp(incomingBubble, other.incomingBubble, t)!,
      onIncomingBubble:
      Color.lerp(onIncomingBubble, other.onIncomingBubble, t)!,
      hairlineBorder: Color.lerp(hairlineBorder, other.hairlineBorder, t)!,
      ghostText: Color.lerp(ghostText, other.ghostText, t)!,
      twinBadgeBg: Color.lerp(twinBadgeBg, other.twinBadgeBg, t)!,
      twinBadgeFg: Color.lerp(twinBadgeFg, other.twinBadgeFg, t)!,
      twinIndicator: Color.lerp(twinIndicator, other.twinIndicator, t)!,
      fraudBannerBg: Color.lerp(fraudBannerBg, other.fraudBannerBg, t)!,
      fraudBannerFg: Color.lerp(fraudBannerFg, other.fraudBannerFg, t)!,
      fraudBannerBorder:
      Color.lerp(fraudBannerBorder, other.fraudBannerBorder, t)!,
      navCapsuleBg: Color.lerp(navCapsuleBg, other.navCapsuleBg, t)!,
      navCapsuleBorder: Color.lerp(navCapsuleBorder, other.navCapsuleBorder, t)!,
    );
  }
}

extension MessengerThemeContextX on BuildContext {
  MessengerThemeExtension get messengerExt =>
      Theme.of(this).extension<MessengerThemeExtension>()!;
}