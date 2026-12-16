class AppConfig {
  static const bool useMock = bool.fromEnvironment(
    'USE_MOCK',
    defaultValue: true,
  );

  static const String serverUrl = String.fromEnvironment(
    'SERVER_URL',
    defaultValue: 'http://127.0.0.1:8080',
  );

  static const String dbPath = String.fromEnvironment(
    'DB_PATH',
    defaultValue: 'contexta_client.sqlite',
  );
}
