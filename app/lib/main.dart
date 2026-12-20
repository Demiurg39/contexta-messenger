import 'dart:async';
import 'dart:io';

import 'package:dynamic_color/dynamic_color.dart';
import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import 'data/app_config.dart';
import 'router/app_router.dart';
import 'services/biometric_and_push_service.dart';
import 'services/secure_token_storage.dart';
import 'src/rust/frb_generated.dart';
import 'state/notifications_controller.dart';
import 'state/theme_notifier.dart';
import 'theme/app_theme.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();

  if (!AppConfig.useMock) {
    await _initBackend();
  }

  runApp(
    const ProviderScope(
      child: ContextaApp(),
    ),
  );
}

Future<void> _initBackend() async {
  await RustLib.init();
  final resolvedDbPath = _resolveDbPath(AppConfig.dbPath);
  final savedToken = await SecureTokenStorage().readAccessToken();
  // ignore: invalid_use_of_internal_member
  await RustLib.instance.api.crateApiClientInitClient(
    serverUrl: AppConfig.serverUrl,
    dbPath: resolvedDbPath,
    authToken: savedToken,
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

class ContextaApp extends ConsumerStatefulWidget {
  const ContextaApp({super.key});

  @override
  ConsumerState<ContextaApp> createState() => _ContextaAppState();
}

class _ContextaAppState extends ConsumerState<ContextaApp>
    with WidgetsBindingObserver {
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    unawaited(
      ref.read(pushNotificationsServiceProvider).ensureLocalNotificationsReady(),
    );
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    ref
        .read(appResumedProvider.notifier)
        .setResumed(state == AppLifecycleState.resumed);
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final router = ref.watch(appRouterProvider);
    final themeState = ref.watch(themeNotifierProvider);
    final themeCache = ref.read(themeDataCacheProvider);
    ref.watch(localNotificationsBridgeProvider);

    ref.listen<AsyncValue<String>>(_pushDeepLinkStreamProvider, (_, next) {
      next.whenData((chatId) {
        final cleaned = chatId.trim();
        if (cleaned.isNotEmpty) {
          router.go(AppRoutes.chatDetailPath(cleaned));
        }
      });
    });

    return DynamicColorBuilder(
      builder: (ColorScheme? lightDynamic, ColorScheme? darkDynamic) {
        final variant = themeState.variant;
        final dynamicScheme = themeState.useDynamicColor
            ? (variant == AppThemeVariant.light ? lightDynamic : darkDynamic)
            : null;

        final themeData = themeCache.resolveTheme(
          variant: variant,
          dynamicScheme: dynamicScheme,
        );

        return MaterialApp.router(
          title: 'Contexta',
          debugShowCheckedModeBanner: false,
          theme: themeData,
          darkTheme: themeData,
          themeMode: themeState.themeMode,
          routerConfig: router,
        );
      },
    );
  }
}
