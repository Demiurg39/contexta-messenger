class AppConfig {
  static const bool useMock = bool.fromEnvironment(
    'USE_MOCK',
    defaultValue: true,
  );

  static const String defaultServerUrl = 'http://127.0.0.1:8080';

  static const String _apiBaseUrl = String.fromEnvironment('API_BASE_URL');
  static const String _legacyServerUrl = String.fromEnvironment('SERVER_URL');

  static const String serverUrl = _apiBaseUrl != ''
      ? _apiBaseUrl
      : (_legacyServerUrl != '' ? _legacyServerUrl : defaultServerUrl);

  static const String dbPath = String.fromEnvironment(
    'DB_PATH',
    defaultValue: 'contexta_client.sqlite',
  );

  static String resolveServerUrl({
    String apiBaseUrl = '',
    String serverUrl = '',
  }) {
    final primary = apiBaseUrl.trim();
    if (primary.isNotEmpty) return primary;
    final legacy = serverUrl.trim();
    if (legacy.isNotEmpty) return legacy;
    return defaultServerUrl;
  }
}
