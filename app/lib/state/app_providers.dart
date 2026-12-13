import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../data/app_config.dart';
import '../data/mock_rust_lib_api.dart';
import '../data/rust_lib_repositories.dart';
import '../domain/repositories.dart';
import '../src/rust/frb_generated.dart';

final rustLibApiProvider = Provider<RustLibApi>((ref) {
  if (AppConfig.useMock) {
    return MockRustLibApi();
  }
  // ignore: invalid_use_of_internal_member
  return RustLib.instance.api;
});

final rustLibRepositoriesProvider = Provider<RustLibRepositories>((ref) {
  final api = ref.watch(rustLibApiProvider);
  return RustLibRepositories(api);
});

final authRepositoryProvider = Provider<AuthRepository>(
  (ref) => ref.watch(rustLibRepositoriesProvider),
);

final chatRepositoryProvider = Provider<ChatRepository>(
  (ref) => ref.watch(rustLibRepositoriesProvider),
);

final messageRepositoryProvider = Provider<MessageRepository>(
  (ref) => ref.watch(rustLibRepositoriesProvider),
);

final searchAndMemoryRepositoryProvider = Provider<SearchAndMemoryRepository>(
  (ref) => ref.watch(rustLibRepositoriesProvider),
);

final twinAndEventsRepositoryProvider = Provider<TwinAndEventsRepository>(
  (ref) => ref.watch(rustLibRepositoriesProvider),
);
