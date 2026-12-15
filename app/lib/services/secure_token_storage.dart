import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';

class SecureTokenStorage {
  SecureTokenStorage({FlutterSecureStorage? storage})
      : _storage = storage ?? const FlutterSecureStorage();

  static const String _accessTokenKey = 'contexta_access_token';

  final FlutterSecureStorage _storage;
  String? _memoryFallbackToken;

  Future<String?> readAccessToken() async {
    try {
      final value = await _storage.read(key: _accessTokenKey);
      if (value != null && value.isNotEmpty) {
        _memoryFallbackToken = value;
        return value;
      }
      return _memoryFallbackToken;
    } catch (_) {
      return _memoryFallbackToken;
    }
  }

  Future<void> writeAccessToken(String? token) async {
    final cleaned = token?.trim();
    if (cleaned == null || cleaned.isEmpty) {
      await clearAccessToken();
      return;
    }
    _memoryFallbackToken = cleaned;
    try {
      await _storage.write(key: _accessTokenKey, value: cleaned);
    } catch (e) {
      debugPrint('SecureTokenStorage write fallback: $e');
    }
  }

  Future<void> clearAccessToken() async {
    _memoryFallbackToken = null;
    try {
      await _storage.delete(key: _accessTokenKey);
    } catch (_) {}
  }
}

final secureTokenStorageProvider = Provider<SecureTokenStorage>((ref) {
  return SecureTokenStorage();
});
