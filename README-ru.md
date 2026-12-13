# Contexta

**Contexta** — кроссплатформенный проактивный мессенджер со встроенным ИИ-слоем, который в реальном времени структурирует переписку, извлекает договорённости, помогает отвечать в стиле пользователя и защищает от мошенников.

---

## Ключевые возможности

- **Auto-Threading (автоматические ветки):** фоновая кластеризация сообщений по смыслу на базе 384-мерных эмбеддингов (`pgvector`) с генерацией названий тем и цветовой маркировкой — лента остаётся общей, но фильтруется по веткам в один тап.
- **Живая «Память чата»:** автоматическое извлечение задач, дедлайнов, принятых решений и фактов из переписки в отдельную вкладку карточки чата с переходом к исходным сообщениям.
- **Единый гибридный поиск (глобальный и внутри чата):**
  - Запрос на естественном языке → семантический RAG-поиск (`pgvector` HNSW + LLM) с готовым ответом и кликабельными цитатами.
  - Запрос в кавычках (`"точная фраза"`) → классический поиск по точному совпадению (`pg_trgm` / `ILIKE`).
- **Цифровой двойник:** два режима работы с гибким whitelist чатов — *Ghost-text* (подсказка ответа прямо в поле ввода) и *Автоотправка* (с бейджем «Ответил цифровой двойник»).
- **Голосовые сообщения с транскрибацией:** автоматическая расшифровка аудио в текст, который сразу участвует в ветках, «Памяти чата» и поиске.
- **Двухуровневый ИИ-антифрод:**
  - *Уровень 1 (мгновенные Rust-эвристики, работает даже без ИИ):* предупреждение при получении опасных файлов (`.apk`, `.exe`, `.scr` и др.) или фишинговых ссылок от незнакомых контактов.
  - *Уровень 2 (LLM-анализ):* выявление социальной инженерии, вымогательства и попыток выманить OTP-коды.

---

## Технологический стек

- **Бэкенд:** Rust, `axum` (REST + WebSocket + Multipart), `tokio`, `sqlx` (compile-time SQL checks + `SQLX_OFFLINE=true`), `jsonwebtoken`, `reqwest` (`rustls`).
- **База данных:** PostgreSQL 16 + `pgvector` (индекс HNSW, `vector(384)`) + `pg_trgm` (индекс GIN).
- **ИИ-интеграция:** OpenAI-совместимый HTTP-клиент за чистыми трейтами (`EmbeddingProvider`, `LlmProvider`, `TranscriptionProvider`), настроенный по умолчанию под **OpenRouter** (NVIDIA Nemotron 3.5 + Fish Audio).
- **Клиент:** Flutter (Material You, Android / iOS / Desktop) + клиентское ядро на Rust (`app/rust`: HTTP, авто-реконнект WebSocket, локальный SQLite-кэш) через `flutter_rust_bridge` v2.
- **Инфраструктура:** NixOS Flake (`crane`, `cargo-hakari`, `cargo-nextest`, `taplo`, `cargo-deny`), Docker / Podman Compose.

---

## Структура репозитория

```text
.
├── crates/
│   ├── contexta-common/   # Общие DTO, события WebSocket и ошибки (единый контракт)
│   ├── contexta-server/   # Axum-сервер, миграции БД, ИИ-воркер, бинарник seed_demo
│   └── contexta-hack/     # Workspace-hack, управляемый cargo-hakari
├── app/                   # Flutter-приложение и клиентское Rust-ядро (app/rust)
├── scripts/
│   └── smoke_ai.sh        # E2E smoke-тест живого сервера и OpenRouter API
├── .sqlx/                 # Офлайн-кэш метаданных SQLx для сборки без живой БД
├── docker-compose.yml     # PostgreSQL (по умолчанию) + сервер (профиль full)
├── Dockerfile             # Multi-stage сборка contexta-server и seed_demo
└── flake.nix              # NixOS devShell и CI-проверки (nix flake check)
```

---

## Быстрый запуск

### Вариант 1: Через Docker / Podman (рекомендуется для фронтенда и демо)

1. Создайте `.env` из шаблона:
   ```bash
   cp .env.example .env
   ```
   *(Опционально)* Для включения живых ИИ-функций укажите в `.env` ключ OpenRouter:
   ```env
   AI_ENABLED=true
   AI_BASE_URL=https://openrouter.ai/api/v1
   AI_API_KEY=sk-or-v1-...
   AI_CHAT_MODEL=nvidia/nemotron-3.5-lightning:free
   AI_EMBEDDING_MODEL=nvidia/nemotron-3.5-embed-1b:free
   AI_TRANSCRIPTION_MODEL=fish-audio/transcribe-2-pro:free
   ```
   > Без `AI_API_KEY` сервер полностью работоспособен (используется `NoopAiProvider`, а базовый антифрод на опасные файлы работает всегда).

2. Поднимите PostgreSQL и сервер одной командой:
   ```bash
   docker compose --profile full up -d --build
   ```

3. Проверьте состояние сервера:
   ```bash
   curl http://127.0.0.1:8080/health
   ```

4. *(Опционально)* Залейте демо-данные (3 пользователя, чаты, ветки, голосовые с расшифровкой, «Память чата» и пример алерта антифрода):
   ```bash
   docker compose exec server seed_demo
   ```

### Вариант 2: Локальная разработка на NixOS (DevShell)

1. Поднимите только PostgreSQL:
   ```bash
   cp .env.example .env
   docker compose up -d
   ```

2. Накатите миграции и запустите сервер внутри devShell:
   ```bash
   nix develop -c sqlx migrate run --source crates/contexta-server/migrations
   nix develop -c cargo run -p contexta-server
   ```

3. Заполнить БД демо-данными (идемпотентно, можно запускать повторно):
   ```bash
   nix develop -c cargo run -p contexta-server --bin seed_demo
   ```

---

## Авторизация и демо-аккаунты

В dev-режиме используется `ConsoleSmsProvider` — реальные SMS не отправляются, **OTP-код печатается прямо в логи сервера** (`docker compose logs -f server` или консоль `cargo run`).

После запуска `seed_demo` в базе доступны тестовые номера:
- `+15550001001`
- `+15550001002`
- `+15550009999`

---

## Тестирование и проверки качества

- **Все Rust-тесты (включая интеграционные против живого PostgreSQL):**
  ```bash
  nix develop -c cargo nextest run --workspace --run-ignored all
  ```
- **Полная офлайн-проверка в песочнице Nix** (`clippy`, `fmt`, `toml-fmt`, `doc`, `deny`, `audit`, `hakari`, `nextest`):
  ```bash
  nix flake check
  ```
- **Живой E2E smoke-тест ИИ-пайплайна** (при запущенном сервере с `AI_ENABLED=true`):
  ```bash
  ./scripts/smoke_ai.sh
  ```
- **После изменения SQL-запросов или миграций:**
  ```bash
  nix develop -c sqlx migrate run --source crates/contexta-server/migrations
  nix develop -c cargo sqlx prepare --workspace -- --all-targets
  ```
- **После изменения зависимостей в `crates/*`:**
  ```bash
  nix develop -c cargo hakari generate
  nix develop -c cargo hakari manage-deps
  nix develop -c taplo fmt --config ./taplo.toml
  ```

Документация по Flutter-приложению и клиентскому ядру находится в [`app/README.md`](app/README.md).
