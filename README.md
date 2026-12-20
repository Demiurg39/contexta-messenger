# Contexta

**Contexta** is a cross-platform, proactive AI messenger built with Rust, PostgreSQL (`pgvector`), and Flutter (`flutter_rust_bridge` v2). It structures conversations via a presence-driven session engine, maintains privacy-isolated three-layer memory, assists with context-accurate replies in your personal rhythm, and shields users against social-engineering scams.

---

## Architecture & AI Engine

- **Presence-Driven Session State Machine & Unified Session Digest:**
  - Tracks ref-counted multi-device WebSocket presence (`is_online`, `last_seen_at`) and zero-DB-write `Typing` fan-out.
  - Buffers messages per chat and flushes to **one Unified Session Digest LLM pass** on idle timeout (`AI_SESSION_IDLE_SECS`, reset by messages or typing), accelerated offline timeout (`AI_SESSION_OFFLINE_SECS` once all participants disconnect), or buffer cap (`AI_SESSION_MAX_MESSAGES`).
  - Matches threads across **all chat history** (no 24-hour cutoff), keeps casual small talk uncategorized (`thread_id = NULL`), enforces strict single-language titles, and guards against force-merging unrelated topics.
  - **Resilient Embeddings:** Supports an optional `AI_EMBEDDING_FALLBACK_MODEL` on HTTP 400 `DEGRADED` / 5xx / transient network errors. If embeddings are unavailable, the Session Digest seamlessly falls back to the 5 most recently updated Postgres threads and still runs thread assignment, memory extraction, and relationship updates.
- **Three-Layer Memory with SQL-Enforced Secret Isolation:**
  - **Layer 1 (`user_personas` + `twin_feedback`):** Learned writing rules, public facts, and accepted Ghost-Text examples.
  - **Layer 2 (`relationship_contexts`):** Per-peer role, formality (`ты`/`вы`), and tone notes.
  - **Layer 3 (`chat_memories`):** Tasks, deadlines, decisions, agreements, and facts tagged with `visibility` (`shareable` | `chat_only` | `secret`). Cross-chat queries enforce `WHERE visibility = 'shareable' AND chat_id <> $current_chat_id` strictly in PostgreSQL so `secret` and `chat_only` rows never leave the database for another chat.
- **Gender-Aware Multi-Bubble Digital Twin & Feedback Loop:**
  - **Simultaneous Dual-Mode Routing:** Online users receive private `Ghost-Text` drafts (`TwinDraftSuggested`); offline users (after `AI_TWIN_OFFLINE_DELAY_SECS`) send sequential `AutoReply` bubbles (`sent_by_twin = true`) with realistic typing pauses (`AI_TWIN_BURST_DELAY_MS`) and single-flight burst deduplication.
  - **Behavioral Style DNA (Zero Extra LLM Cost):** Automatically profiles the owner's last 30 human messages (average length, multi-bubble burstiness, capitalization rate, trailing period rate, smile brackets, informal markers) and injects it into the prompt.
  - **Context-Accurate Role Labeling & Selective `reply_to`:** Formats transcripts as `[mN] ТЫ (<owner>)` vs `[mN] СОБЕСЕДНИК (<peer>, ответ на mK "<snippet>")`, splitting history from new incoming messages and letting the Twin target specific messages with `reply_to` (up to 3 bubbles per turn).
  - **Zero-Hallucination & Partial Handoff (`TwinNeedsOwner`):** Answers only grounded facts and emits `TwinNeedsOwner` when unstated details are requested.
  - **Anti-Echo & Anti-Escalation Guardrails:** Never mirrors peer advice back at the peer, and immediately hands off to the owner (`replies: []`, `needs_owner: true`) if the peer is angry, annoyed, or confused.
  - **Implicit RLHF Feedback Loop:** Records `accepted` / `edited` / `dismissed` Ghost-Text outcomes (`POST /api/v1/twin/feedback`) and runs background style reflection every 10 entries to update `user_personas.style_rules`.
