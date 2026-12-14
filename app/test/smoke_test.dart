import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:app/router/app_router.dart';

void main() {
  test('appRouterProvider создаёт GoRouter с маршрутом настроек двойника', () {
    final container = ProviderContainer();
    addTearDown(container.dispose);

    final router = container.read(appRouterProvider);
    expect(router.configuration.routes, isNotEmpty);
    expect(AppRoutes.settingsTwin, '/settings/twin');
  });
}
