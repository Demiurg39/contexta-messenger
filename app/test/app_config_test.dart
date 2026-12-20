import 'package:app/data/app_config.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  group('AppConfig.resolveServerUrl', () {
    test('prefers API_BASE_URL over SERVER_URL and default', () {
      expect(
        AppConfig.resolveServerUrl(
          apiBaseUrl: 'https://contexta.example.ts.net',
          serverUrl: 'http://127.0.0.1:8080',
        ),
        'https://contexta.example.ts.net',
      );
    });

    test('falls back to SERVER_URL when API_BASE_URL is empty', () {
      expect(
        AppConfig.resolveServerUrl(
          apiBaseUrl: '   ',
          serverUrl: 'https://legacy.example.ts.net',
        ),
        'https://legacy.example.ts.net',
      );
    });

    test('falls back to localhost default when both are empty', () {
      expect(
        AppConfig.resolveServerUrl(),
        AppConfig.defaultServerUrl,
      );
    });
  });
}
