
# Contexta

**Contexta** is a cross-platform, proactive AI messenger that structures conversations in real time, extracts actionable commitments, assists with replies in your personal tone, and protects users against scams.

---

## Key Features

- **Auto-Threading:** Background semantic clustering of messages using 384-dimensional embeddings (`pgvector`), automatic topic title generation, and color coding—keeping a unified chat feed that can be filtered by thread in a single tap.
- **Live Chat Memory:** Automatic extraction of tasks, deadlines, decisions, and key facts from ongoing conversations into a dedicated tab in the chat profile, with direct links back to source messages.
- **Unified Hybrid Search (Global & In-Chat):**
  - Natural language queries → semantic RAG search (`pgvector` HNSW + LLM) returning a grounded answer with clickable citations.
  - Quoted queries (`"exact phrase"`) → classic exact-match search (`pg_trgm` / `ILIKE`).
- **Digital Twin:** Two operating modes with a per-chat whitelist—*Ghost-text* (inline IDE-style autocomplete suggestions) and *Auto-Reply* (marked with an "Answered by Digital Twin" badge).
- **Voice Messages with Transcription:** Automatic speech-to-text transcription displayed beneath voice notes and fed directly into threading, chat memory, and search.
- **Two-Tier AI Anti-Fraud:**
  - *Tier 1 (Instant Rust heuristics, active even when AI is disabled):* Flags dangerous file extensions (`.apk`, `.exe`, `.scr`, etc.) and phishing URLs from unknown contacts.
  - *Tier 2 (LLM risk analysis):* Detects social engineering, extortion, and OTP theft attempts from non-contacts.

---

## Tech Stack

- **Backend:** Rust, `axum` (REST + WebSocket + Multipart), `tokio`, `sqlx` (compile-time SQL checks + `SQLX_OFFLINE=true`), `jsonwebtoken`, `reqwest` (`rustls`).
- **Database:** PostgreSQL 16 + `pgvector` (HNSW index, `vector(384)`) + `pg_trgm` (GIN index).
- **AI Integration:** OpenAI-compatible HTTP client behind clean traits (`EmbeddingProvider`, `LlmProvider`, `TranscriptionProvider`), pre-configured for **OpenRouter** (NVIDIA Nemotron 3.5 + Fish Audio).
- **Client:** Flutter (Material You, Android / iOS / Desktop) + Rust client core (`app/rust`: HTTP, auto-reconnecting WebSocket, local SQLite cache) via `flutter_rust_bridge` v2.
- **Infrastructure:** NixOS Flake (`crane`, `cargo-hakari`, `cargo-nextest`, `taplo`, `cargo-deny`), Docker / Podman Compose.

---

## Repository Structure

```text
.
├── crates/
│   ├── contexta-common/   # Shared DTOs, WebSocket events, and error types
│   ├── contexta-server/   # Axum server, SQL migrations, AI worker, seed_demo binary
│   └── contexta-hack/     # Workspace-hack managed by cargo-hakari
├── app/                   # Flutter app and Rust client core (app/rust)
├── scripts/
│   └── smoke_ai.sh        # Live E2E smoke test against OpenRouter APIs
├── .sqlx/                 # Offline SQLx metadata cache for sandboxed builds
├── docker-compose.yml     # PostgreSQL (default) + server (full profile)
├── Dockerfile             # Multi-stage build for contexta-server and seed_demo
└── flake.nix              # NixOS devShell and CI checks (nix flake check)
```

---

## Quick Start

### Option 1: Docker / Podman (Recommended for Frontend & Demo)

1. Create `.env` from the template:
   ```bash
   cp .env.example .env
   ```
   *(Optional)* To enable live AI features, add your OpenRouter key to `.env`:
   ```env
   AI_ENABLED=true
   AI_BASE_URL=https://openrouter.ai/api/v1
   AI_API_KEY=sk-or-v1-...
   AI_CHAT_MODEL=nvidia/nemotron-3.5-lightning:free
   AI_EMBEDDING_MODEL=nvidia/nemotron-3.5-embed-1b:free
   AI_TRANSCRIPTION_MODEL=fish-audio/transcribe-2-pro:free
   ```
   > Without `AI_API_KEY`, the server still runs cleanly using `NoopAiProvider`, and Tier 1 anti-fraud heuristics remain active.

2. Start PostgreSQL and the backend server:
   ```bash
   docker compose --profile full up -d --build
   ```

3. Verify the server health:
   ```bash
   curl http://127.0.0.1:8080/health
   ```

4. *(Optional)* Populate the database with demo data (3 users, chats, threads, transcribed voice notes, chat memories, and a sample fraud alert):
   ```bash
   docker compose exec server seed_demo
   ```

### Option 2: Local Development on NixOS (DevShell)

1. Start PostgreSQL only:
   ```bash
   cp .env.example .env
   docker compose up -d
   ```

2. Run migrations and start the server inside the devShell:
   ```bash
   nix develop -c sqlx migrate run --source crates/contexta-server/migrations
   nix develop -c cargo run -p contexta-server
   ```

3. Seed demo data (idempotent, safe to run multiple times):
   ```bash
   nix develop -c cargo run -p contexta-server --bin seed_demo
   ```

---

## Authentication & Demo Accounts

In development mode, `ConsoleSmsProvider` is used—no real SMS messages are sent, and **OTP codes are printed directly to the server logs** (`docker compose logs -f server` or `cargo run` stdout).

After running `seed_demo`, the following test accounts are available:
- `+15550001001`
- `+15550001002`
- `+15550009999`

---

## Testing & Quality Checks

- **All Rust tests (including live PostgreSQL integration tests):**
  ```bash
  nix develop -c cargo nextest run --workspace --run-ignored all
  ```
- **Full offline Nix sandbox verification** (`clippy`, `fmt`, `toml-fmt`, `doc`, `deny`, `audit`, `hakari`, `nextest`):
  ```bash
  nix flake check
  ```
- **Live E2E AI smoke test** (requires a running server with `AI_ENABLED=true`):
  ```bash
  ./scripts/smoke_ai.sh
  ```
- **After modifying SQL queries or migrations:**
  ```bash
  nix develop -c sqlx migrate run --source crates/contexta-server/migrations
  nix develop -c cargo sqlx prepare --workspace -- --all-targets
  ```
- **After modifying dependencies in `crates/*`:**
  ```bash
  nix develop -c cargo hakari generate
  nix develop -c cargo hakari manage-deps
  nix develop -c taplo fmt --config ./taplo.toml
  ```

For Flutter client setup, Rust core bindings, and mock/live switching, see [`app/README.md`](app/README.md).