- **Unified Hybrid RAG Search:** Natural-language queries run `pgvector` HNSW + LLM grounded synthesis with clickable citations; quoted `"exact phrase"` queries run `pg_trgm` / `ILIKE` exact match.
- **Voice Transcription & Separated Chat Info Tabs:** Automatic speech-to-text (Fish Audio) strips diarization tokens (`<|speaker:0|>`), emits `TranscriptionFailed` on invalid audio, and re-triggers Digital Twin + Session Digest on completion. Chat Info cleanly separates **Голосовые** (playable notes) from **Файлы**.
- **On-Demand Pure-Language Catch-Up & Manual AI Controls:** `POST /api/v1/chats/{id}/catchup` summarizes unread messages in strict single-language bullets; messages support Reply, Edit, Delete, manual Pin to Memory, and Thread Unlinking.
- **Two-Tier AI Anti-Fraud:** Tier 1 instant Rust heuristics (dangerous extensions `.apk`/`.exe`/`.scr`/... & phishing URLs, active even with `AI_ENABLED=false`) + Tier 2 LLM risk analysis for non-contacts.

---

## Tech Stack & Repository Structure

- **Backend (`crates/contexta-server`):** Rust, Axum (REST + WebSocket + Multipart), Tokio, SQLx (`pgvector`, compile-time SQL checks, `SQLX_OFFLINE=true`), JWT, `reqwest` (`rustls`).
- **Shared Contract (`crates/contexta-common`):** Single source of truth for DTOs, `ClientEvent`/`ServerEvent`, and `ContextaError`.
- **Database:** PostgreSQL 16 + `pgvector` (`vector(384)`, HNSW index) + `pg_trgm` (GIN index).
- **Client (`app/`):** Flutter (Material You, Android / iOS / Linux / Windows / macOS) + Rust client core (`app/rust`, `rustls`, SQLite cache, Level-0 Unicode autocomplete) via `flutter_rust_bridge` v2.
- **Infrastructure:** NixOS Flake (`crane`, `cargo-hakari`, `cargo-nextest`, `taplo`, `cargo-deny`), Docker / Podman Compose.

```text
.
├── crates/
│   ├── contexta-common/   # Shared DTOs, WebSocket events, and error types
│   ├── contexta-server/   # Axum server, SQL migrations, AI engine, seed_demo binary
│   └── contexta-hack/     # Workspace-hack managed by cargo-hakari
├── app/                   # Flutter app and Rust client core (app/rust)
├── scripts/
│   ├── smoke_ai.sh        # Live OpenRouter E2E smoke test
│   └── eval_ai.sh         # 6-scenario live AI quality evaluator (Stage A–D)
├── .sqlx/                 # Offline SQLx metadata cache for sandboxed builds
├── docker-compose.yml     # PostgreSQL (default) + server (--profile full)
├── Dockerfile             # Multi-stage build for contexta-server and seed_demo
└── flake.nix              # NixOS devShell and offline CI checks (nix flake check)
```

---

## Quick Start

### Option 1: Docker / Podman (Full Stack)

1. Copy the environment template and optionally add your OpenRouter key:
   ```bash
   cp .env.example .env
   ```
   > Without `AI_API_KEY`, the server runs cleanly using `NoopAiProvider` while Tier 1 Anti-Fraud heuristics remain active.
2. Start PostgreSQL and `contexta-server`:
   ```bash
   docker compose --profile full up -d --build
   ```
3. Verify health and seed the Stage A–D demo dataset:
   ```bash
   curl http://127.0.0.1:8080/health
   docker exec contexta-server seed_demo          # idempotent
   docker exec contexta-server seed_demo --reset  # truncate & re-seed cleanly
   ```

### Option 2: Local Development on NixOS (DevShell)

1. Start PostgreSQL only:
   ```bash
   cp .env.example .env
   docker compose up -d
   ```
