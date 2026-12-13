# Contexta App (Flutter + Rust Client Core)

Кроссплатформенный клиент мессенджера **Contexta** на **Flutter** (Material You) с нативным клиентским ядром на **Rust** (`app/rust`), подключённым через `flutter_rust_bridge` v2.

---

## Архитектура клиента

- **Flutter (`lib/`):** UI на Material You (светлая, тёмная и AMOLED-темы), стейт-менеджмент (Riverpod), навигация (`go_router`) и нативные сервисы (биометрия, `flutter_secure_storage`, запись/воспроизведение аудио, FCM).
- **Rust Core (`rust/`):** вся сетевая и кэширующая логика вынесена в Rust — HTTP-клиент (`reqwest` + `rustls`), WebSocket-клиент с экспоненциальным авто-реконнектом (`tokio-tungstenite`) и локальный SQLite-кэш (`rusqlite` bundled).
- **Мост (`lib/src/rust/`):** автоматически сгенерированные Dart-типы и функции из `app/rust/src/api/` и `crates/contexta-common`.

> **Важно:** файлы внутри `lib/src/rust/` и `rust/src/frb_generated.rs` нельзя редактировать вручную — они перезаписываются кодогенератором.

---

## Структура `app/`

```text
app/
├── lib/
│   ├── theme/       # Динамическая тема Material You, типографика, палитра веток
│   ├── widgets/     # Переиспользуемые презентационные виджеты
│   ├── screens/     # Экраны (авторизация, список чатов, чат, профиль, настройки)
│   ├── domain/      # Абстрактные интерфейсы репозиториев
│   ├── data/        # Реализации Mock*Repository и Rust*Repository
│   ├── state/       # Провайдеры состояния (Riverpod)
│   ├── services/    # Нативные плагины (хранилище токенов, аудио, биометрия, push)
│   ├── router/      # Маршрутизация (go_router)
│   └── src/rust/    # Сгенерированные Dart-биндинги (не править вручную)
└── rust/            # Клиентское Rust-ядро (HTTP, WebSocket, SQLite, без OpenSSL)
```

---

## Быстрый старт

### 1. Установка зависимостей Flutter
```bash
cd app
flutter pub get
```

### 2. Режим разработки на моках (без запущенного сервера)
Позволяет верстать экраны и отлаживать стейт полностью автономно через `RustLib.initMock(...)`:
```bash
flutter run --dart-define=USE_MOCK=true
```

### 3. Подключение к живому серверу
Сначала убедитесь, что запущен `contexta-server` (инструкция в корневом [`README.md`](../README.md)), затем запустите приложение с флагом `USE_MOCK=false`:
```bash
flutter run --dart-define=USE_MOCK=false
```

**Какой адрес сервера указывать в `initClient(serverUrl, ...)`:**
- **Desktop (Linux / macOS / Windows):** `http://127.0.0.1:8080`
- **Android-эмулятор:** `http://10.0.2.2:8080`
- **Реальный смартфон:** локальный IP машины с сервером в общей Wi-Fi сети (например, `http://192.168.1.42:8080`) или HTTPS-адрес туннеля.

---

## Жизненный цикл клиентского API (`lib/src/rust/`)

1. **Инициализация при старте:**
   вызовите `initClient(serverUrl: ..., dbPath: ..., authToken: savedToken)`.
2. **Вход / регистрация:**
   - `requestOtp(phone)` — отправляет код (в dev-режиме код выводится в консоль сервера).
   - `verifyOtp(phone, code)` — возвращает JWT-токен и флаг `isNewUser`. Сохраните токен в `flutter_secure_storage` и вызовите `setAuthToken(token)`.
   - Если `isNewUser == true` — откройте экран создания профиля (`completeProfile`).
3. **Реалтайм-события:**
   после авторизации подпишитесь на стрим `subscribeEvents()`. Rust-ядро само обновляет локальный SQLite и отдаёт события в UI:
   - `MessageReceived`, `MessageUpdated` (включая асинхронную догрузку `threadId` и `transcript` голосовых)
   - `ThreadUpdated` (ветки Auto-Threading с `colorIdx` `0..7`)
   - `MemoryExtracted`, `MemoryUpdated` («Память чата»)
   - `TwinDraftSuggested` (ghost-text подсказка цифрового двойника)
   - `FraudAlertRaised` (баннер ИИ-антифрода)
   - `ConnectionStateChanged` (статус WebSocket-соединения)
4. **Выход из аккаунта:**
   удалите токен из `flutter_secure_storage` и вызовите `disconnectEvents()`, `setAuthToken(null)`, `clearLocalCache()`.

---

## Работа с `app/rust` и генерация биндингов

Если вы изменили публичные функции в `app/rust/src/api/` или структуры в `crates/contexta-common`:

```bash
# Из директории app/ (внутри NixOS devShell)
nix develop -c flutter_rust_bridge_codegen generate
```

### Проверки качества
```bash
# Анализ Dart-кода (из app/)
flutter analyze

# Тесты и линтер клиентского Rust-ядра (из app/rust/)
nix develop -c cargo test
nix develop -c cargo clippy --all-targets -- --deny warnings
```
