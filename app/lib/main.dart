import 'dart:async' show unawaited;
import 'dart:io';

import 'package:dynamic_color/dynamic_color.dart';
import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:flutter/material.dart' as fm;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart' as mui;

import 'data/app_config.dart';
import 'router/app_router.dart';
import 'src/rust/frb_generated.dart';
import 'state/theme_notifier.dart';
import 'services/biometric_and_push_service.dart';

void main() {
  fm.WidgetsFlutterBinding.ensureInitialized();

  if (!AppConfig.useMock) {
    unawaited(_initBackend());
  }

  fm.runApp(
    const ProviderScope(
      child: ContextaApp(),
    ),
  );
}

Future<void> _initBackend() async {
  await RustLib.init();
  final resolvedDbPath = _resolveDbPath(AppConfig.dbPath);
  // ignore: invalid_use_of_internal_member
  await RustLib.instance.api.crateApiClientInitClient(
    serverUrl: AppConfig.serverUrl,
    dbPath: resolvedDbPath,
  );
}

String _resolveDbPath(String configuredPath) {
  if (kIsWeb) return configuredPath;
  final file = File(configuredPath);
  if (file.isAbsolute) return configuredPath;
  return '${Directory.systemTemp.path}${Platform.pathSeparator}$configuredPath';
}

final _pushDeepLinkStreamProvider = StreamProvider<String>((ref) {
  return ref.watch(pushNotificationsServiceProvider).chatDeepLinks;
});

class ContextaApp extends ConsumerWidget {
  const ContextaApp({super.key});

  mui.ThemeMode _mapThemeMode(fm.ThemeMode mode) {
    return switch (mode) {
      fm.ThemeMode.light => mui.ThemeMode.light,
      fm.ThemeMode.dark => mui.ThemeMode.dark,
      fm.ThemeMode.system => mui.ThemeMode.system,
    };
  }

  fm.ColorScheme? _toFlutterColorScheme(mui.ColorScheme? scheme) {
    if (scheme == null) return null;
    return fm.ColorScheme.fromSeed(
      seedColor: fm.Color(scheme.primary.toARGB32()),
      brightness: scheme.brightness == mui.Brightness.dark
          ? fm.Brightness.dark
          : fm.Brightness.light,
    );
  }

  mui.ColorScheme? _toMuiColorScheme(fm.ColorScheme? scheme) {
    if (scheme == null) return null;
    return mui.ColorScheme.fromSeed(
      seedColor: mui.Color(scheme.primary.toARGB32()),
      brightness: scheme.brightness == fm.Brightness.dark
          ? fm.Brightness.dark
          : fm.Brightness.light,
    );
  }

  @override
  fm.Widget build(fm.BuildContext context, WidgetRef ref) {
    final router = ref.watch(appRouterProvider);
    final themeState = ref.watch(themeNotifierProvider);
    final themeCache = ref.read(themeDataCacheProvider);

    ref.listen<AsyncValue<String>>(_pushDeepLinkStreamProvider, (_, next) {
      next.whenData((chatId) {
        final cleaned = chatId.trim();
        if (cleaned.isNotEmpty) {
          router.go(AppRoutes.chatDetailPath(cleaned));
        }
      });
    });

    return DynamicColorBuilder(
      builder: (mui.ColorScheme? lightDynamic, mui.ColorScheme? darkDynamic) {
        final effectiveLight = themeState.useDynamicColor
            ? _toFlutterColorScheme(lightDynamic)
            : null;
        final effectiveDark = themeState.useDynamicColor
            ? _toFlutterColorScheme(darkDynamic)
            : null;

        final lightFlutterTheme =
            themeCache.lightTheme(dynamicLight: effectiveLight);
        final darkFlutterTheme =
            themeCache.darkTheme(dynamicDark: effectiveDark);

        final muiLight = mui.ThemeData(
          useMaterial3: true,
          colorScheme: _toMuiColorScheme(lightFlutterTheme.colorScheme),
        );
        final muiDark = mui.ThemeData(
          useMaterial3: true,
          colorScheme: _toMuiColorScheme(darkFlutterTheme.colorScheme),
        );

        return mui.MaterialApp.router(
          title: 'Contexta Messenger',
          themeMode: _mapThemeMode(themeState.themeMode),
          theme: muiLight,
          darkTheme: muiDark,
          routerConfig: router,
        );
      },
    );
  }
}
