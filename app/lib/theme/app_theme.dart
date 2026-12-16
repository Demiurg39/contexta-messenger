import 'package:material_ui/material_ui.dart';

import 'app_tokens.dart';
import 'messenger_theme_ext.dart';

enum AppThemeVariant {
  light,
  dark,
  amoled,
}

abstract final class AppTheme {
  static const Color defaultSeedColor = Color(0xFF3B5978);

  static ThemeData buildTheme({
    required AppThemeVariant variant,
    ColorScheme? dynamicScheme,
  }) {
    final brightness =
    variant == AppThemeVariant.light ? Brightness.light : Brightness.dark;

    final baseScheme = dynamicScheme ??
        ColorScheme.fromSeed(
          seedColor: defaultSeedColor,
          brightness: brightness,
        );

    final ColorScheme scheme;
    if (variant == AppThemeVariant.amoled) {
      scheme = baseScheme.copyWith(
        brightness: Brightness.dark,
        surface: Colors.black,
        surfaceContainerLowest: Colors.black,
        surfaceContainerLow: const Color(0xFF0A0D12),
        surfaceContainer: const Color(0xFF10141B),
        surfaceContainerHigh: const Color(0xFF161C24),
        surfaceContainerHighest: const Color(0xFF1D242E),
      );
    } else {
      scheme = baseScheme;
    }

    final isLight = variant == AppThemeVariant.light;
    final isAmoled = variant == AppThemeVariant.amoled;

    final MessengerThemeExtension ext = switch (variant) {
      AppThemeVariant.light => MessengerThemeExtension(
        outgoingBubble: scheme.primaryContainer,
        onOutgoingBubble: scheme.onPrimaryContainer,
        incomingBubble: scheme.surfaceContainerLow,
        onIncomingBubble: scheme.onSurface,
        navCapsuleBg: scheme.surfaceContainerHigh.withValues(alpha: 0.94),
        navCapsuleBorder: scheme.outlineVariant.withValues(alpha: 0.65),
        hairlineBorder: scheme.outlineVariant.withValues(alpha: 0.55),
        twinIndicator: scheme.primary,
        twinBadgeBg: scheme.secondaryContainer,
        twinBadgeFg: scheme.onSecondaryContainer,
        ghostText: scheme.onSurfaceVariant.withValues(alpha: 0.58),
        fraudBannerBg: const Color(0xFFFEF3C7),
        fraudBannerFg: const Color(0xFF451A03),
        fraudBannerBorder: const Color(0xFFF59E0B).withValues(alpha: 0.45),
      ),
      AppThemeVariant.dark => MessengerThemeExtension(
        outgoingBubble: scheme.primaryContainer,
        onOutgoingBubble: scheme.onPrimaryContainer,
        incomingBubble: scheme.surfaceContainerLow,
        onIncomingBubble: scheme.onSurface,
        navCapsuleBg: scheme.surfaceContainerHigh.withValues(alpha: 0.94),
        navCapsuleBorder: scheme.outlineVariant.withValues(alpha: 0.45),
        hairlineBorder: scheme.outlineVariant.withValues(alpha: 0.35),
        twinIndicator: scheme.primary,
        twinBadgeBg: scheme.secondaryContainer,
        twinBadgeFg: scheme.onSecondaryContainer,
        ghostText: scheme.onSurfaceVariant.withValues(alpha: 0.56),
        fraudBannerBg: const Color(0xFF3B2406),
        fraudBannerFg: const Color(0xFFFDE68A),
        fraudBannerBorder: const Color(0xFFD97706).withValues(alpha: 0.45),
      ),
      AppThemeVariant.amoled => MessengerThemeExtension(
        outgoingBubble: scheme.primaryContainer.withValues(alpha: 0.85),
        onOutgoingBubble: scheme.onPrimaryContainer,
        incomingBubble: const Color(0xFF10141B),
        onIncomingBubble: scheme.onSurface,
        navCapsuleBg: const Color(0xFF0E1218).withValues(alpha: 0.96),
        navCapsuleBorder: const Color(0xFF232B38),
        hairlineBorder: const Color(0xFF1E2530),
        twinIndicator: scheme.primary,
        twinBadgeBg: scheme.secondaryContainer.withValues(alpha: 0.85),
        twinBadgeFg: scheme.onSecondaryContainer,
        ghostText: scheme.onSurfaceVariant.withValues(alpha: 0.55),
        fraudBannerBg: const Color(0xFF2A1803),
        fraudBannerFg: const Color(0xFFFDE68A),
        fraudBannerBorder: const Color(0xFFB45309).withValues(alpha: 0.5),
      ),
    };

    final textTheme = _buildTextTheme(scheme);

    return ThemeData(
      useMaterial3: true,
      brightness: isLight ? Brightness.light : Brightness.dark,
      colorScheme: scheme,
      scaffoldBackgroundColor: isAmoled ? Colors.black : scheme.surface,
      textTheme: textTheme,
      extensions: <ThemeExtension<dynamic>>[ext],
      appBarTheme: AppBarTheme(
        backgroundColor: isAmoled ? Colors.black : scheme.surface,
        foregroundColor: scheme.onSurface,
        elevation: 0,
        scrolledUnderElevation: 0,
        surfaceTintColor: Colors.transparent,
        titleTextStyle: textTheme.titleMedium,
      ),
      cardTheme: CardThemeData(
        color: isAmoled ? const Color(0xFF0E1218) : scheme.surfaceContainerLow,
        elevation: 0,
        margin: EdgeInsets.zero,
        shape: RoundedRectangleBorder(
          borderRadius: AppRadii.cardRadius,
          side: BorderSide(color: ext.hairlineBorder),
        ),
      ),
      dividerTheme: DividerThemeData(
        color: ext.hairlineBorder,
        thickness: 1,
        space: 1,
      ),
      inputDecorationTheme: InputDecorationTheme(
        filled: true,
        fillColor:
        isAmoled ? const Color(0xFF10141B) : scheme.surfaceContainerLow,
        hintStyle: textTheme.bodyMedium?.copyWith(
          color: scheme.onSurfaceVariant.withValues(alpha: 0.7),
        ),
        contentPadding: const EdgeInsets.symmetric(
          horizontal: AppSpacing.md,
          vertical: AppSpacing.sm + 2,
        ),
        enabledBorder: OutlineInputBorder(
          borderRadius: AppRadii.composerRadius,
          borderSide: BorderSide(color: ext.hairlineBorder),
        ),
        focusedBorder: OutlineInputBorder(
          borderRadius: AppRadii.composerRadius,
          borderSide: BorderSide(color: scheme.primary, width: 1.5),
        ),
        errorBorder: OutlineInputBorder(
          borderRadius: AppRadii.composerRadius,
          borderSide: BorderSide(color: scheme.error),
        ),
        focusedErrorBorder: OutlineInputBorder(
          borderRadius: AppRadii.composerRadius,
          borderSide: BorderSide(color: scheme.error, width: 1.5),
        ),
      ),
    );
  }

