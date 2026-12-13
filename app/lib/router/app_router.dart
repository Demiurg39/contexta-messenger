import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:uuid/uuid.dart';

import '../ui/chat_detail_screen.dart';
import '../ui/chats_screen.dart';
import '../ui/search_screen.dart';
import '../ui/settings_screen.dart';

class AppRoutes {
  static const String auth = '/auth';
  static const String chats = '/chats';
  static const String chat = '/chats/:chatId';
  static const String search = '/search';
  static const String settings = '/settings';
}

final appRouterProvider = Provider<GoRouter>((ref) {
  return GoRouter(
    initialLocation: AppRoutes.chats,
    routes: [
      GoRoute(
        path: AppRoutes.auth,
        builder: (context, state) => const _PlaceholderScreen(title: 'Auth'),
      ),
      GoRoute(
        path: AppRoutes.chats,
        builder: (context, state) => const ChatsScreen(),
      ),
      GoRoute(
        path: AppRoutes.chat,
        builder: (context, state) {
          final rawId = state.pathParameters['chatId'] ?? '';
          return ChatDetailScreen(chatId: UuidValue.fromString(rawId));
        },
      ),
      GoRoute(
        path: AppRoutes.search,
        builder: (context, state) => const SearchScreen(),
      ),
      GoRoute(
        path: AppRoutes.settings,
        builder: (context, state) => const SettingsScreen(),
      ),
    ],
  );
});

class _PlaceholderScreen extends StatelessWidget {
  const _PlaceholderScreen({required this.title});

  final String title;

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: Text(title)),
      body: Center(child: Text(title)),
    );
  }
}
