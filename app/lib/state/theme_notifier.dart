import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:shared_preferences/shared_preferences.dart';

import '../theme/app_theme.dart';

const _kThemeVariantKey = 'theme_variant';
const _kThemeModeKey = 'theme_mode';
const _kShowUsernameKey = 'show_username_in_header';
const _kUseDynamicColorKey = 'use_dynamic_color';

class AppThemeState {
  const AppThemeState({
    this.variant = AppThemeVariant.light,
    this.showUsernameInHeader = true,
    this.useDynamicColor = false,
  });

  final AppThemeVariant variant;
  final bool showUsernameInHeader;
  final bool useDynamicColor;

  ThemeMode get themeMode =>
      variant == AppThemeVariant.light ? ThemeMode.light : ThemeMode.dark;

  AppThemeState copyWith({
    AppThemeVariant? variant,
    bool? showUsernameInHeader,
    bool? useDynamicColor,
  }) {
    return AppThemeState(
      variant: variant ?? this.variant,
      showUsernameInHeader: showUsernameInHeader ?? this.showUsernameInHeader,
      useDynamicColor: useDynamicColor ?? this.useDynamicColor,
    );
  }
}

class ThemeDataCache {
  final Map<AppThemeVariant, ThemeData> _cache = <AppThemeVariant, ThemeData>{};
  final Map<AppThemeVariant, ColorScheme?> _lastDynamic =
      <AppThemeVariant, ColorScheme?>{};

  ThemeData resolveTheme({
    required AppThemeVariant variant,
    ColorScheme? dynamicScheme,
  }) {
    final cached = _cache[variant];
    if (cached == null || _lastDynamic[variant] != dynamicScheme) {
      _lastDynamic[variant] = dynamicScheme;
      _cache[variant] = AppTheme.buildTheme(
        variant: variant,
        dynamicScheme: dynamicScheme,
      );
    }
    return _cache[variant]!;
  }

  void clear() {
    _cache.clear();
    _lastDynamic.clear();
  }
}

class ThemeNotifier extends Notifier<AppThemeState> {
  @override
  AppThemeState build() {
    Future.microtask(_loadSavedPreferences);
    return const AppThemeState();
  }

  Future<void> _loadSavedPreferences() async {
    final prefs = await SharedPreferences.getInstance();
    final savedVariant =
        prefs.getString(_kThemeVariantKey) ?? prefs.getString(_kThemeModeKey);
    final showUsername = prefs.getBool(_kShowUsernameKey) ?? true;
    final useDynamic = prefs.getBool(_kUseDynamicColorKey) ?? false;

    final variant = switch (savedVariant) {
      'dark' => AppThemeVariant.dark,
      'amoled' => AppThemeVariant.amoled,
      _ => AppThemeVariant.light,
    };

    state = state.copyWith(
      variant: variant,
      showUsernameInHeader: showUsername,
      useDynamicColor: useDynamic,
    );
  }

  Future<void> setThemeVariant(AppThemeVariant variant) async {
    state = state.copyWith(variant: variant);
    final prefs = await SharedPreferences.getInstance();
    await prefs.setString(_kThemeVariantKey, variant.name);
  }

  Future<void> setThemeMode(ThemeMode mode) async {
    final variant =
        mode == ThemeMode.dark ? AppThemeVariant.dark : AppThemeVariant.light;
    await setThemeVariant(variant);
  }

  Future<void> setShowUsernameInHeader(bool value) async {
    state = state.copyWith(showUsernameInHeader: value);
    final prefs = await SharedPreferences.getInstance();
    await prefs.setBool(_kShowUsernameKey, value);
  }

  Future<void> setUseDynamicColor(bool value) async {
    state = state.copyWith(useDynamicColor: value);
    final prefs = await SharedPreferences.getInstance();
    await prefs.setBool(_kUseDynamicColorKey, value);
  }
}

final themeNotifierProvider =
    NotifierProvider<ThemeNotifier, AppThemeState>(ThemeNotifier.new);

final themeModeProvider = Provider<ThemeMode>((ref) {
  return ref.watch(themeNotifierProvider).themeMode;
});

final themeDataCacheProvider = Provider<ThemeDataCache>((ref) {
  return ThemeDataCache();
});