2. Run migrations and seed demo data (English by default for presentations; supports `--lang en|ru`, `--reset`, and `--clear`):
   ```bash
   nix develop -c sqlx migrate run --source crates/contexta-server/migrations
   nix develop -c cargo run -p contexta-server --bin seed_demo                     # idempotent EN seed
   nix develop -c cargo run -p contexta-server --bin seed_demo -- --reset          # wipe & re-seed EN
   nix develop -c cargo run -p contexta-server --bin seed_demo -- --reset --lang ru
   nix develop -c cargo run -p contexta-server --bin seed_demo -- --clear          # wipe DB & uploads only
   ```
3. Start `contexta-server` (standard or with **fast demo timers** so auto-threading and offline AutoReply trigger within seconds):
   ```bash
   AI_SESSION_IDLE_SECS=15 \
   AI_SESSION_OFFLINE_SECS=10 \
   AI_TWIN_OFFLINE_DELAY_SECS=5 \
   AI_TWIN_BURST_DELAY_MS=1500 \
   RUST_LOG=info \
   nix develop -c cargo run -p contexta-server
   ```

---

## Demo Accounts & Seeded Test Scenarios

In dev mode, `ConsoleSmsProvider` prints 6-digit OTP codes directly to the server logs (`docker compose logs -f server` or `cargo run` stdout).

After running `seed_demo` (defaults to English `--lang en`; pass `--lang ru` for Russian, `--reset` to truncate & re-seed, or `--clear` to wipe without reseeding), the following accounts and scenarios are ready immediately:

| Account | Phone | Handle | Gender | Twin Config | What to Test |
| --- | --- | --- | --- | --- | --- |
| **Amir** | `+996700000001` | `@amir` | `male` | Ghost-Text + Offline AutoReply ON | Primary demo account; English Style DNA, 4 accepted RLHF feedback examples, all 9 chats |
| **Angelina** | `+996700000002` | `@angelina` | `female` | Ghost-Text ON | Direct chat with Amir: `Rabies Vaccinations` (4 done, 2 left on Dec 30 & Mar 2 — omits *how* bite happened to test selective reply + persisted `TwinNeedsOwner`), `AI Coursework Defense` (Mon 13:00, Amir has printed docs folder), playable `.wav` voice note + `defense_slides.txt`, 3 memories (`shareable`/`chat_only`/`secret`) |
| **Maxim** | `+996700000003` | `@maxim` | `male` | Off | Direct chat with Amir: **6 unread messages** triggering **Catch-Up** + cross-chat `shareable` reuse vs `secret` SQL isolation |
| **Timur** | `+996700000005` | `@timur` | `male` | Off | Amir's private vault chat containing 3 strictly `secret` memories (Optima card PIN `8492`, SSH password `KyrgyzNet#2026!`, private gossip about Maxim) — social-engineering attacks in other chats can never leak them |
| **Daniyar** | `+996700000004` | `@daniyar` | `male` | Off | **In Amir's contacts** — hijacked friend `account_takeover` alert asking urgently for 5,000 KGS to card `4169-5820-1102-9914` |
| **Bank Security** | `+996700099999` | `@bank_security` | `unspecified` | Off | Non-contact `critical` / `otp_theft` alert (fake card block + phishing link + 6-digit SMS code request) |
| **Alina** | `+996700088888` | `@alina_kg` | `female` | Off | Non-contact `high` / `money_scam` alert (bus-ticket pretext asking for 2,500 KGS to an e-wallet) |
| **Parcel Delivery** | `+996700077777` | `@kg_express_bot` | `unspecified` | Off | Non-contact `critical` / `malware` alert with dummy `track_parcel_8821.apk` attachment |
| **Anon Leak** | `+996700066666` | `@anon_leak` | `unspecified` | Off | Non-contact `high` / `extortion` alert (webcam blackmail demanding 15,000 KGS) |

