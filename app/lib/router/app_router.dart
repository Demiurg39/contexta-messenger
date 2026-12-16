import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:uuid/uuid.dart';

import '../models/ui_models.dart';
import '../screens/connected/connected_auth_screens.dart';
import '../screens/connected/connected_chat_profile_screen.dart';
import '../screens/connected/connected_chat_screen.dart';
import '../screens/connected/connected_home_screen.dart';
import '../screens/connected/connected_search_screen.dart';
import '../screens/connected/connected_twin_settings_screen.dart';
import '../state/auth_controller.dart';

class AppRoutes {
  static const String authPhone = '/auth/phone';
  static const String authOtp = '/auth/otp';
  static const String authProfileSetup = '/auth/profile-setup';

  static const String chats = '/chats';
  static const String chatDetail = '/chats/:id';
  static const String chatInfo = '/chats/:id/info';

  static const String contacts = '/contacts';
  static const String settings = '/settings';
  static const String settingsTwin = '/settings/twin';
  static const String profile = '/profile';
  static const String search = '/search';

  static String chatDetailPath(String id) => '/chats/$id';
  static String chatInfoPath(String id) => '/chats/$id/info';
}

final appRouterProvider = Provider<GoRouter>((ref) {
  final refreshNotifier = ref.watch(routerRefreshNotifierProvider);

  return GoRouter(
    initialLocation: AppRoutes.chats,
    refreshListenable: refreshNotifier,
    redirect: (BuildContext context, GoRouterState state) {
      final authState = ref.read(authControllerProvider);
      final location = state.matchedLocation;
      final isAuthRoute = location.startsWith('/auth');

      if (!authState.isAuthenticated && !isAuthRoute) {
        return AppRoutes.authPhone;
      }
      if (authState.isAuthenticated && isAuthRoute) {
        if (!authState.isProfileComplete &&
            location != AppRoutes.authProfileSetup) {
          return AppRoutes.authProfileSetup;
        }
        if (authState.isProfileComplete) {
          return AppRoutes.chats;
        }
      }
      return null;
    },
    routes: [
      GoRoute(
        path: AppRoutes.authPhone,
        builder: (context, state) => const ConnectedPhoneScreen(),
      ),
      GoRoute(
        path: AppRoutes.authOtp,
        builder: (context, state) => const ConnectedOtpScreen(),
      ),
      GoRoute(
        path: AppRoutes.authProfileSetup,
        builder: (context, state) => const ConnectedCreateProfileScreen(),
      ),
      GoRoute(
        path: AppRoutes.chats,
        builder: (context, state) =>
            const ConnectedHomeScreen(initialTab: MainNavTab.chats),
      ),
      GoRoute(
        path: AppRoutes.chatDetail,
        builder: (context, state) {
          final rawId = state.pathParameters['id'] ?? '';
          return ConnectedChatScreen(chatId: UuidValue.fromString(rawId));
        },
      ),
      GoRoute(
        path: AppRoutes.chatInfo,
        builder: (context, state) {
          final rawId = state.pathParameters['id'] ?? '';
          return ConnectedChatProfileScreen(
            chatId: UuidValue.fromString(rawId),
          );
        },
      ),
      GoRoute(
        path: AppRoutes.contacts,
        builder: (context, state) =>
            const ConnectedHomeScreen(initialTab: MainNavTab.contacts),
      ),
      GoRoute(
        path: AppRoutes.settings,
        builder: (context, state) =>
            const ConnectedHomeScreen(initialTab: MainNavTab.settings),
      ),
      GoRoute(
        path: AppRoutes.settingsTwin,
        builder: (context, state) => const ConnectedTwinSettingsScreen(),
      ),
      GoRoute(
        path: AppRoutes.profile,
        builder: (context, state) =>
            const ConnectedHomeScreen(initialTab: MainNavTab.profile),
      ),
      GoRoute(
        path: AppRoutes.search,
        builder: (context, state) {
          final rawChatId = state.uri.queryParameters['chatId'];
          final scopeTitle = state.uri.queryParameters['title'];
          return ConnectedSearchScreen(
            chatId: rawChatId != null && rawChatId.isNotEmpty
                ? UuidValue.fromString(rawChatId)
                : null,
            scopeLabel: scopeTitle,
          );
        },
      ),
    ],
  );
});
