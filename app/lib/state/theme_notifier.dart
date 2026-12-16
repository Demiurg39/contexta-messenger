import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:shared_preferences/shared_preferences.dart';

const _kThemeModeKey = 'theme_mode';
const _kShowUsernameKey = 'show_username_in_header';
const _kUseDynamicColorKey = 'use_dynamic_color';

class AppThemeState {
  const AppThemeState({
    this.themeMode = ThemeMode.system,
    this.showUsernameInHeader = false,
    this.useDynamicColor = true,
  });

  final ThemeMode themeMode;
  final bool showUsernameInHeader;
  final bool useDynamicColor;

  AppThemeState copyWith({
    ThemeMode? themeMode,
    bool? showUsernameInHeader,
    bool? useDynamicColor,
  }) {
    return AppThemeState(
      themeMode: themeMode ?? this.themeMode,
      showUsernameInHeader: showUsernameInHeader ?? this.showUsernameInHeader,
      useDynamicColor: useDynamicColor ?? this.useDynamicColor,
    );
  }
}

class ThemeDataCache {
  ThemeData? _lightCache;
  ThemeData? _darkCache;
  ColorScheme? _lastLightDynamic;
  ColorScheme? _lastDarkDynamic;

  ThemeData lightTheme({ColorScheme? dynamicLight}) {
    if (_lightCache == null || _lastLightDynamic != dynamicLight) {
      _lastLightDynamic = dynamicLight;
      final scheme = dynamicLight ??
          ColorScheme.fromSeed(
            seedColor: Colors.indigo,
            brightness: Brightness.light,
          );
      _lightCache = ThemeData(
        useMaterial3: true,
        colorScheme: scheme,
      );
    }
    return _lightCache!;
  }

  ThemeData darkTheme({ColorScheme? dynamicDark}) {
    if (_darkCache == null || _lastDarkDynamic != dynamicDark) {
      _lastDarkDynamic = dynamicDark;
      final scheme = dynamicDark ??
          ColorScheme.fromSeed(
            seedColor: Colors.indigo,
            brightness: Brightness.dark,
          );
      _darkCache = ThemeData(
        useMaterial3: true,
        colorScheme: scheme,
      );
    }
    return _darkCache!;
  }

  void clear() {
    _lightCache = null;
    _darkCache = null;
    _lastLightDynamic = null;
    _lastDarkDynamic = null;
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
    final savedMode = prefs.getString(_kThemeModeKey);
    final showUsername = prefs.getBool(_kShowUsernameKey) ?? false;
    final useDynamic = prefs.getBool(_kUseDynamicColorKey) ?? true;

    final mode = switch (savedMode) {
      'light' => ThemeMode.light,
      'dark' => ThemeMode.dark,
      _ => ThemeMode.system,
    };

    state = state.copyWith(
      themeMode: mode,
      showUsernameInHeader: showUsername,
      useDynamicColor: useDynamic,
    );
  }

  Future<void> setThemeMode(ThemeMode mode) async {
    state = state.copyWith(themeMode: mode);
    final prefs = await SharedPreferences.getInstance();
    await prefs.setString(_kThemeModeKey, mode.name);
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