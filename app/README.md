# Contexta Client (`app/`)

Cross-platform Flutter client (Android, iOS, Desktop) with a Material You interface and an embedded Rust core (`app/rust`) powered by `flutter_rust_bridge` v2.

---

## Architecture

- **Flutter UI & State (`lib/`):** Presentation widgets, Material You dynamic theming, GoRouter navigation, Riverpod state management, and native mobile services (`flutter_secure_storage`, `local_auth`, `firebase_messaging`, audio recording/playback).
- **Rust Client Core (`rust/`):** Handles all networking (`reqwest` + `tokio-tungstenite` using `rustls` exclusively, zero OpenSSL), auto-reconnecting WebSocket event streaming, and a local SQLite cache (`rusqlite`) for instant startup and offline resilience.
- **Generated Bindings (`lib/src/rust/`):** Auto-generated Dart types and API wrappers from `contexta-common` and `app/rust/src/api/`. **Do not edit these files manually.**

---

## Running the App

### 1. Mock Mode (No Backend Required)
Ideal for UI development and layout testing using `RustLib.initMock(...)`:
```bash
flutter pub get
flutter run --dart-define=USE_MOCK=true
```

### 2. Live Mode (Connected to `contexta-server`)
Make sure `contexta-server` is running (see the root [`README.md`](../README.md)), then run:
```bash
flutter run --dart-define=USE_MOCK=false
```

**Server URL notes:**
- **Desktop / iOS Simulator:** `http://127.0.0.1:8080`
- **Android Emulator:** `http://10.0.2.2:8080`
- **Physical Device:** Use your host machine's local network IP (e.g., `http://192.168.x.x:8080`) or a tunnel URL.

---

## Client Core Lifecycle

1. **Startup:** Call `initClient(serverUrl, dbPath, authToken)` with the JWT token loaded from `flutter_secure_storage` (if any).
2. **Authentication:**
   - Call `requestOtp(phone)` (E.164 format, e.g., `+15550001001`). Read the OTP code from the server console logs.
   - Call `verifyOtp(phone, code)`, persist the returned JWT in `flutter_secure_storage`, and pass it to `setAuthToken(token)`.
   - If `isNewUser == true`, navigate to profile setup (`completeProfile`); otherwise go directly to chats.
3. **Real-Time Stream:** Subscribe to `subscribeEvents()` right after login. The Rust core maintains the WebSocket connection, reconnects with exponential backoff, updates SQLite first, and emits typed `ServerEvent` updates (`MessageReceived`, `MessageUpdated`, `ThreadUpdated`, `MemoryExtracted`, `TwinDraftSuggested`, `FraudAlertRaised`, `ConnectionStateChanged`).
4. **Logout:** Clear the token from `flutter_secure_storage` and call `disconnectEvents()`, `setAuthToken(null)`, and `clearLocalCache()`.

---

## Development & Verification

- **Analyze Flutter code:**
  ```bash
  flutter analyze
  ```
- **Run Rust client core tests & linter (from `app/rust/`):**
  ```bash
  nix develop -c cargo test
  nix develop -c cargo clippy --all-targets -- --deny warnings
  ```
- **Regenerate Dart bindings after changing `app/rust/src/api/` (from `app/`):**
  ```bash
  nix develop -c flutter_rust_bridge_codegen generate
  ```