  static TextTheme _buildTextTheme(ColorScheme scheme) {
    return TextTheme(
      headlineSmall: TextStyle(
        fontSize: 22,
        height: 28 / 22,
        fontWeight: FontWeight.w600,
        letterSpacing: -0.2,
        color: scheme.onSurface,
      ),
      titleMedium: TextStyle(
        fontSize: 16,
        height: 22 / 16,
        fontWeight: FontWeight.w600,
        letterSpacing: -0.1,
        color: scheme.onSurface,
      ),
      titleSmall: TextStyle(
        fontSize: 14,
        height: 20 / 14,
        fontWeight: FontWeight.w600,
        color: scheme.onSurface,
      ),
      bodyLarge: TextStyle(
        fontSize: 16,
        height: 22 / 16,
        fontWeight: FontWeight.w400,
        color: scheme.onSurface,
      ),
      bodyMedium: TextStyle(
        fontSize: 15,
        height: 21 / 15,
        fontWeight: FontWeight.w400,
        color: scheme.onSurface,
      ),
      bodySmall: TextStyle(
        fontSize: 13,
        height: 18 / 13,
        fontWeight: FontWeight.w400,
        color: scheme.onSurfaceVariant,
      ),
      labelLarge: TextStyle(
        fontSize: 13,
        height: 18 / 13,
        fontWeight: FontWeight.w600,
        letterSpacing: 0.1,
        color: scheme.onSurface,
      ),
      labelMedium: TextStyle(
        fontSize: 12,
        height: 16 / 12,
        fontWeight: FontWeight.w500,
        color: scheme.onSurfaceVariant,
      ),
      labelSmall: TextStyle(
        fontSize: 11,
        height: 14 / 11,
        fontWeight: FontWeight.w500,
        color: scheme.onSurfaceVariant,
      ),
    );
  }
}

abstract final class AppThemeCache {
  static final Map<String, ThemeData> _cache = <String, ThemeData>{};

  static ThemeData resolve({
    required AppThemeVariant variant,
    required bool useDynamicColor,
    ColorScheme? dynamicLight,
    ColorScheme? dynamicDark,
  }) {
    final chosenDynamic = useDynamicColor
        ? (variant == AppThemeVariant.light ? dynamicLight : dynamicDark)
        : null;

    final key = '${variant.name}_${chosenDynamic?.hashCode ?? 'seed'}';
    return _cache.putIfAbsent(
      key,
          () => AppTheme.buildTheme(
        variant: variant,
        dynamicScheme: chosenDynamic,
      ),
    );
  }

  static void clear() => _cache.clear();
}