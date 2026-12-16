import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:uuid/uuid.dart';

import '../state/auth_controller.dart';
import '../ui/auth_screens.dart';
import '../ui/chat_detail_screen.dart';
import '../ui/chat_info_screen.dart';
import '../ui/chats_screen.dart';
import '../ui/profile_contacts_screens.dart';
import '../ui/search_screen.dart';
import '../ui/settings_screen.dart';
import '../ui/twin_settings_screen.dart';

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
        builder: (context, state) => const AuthPhoneScreen(),
      ),
      GoRoute(
        path: AppRoutes.authOtp,
        builder: (context, state) => const AuthOtpScreen(),
      ),
      GoRoute(
        path: AppRoutes.authProfileSetup,
        builder: (context, state) => const AuthProfileSetupScreen(),
      ),
      GoRoute(
        path: AppRoutes.chats,
        builder: (context, state) => const ChatsScreen(),
      ),
      GoRoute(
        path: AppRoutes.chatDetail,
        builder: (context, state) {
          final rawId = state.pathParameters['id'] ?? '';
          return ChatDetailScreen(chatId: UuidValue.fromString(rawId));
        },
      ),
      GoRoute(
        path: AppRoutes.chatInfo,
        builder: (context, state) {
          final rawId = state.pathParameters['id'] ?? '';
          return ChatInfoScreen(chatId: UuidValue.fromString(rawId));
        },
      ),
      GoRoute(
        path: AppRoutes.contacts,
        builder: (context, state) => const ContactsScreen(),
      ),
      GoRoute(
        path: AppRoutes.settings,
        builder: (context, state) => const SettingsScreen(),
      ),
      GoRoute(
        path: AppRoutes.settingsTwin,
        builder: (context, state) => const TwinSettingsScreen(),
      ),
      GoRoute(
        path: AppRoutes.profile,
        builder: (context, state) => const ProfileScreen(),
      ),
      GoRoute(
        path: AppRoutes.search,
        builder: (context, state) => const SearchScreen(),
      ),
    ],
  );
});
