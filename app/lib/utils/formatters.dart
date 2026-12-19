import '../src/rust/api.dart';

/// Parses a user-entered birthday (`DD.MM.YYYY`, `YYYY.MM.DD`, or `YYYY-MM-DD`)
/// and normalizes it to canonical ISO `YYYY-MM-DD`. Returns `null` if invalid.
String? normalizeBirthdayToIso(String raw) {
  final trimmed = raw.trim();
  if (trimmed.isEmpty) return '';

  int? year;
  int? month;
  int? day;

  final isoMatch = RegExp(r'^(\d{4})[-.](\d{1,2})[-.](\d{1,2})$').firstMatch(trimmed);
  if (isoMatch != null) {
    year = int.tryParse(isoMatch.group(1)!);
    month = int.tryParse(isoMatch.group(2)!);
    day = int.tryParse(isoMatch.group(3)!);
  } else {
    final dmyMatch = RegExp(r'^(\d{1,2})[./-](\d{1,2})[./-](\d{4})$').firstMatch(trimmed);
    if (dmyMatch != null) {
      day = int.tryParse(dmyMatch.group(1)!);
      month = int.tryParse(dmyMatch.group(2)!);
      year = int.tryParse(dmyMatch.group(3)!);
    }
  }

  if (year == null || month == null || day == null) return null;
  if (year < 1900 || year > DateTime.now().year) return null;
  if (month < 1 || month > 12 || day < 1 || day > 31) return null;

  final dt = DateTime(year, month, day);
  if (dt.year != year || dt.month != month || dt.day != day) return null;

  final y = year.toString().padLeft(4, '0');
  final m = month.toString().padLeft(2, '0');
  final d = day.toString().padLeft(2, '0');
  return '$y-$m-$d';
}

/// Formats an ISO `YYYY-MM-DD` (or already `DD.MM.YYYY`) birthday into `DD.MM.YYYY` for display.
String formatBirthdayForDisplay(String? raw) {
  if (raw == null || raw.trim().isEmpty) return '';
  final iso = normalizeBirthdayToIso(raw);
  if (iso == null || iso.isEmpty) return raw.trim();
  final parts = iso.split('-');
  if (parts.length != 3) return raw.trim();
  return '${parts[2]}.${parts[1]}.${parts[0]}';
}

/// Formats a [DateTime] into `DD.MM.YYYY`.
String formatDateTimeDdMmYyyy(DateTime dt) {
  final d = dt.day.toString().padLeft(2, '0');
  final m = dt.month.toString().padLeft(2, '0');
  final y = dt.year.toString().padLeft(4, '0');
  return '$d.$m.$y';
}

/// Maps backend [ContextaError]s and generic exceptions into clean, human-readable Russian text,
/// ensuring raw Rust enum representations (`ContextaError.validation(field0: ...)`) never leak.
String formatUserError(Object? error) {
  if (error == null) return '';

  if (error is ContextaError) {
    return switch (error) {
      ContextaError_Validation(:final field0) => _translateServerMessage(field0),
      ContextaError_Unauthorized(:final field0) =>
        _translateServerMessage(field0, fallback: 'Нет доступа или сессия истекла.'),
      ContextaError_NotFound(:final field0) =>
        _translateServerMessage(field0, fallback: 'Пользователь или объект не найден.'),
      ContextaError_Conflict(:final field0) =>
        _translateServerMessage(field0, fallback: 'Такие данные уже используются.'),
      ContextaError_RateLimited() =>
        'Слишком много запросов. Подождите немного и попробуйте снова.',
      ContextaError_Network() =>
        'Нет связи с сервером. Проверьте подключение к интернету.',
      ContextaError_Internal() =>
        'Внутренняя ошибка сервера. Попробуйте ещё раз позже.',
    };
  }

  final raw = error.toString().trim();
  final enumMatch = RegExp(
    r'ContextaError\.(\w+)\(field0:\s*(.+)\)$',
    dotAll: true,
  ).firstMatch(raw);
  if (enumMatch != null) {
    final variant = enumMatch.group(1)!.toLowerCase();
    final inner = enumMatch.group(2)!.trim();
    if (variant == 'network') {
      return 'Нет связи с сервером. Проверьте подключение к интернету.';
    }
    if (variant == 'ratelimited') {
      return 'Слишком много запросов. Подождите немного и попробуйте снова.';
    }
    return _translateServerMessage(inner);
  }

  return _translateServerMessage(raw);
}

String _translateServerMessage(String msg, {String? fallback}) {
  final cleaned = msg.trim();
  final lower = cleaned.toLowerCase();
  if (lower.contains('birthday')) {
    return 'Укажите дату рождения в формате ДД.ММ.ГГГГ (например, 05.08.2007).';
  }
  if (lower.contains('username') && lower.contains('taken')) {
    return 'Этот @username уже занят. Выберите другой.';
  }
  if (lower.contains('username') && lower.contains('already')) {
    return 'Этот @username уже занят. Выберите другой.';
  }
  if (lower.contains('username')) {
    return 'Некорректный @username: используйте латиницу, цифры и _ (3–32 символа).';
  }
  if (lower.contains('otp') || lower.contains('code')) {
    return 'Неверный или просроченный код подтверждения.';
  }
  if (lower.contains('phone')) {
    return 'Проверьте формат номера телефона (+...).';
  }
  if (lower.contains('user not found')) {
    return 'Пользователь не найден.';
  }
  if (lower.contains('cannot add yourself')) {
    return 'Нельзя добавить самого себя в контакты.';
  }
  if (cleaned.isEmpty) {
    return fallback ?? 'Произошла ошибка. Попробуйте ещё раз.';
  }
  return cleaned;
}