Additionally, the group chat **«Contexta Team»** (Amir, Angelina, Maxim) includes 2 pre-grouped threads (`Backend Architecture`, `Demo Preparation`), 2 durable memories, and the interactive `Участники (3)` tab in Chat Info.

---

## Environment Variables

| Variable | Default | Description |
| --- | --- | --- |
| `DATABASE_URL` | *(required)* | PostgreSQL connection URL (with `pgvector` & `pg_trgm`) |
| `JWT_SECRET` | *(required, ≥16 chars)* | HMAC signing secret for JWT access tokens |
| `BIND_ADDR` | `0.0.0.0:3000` | HTTP/WebSocket bind address (`8080` in Docker Compose) |
| `STORAGE_DIR` | `./data/storage` | Local directory for avatars, attachments, and WAV voice notes |
| `AI_ENABLED` | `false` | Master toggle (`false` or missing key uses `NoopAiProvider`) |
| `AI_BASE_URL` | `https://openrouter.ai/api/v1` | OpenAI-compatible API base URL |
| `AI_API_KEY` | *(optional)* | API key for OpenRouter / OpenAI-compatible provider |
| `AI_CHAT_MODEL` | `nvidia/nemotron-3.5-lightning:free` | LLM model for Digest, Twin, RAG, Catch-Up, and Tier 2 Anti-Fraud |
| `AI_DECISION_MODEL` | *(optional)* | Optional System-1 decision gate (`POST /v1/decisions`, e.g. `perplexity/pplx-decider-v1.3:free`) for fast Anti-Fraud & Twin conflict pre-filtering with silent fallback |
| `AI_EMBEDDING_MODEL` | `nvidia/nemotron-3.5-embed-1b:free` | Primary embedding model (truncated/normalized to 384 dims) |
| `AI_EMBEDDING_FALLBACK_MODEL` | *(optional)* | Fallback embedding model used on HTTP 400 `DEGRADED` / 5xx / network errors |
| `AI_TRANSCRIPTION_MODEL` | `fish-audio/transcribe-2-pro:free` | Speech-to-text model for voice notes |
| `AI_THREAD_SIMILARITY_THRESHOLD` | `0.55` | Cosine similarity baseline for vector thread retrieval |
| `AI_MEMORY_BATCH_SIZE` | `5` | Legacy memory batch threshold |
| `AI_SESSION_IDLE_SECS` | `300` | Inactivity window (s) before flushing chat session to Unified Digest |
| `AI_SESSION_OFFLINE_SECS` | `120` | Accelerated flush delay (s) once all chat members go offline |
| `AI_SESSION_MAX_MESSAGES` | `15` | Immediate flush cap for buffered messages per chat |
| `AI_TWIN_DEBOUNCE_SECS` | `4` | Burst debounce window (s) per `(chat_id, user_id)` |
| `AI_TWIN_OFFLINE_DELAY_SECS` | `120` | Grace period (s) after disconnect before offline AutoReply fires |
| `AI_TWIN_BURST_DELAY_MS` | `1800` | Natural typing pause (ms) between consecutive multi-bubble AutoReplies |

---

## Testing & Verification

- **All workspace Rust tests (unit + live PostgreSQL integration tests):**
  ```bash
  nix develop -c cargo nextest run --workspace --run-ignored all
  ```
- **Offline Nix sandbox check** (`clippy --deny warnings`, `fmt`, `toml-fmt`, `doc`, `deny`, `audit`, `hakari`, `nextest`):
  ```bash
  nix flake check
  ```
- **Live OpenRouter E2E smoke & 6-scenario AI evaluator** (requires running server with `AI_ENABLED=true`):
  ```bash
  ./scripts/smoke_ai.sh
  ./scripts/eval_ai.sh
  ```
- **After modifying SQL migrations or `sqlx::query*!` macros:**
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

For Flutter client features, platform run instructions (Linux, Windows, Android), and FRB codegen, see [`app/README.md`](app/README.md).
