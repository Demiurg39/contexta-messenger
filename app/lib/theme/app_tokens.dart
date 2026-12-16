import 'package:material_ui/material_ui.dart';

@immutable
class AppSpacing {
  const AppSpacing._();

  static const double xxs = 4;
  static const double xs = 8;
  static const double sm = 12;
  static const double md = 16;
  static const double lg = 20;
  static const double xl = 24;
  static const double xxl = 32;

  static const double desktopSplitBreakpoint = 840;
  static const double desktopChatListWidth = 360;
  static const double minTouchTarget = 48;
}

@immutable
class AppRadii {
  const AppRadii._();

  static const double chip = 10;
  static const double card = 16;
  static const double bubble = 18;
  static const double bubbleTail = 6;
  static const double composer = 24;
  static const double squircle = 20;
  static const double capsule = 999;

  static final BorderRadius cardRadius = BorderRadius.circular(card);
  static final BorderRadius chipRadius = BorderRadius.circular(chip);
  static final BorderRadius composerRadius = BorderRadius.circular(composer);
  static final BorderRadius squircleRadius = BorderRadius.circular(squircle);
  static final BorderRadius capsuleRadius = BorderRadius.circular(capsule);
}

@immutable
class AppDurations {
  const AppDurations._();

  static const Duration fast = Duration(milliseconds: 140);
  static const Duration standard = Duration(milliseconds: 220);
  static const Duration themeSwitch = Duration(milliseconds: 260);
  static const Duration typingPulse = Duration(milliseconds: 900);
}

@immutable
class AppTypography {
  const AppTypography._();

  static TextTheme buildTextTheme(Color primary, Color secondary) {
    return TextTheme(
      headlineSmall: TextStyle(
        fontSize: 22,
        height: 1.25,
        fontWeight: FontWeight.w600,
        letterSpacing: -0.3,
        color: primary,
      ),
      titleMedium: TextStyle(
        fontSize: 16,
        height: 1.35,
        fontWeight: FontWeight.w600,
        letterSpacing: -0.15,
        color: primary,
      ),
      titleSmall: TextStyle(
        fontSize: 14,
        height: 1.3,
        fontWeight: FontWeight.w600,
        color: primary,
      ),
      bodyLarge: TextStyle(
        fontSize: 16,
        height: 1.42,
        fontWeight: FontWeight.w400,
        color: primary,
      ),
      bodyMedium: TextStyle(
        fontSize: 14.5,
        height: 1.38,
        fontWeight: FontWeight.w400,
        color: primary,
      ),
      bodySmall: TextStyle(
        fontSize: 12.5,
        height: 1.35,
        fontWeight: FontWeight.w400,
        color: secondary,
      ),
      labelLarge: TextStyle(
        fontSize: 14,
        height: 1.2,
        fontWeight: FontWeight.w600,
        letterSpacing: 0.1,
        color: primary,
      ),
      labelMedium: TextStyle(
        fontSize: 12,
        height: 1.25,
        fontWeight: FontWeight.w500,
        color: secondary,
      ),
      labelSmall: TextStyle(
        fontSize: 11,
        height: 1.2,
        fontWeight: FontWeight.w500,
        color: secondary,
      ),
    );
  }
}