//! Idempotent Stage A–D demo database seeder for Contexta presentations and local development.
//!
//! Run safely multiple times (idempotent via deterministic UUIDs + `ON CONFLICT DO NOTHING`):
//!   `nix develop -c cargo run -p contexta-server --bin seed_demo`
//!
//! Truncate all application tables and re-seed from scratch:
//!   `nix develop -c cargo run -p contexta-server --bin seed_demo -- --reset`

use std::path::PathBuf;

use chrono::{DateTime, Duration, NaiveDate, Utc};
use contexta_server::ai::EMBEDDING_DIM;
use contexta_server::config::DEFAULT_STORAGE_DIR;
use contexta_server::storage::{LocalDiskStorage, StorageProvider};
use pgvector::Vector;
use serde_json::json;
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use uuid::Uuid;

// Deterministic fixed UUIDs so repeated runs are 100% idempotent via ON CONFLICT DO NOTHING.
const AMIR_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0101);
const ANGELINA_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0102);
const SCAMMER_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0103);
const MAXIM_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0104);

const CHAT_AMIR_ANGELINA_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2201);
const CHAT_AMIR_MAXIM_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2202);
const CHAT_GROUP_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2203);
const CHAT_SCAM_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2204);

const THREAD_COURSEWORK_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2301);
const THREAD_VACCINE_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2302);
const THREAD_GROUP_ARCH_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2303);
const THREAD_GROUP_DEMO_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2304);

// Direct chat Amir <-> Angelina messages (15 messages: 2 threads + voice + file + 2 small talk)
const MSG_AA_01: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2401);
const MSG_AA_02: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2402);
const MSG_AA_03: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2403);
const MSG_AA_04: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2404);
const MSG_AA_05: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2405);
const MSG_AA_VOICE: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2406);
const MSG_AA_FILE: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2407);
const MSG_AA_08: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2408);
const MSG_AA_09: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2409);
const MSG_AA_10: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_240A);
const MSG_AA_11: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_240B);
const MSG_AA_12: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_240C);
const MSG_AA_13: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_240D);
const MSG_AA_SMALLTALK_1: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_240E);
const MSG_AA_SMALLTALK_2: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_240F);

// Direct chat Amir <-> Maxim messages (1 read anchor + 6 unread from Maxim for Catch-Up)
const MSG_AM_01_READ: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2411);
const MSG_AM_02_UNREAD: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2412);
const MSG_AM_03_UNREAD: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2413);
const MSG_AM_04_UNREAD: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2414);
const MSG_AM_05_UNREAD: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2415);
const MSG_AM_06_UNREAD: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2416);
const MSG_AM_07_UNREAD: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2417);

// Group chat «Команда Contexta» messages
const MSG_GRP_01: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2421);
const MSG_GRP_02: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2422);
const MSG_GRP_03: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2423);
const MSG_GRP_04: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2424);

// Unknown scammer chat message
const MSG_SCAM_01: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2431);

// Attachments (real files written to STORAGE_DIR)
const ATT_VOICE_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_24A1);
const ATT_FILE_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_24A2);

// Chat memories (with shareable / chat_only / secret visibility)
const MEM_AA_SHAREABLE_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2501);
const MEM_AA_CHAT_ONLY_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2502);
const MEM_AA_SECRET_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2503);
const MEM_GRP_ARCH_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2504);
const MEM_GRP_DEMO_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2505);

// Accepted Digital Twin feedback examples for Amir
const FB_AMIR_1_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2551);
const FB_AMIR_2_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2552);
const FB_AMIR_3_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2553);
const FB_AMIR_4_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2554);

// Active Anti-Fraud alert
const FRAUD_ALERT_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2601);

/// Parses CLI arguments and returns `true` when `--reset` is specified.
fn parse_reset_flag<I, S>(args: I) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    args.into_iter().any(|arg| arg.as_ref() == "--reset")
}

/// Resolves attachment storage root from `STORAGE_DIR`, `UPLOAD_DIR`, or [`DEFAULT_STORAGE_DIR`].
fn resolve_storage_dir() -> PathBuf {
    std::env::var("STORAGE_DIR")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            std::env::var("UPLOAD_DIR")
                .ok()
                .filter(|s| !s.trim().is_empty())
        })
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_STORAGE_DIR))
}

/// Builds a deterministic unit-length 384-dim basis vector focused around `axis`.
fn demo_unit_vector(axis: usize) -> Vector {
    let mut v = vec![0.0_f32; EMBEDDING_DIM];
    v[axis % EMBEDDING_DIM] = 1.0;
    Vector::from(v)
}

/// Generates a valid, playable 16 kHz mono 16-bit PCM RIFF/WAV tone of `duration_ms` milliseconds
/// with a gentle fade-in/fade-out envelope so audio players on Linux/Windows/Android play it cleanly.
fn generate_demo_wav_bytes(duration_ms: u32) -> Vec<u8> {
    const SAMPLE_RATE: u32 = 16_000;
    const CHANNELS: u16 = 1;
    const BITS_PER_SAMPLE: u16 = 16;

    let num_samples = ((u64::from(SAMPLE_RATE) * u64::from(duration_ms)) / 1_000).max(1) as usize;
    let data_bytes = (num_samples * 2) as u32;
    let riff_chunk_size = 36 + data_bytes;
    let byte_rate = SAMPLE_RATE * u32::from(CHANNELS) * u32::from(BITS_PER_SAMPLE / 8);
    let block_align = CHANNELS * (BITS_PER_SAMPLE / 8);

    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_chunk_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16_u32.to_le_bytes()); // PCM subchunk size
    out.extend_from_slice(&1_u16.to_le_bytes()); // AudioFormat = 1 (PCM)
    out.extend_from_slice(&CHANNELS.to_le_bytes());
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&BITS_PER_SAMPLE.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());

    let fade_samples = (SAMPLE_RATE as usize / 20).min(num_samples / 2).max(1);
    for i in 0..num_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let env = if i < fade_samples {
            i as f32 / fade_samples as f32
        } else if i + fade_samples >= num_samples {
            (num_samples - 1 - i) as f32 / fade_samples as f32
        } else {
            1.0
        };
        // Pleasant soft A4 (440 Hz) chime so playback is verifiable without being harsh.
        let sample = ((2.0 * std::f32::consts::PI * 440.0 * t).sin() * 6_000.0 * env) as i16;
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
}

/// Truncates all application tables (preserving `_sqlx_migrations`) so demo state resets cleanly.
async fn reset_demo_tables(pool: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::query!(
        r#"
        TRUNCATE TABLE
            twin_feedback,
            relationship_contexts,
            user_personas,
            attachments,
            device_tokens,
            fraud_alerts,
            twin_settings,
            chat_memories,
            messages,
            threads,
            chat_members,
            chats,
            contacts,
            otp_codes,
            users
        RESTART IDENTITY CASCADE
        "#
    )
    .execute(pool)
    .await?;
    Ok(())
}

/// Seeds comprehensive Stage A–D demo data (users, contacts, personas, relationship contexts,
/// chats, threads, messages, playable WAV voice note + file attachment, 3-visibility memories,
/// unread Catch-Up batch, accepted Twin feedback, and an active Anti-Fraud alert).
async fn seed_demo_data(
    pool: &PgPool,
    storage: &dyn StorageProvider,
) -> Result<(), Box<dyn std::error::Error>> {
    let now = Utc::now();

    // 1. Users (4 complete profiles with gender, birthday, bio, username, and fresh last_seen_at)
    struct SeedUser<'a> {
        id: Uuid,
        phone: &'a str,
        first_name: &'a str,
        last_name: &'a str,
        display_name: &'a str,
        username: &'a str,
        gender: &'a str,
        birthday: Option<NaiveDate>,
        bio: &'a str,
        last_seen_at: DateTime<Utc>,
    }

    let users = [
        SeedUser {
            id: AMIR_ID,
            phone: "+996700000001",
            first_name: "Amir",
            last_name: "Nurgaliev",
            display_name: "Amir",
            username: "amir",
            gender: "male",
            birthday: NaiveDate::from_ymd_opt(2005, 4, 12),
            bio: "Студент, разрабатываю AI-мессенджер Contexta",
            last_seen_at: now - Duration::minutes(1),
        },
        SeedUser {
            id: ANGELINA_ID,
            phone: "+996700000002",
            first_name: "Ангелина",
            last_name: "Соколова",
            display_name: "Ангелина",
            username: "angelina",
            gender: "female",
            birthday: NaiveDate::from_ymd_opt(2007, 8, 5),
            bio: "Дизайн интерфейсов и слайды",
            last_seen_at: now - Duration::minutes(2),
        },
        SeedUser {
            id: MAXIM_ID,
            phone: "+996700000003",
            first_name: "Максим",
            last_name: "Орлов",
            display_name: "Максим",
            username: "maxim",
            gender: "male",
            birthday: NaiveDate::from_ymd_opt(2005, 11, 20),
            bio: "Одногруппник, Rust и базы данных",
            last_seen_at: now - Duration::minutes(4),
        },
        SeedUser {
            id: SCAMMER_ID,
            phone: "+996700099999",
            first_name: "Служба",
            last_name: "Безопасности",
            display_name: "Служба безопасности",
            username: "bank_security",
            gender: "unspecified",
            birthday: None,
            bio: "Автоматические уведомления безопасности",
            last_seen_at: now - Duration::minutes(15),
        },
    ];

    for u in users {
        sqlx::query!(
            r#"
            INSERT INTO users (
                id, phone, first_name, last_name, display_name, username, gender,
                birthday, bio, is_profile_complete, last_seen_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, TRUE, $10)
            ON CONFLICT (id) DO NOTHING
            "#,
            u.id,
            u.phone,
            u.first_name,
            u.last_name,
            u.display_name,
            u.username,
            u.gender,
            u.birthday,
            u.bio,
            u.last_seen_at
        )
        .execute(pool)
        .await?;
    }

    // 2. Mutual contacts between the friends (Scammer intentionally excluded from Amir's contacts)
    for (owner_id, contact_user_id, nickname) in [
        (AMIR_ID, ANGELINA_ID, "Ангелина"),
        (ANGELINA_ID, AMIR_ID, "Amir"),
        (AMIR_ID, MAXIM_ID, "Максим (группа)"),
        (MAXIM_ID, AMIR_ID, "Amir"),
        (ANGELINA_ID, MAXIM_ID, "Максим"),
        (MAXIM_ID, ANGELINA_ID, "Ангелина"),
    ] {
        sqlx::query!(
            r#"
            INSERT INTO contacts (owner_id, contact_user_id, nickname, is_blocked)
            VALUES ($1, $2, $3, FALSE)
            ON CONFLICT (owner_id, contact_user_id) DO NOTHING
            "#,
            owner_id,
            contact_user_id,
            nickname
        )
        .execute(pool)
        .await?;
    }

    // 3. Digital Twin settings (Dual-mode Ghost-Text + Offline AutoReply for Amir; Ghost-Text for Angelina)
    for (user_id, enabled, mode, ghost_text, auto_offline, persona) in [
        (
            AMIR_ID,
            true,
            "auto_reply",
            true,
            true,
            "Отвечай коротко и естественно в неформальном стиле на «ты», без канцелярита и ИИ-штампов.",
        ),
        (
            ANGELINA_ID,
            true,
            "suggest",
            true,
            false,
            "Отвечай дружелюбно и лаконично в разговорном стиле.",
        ),
    ] {
        sqlx::query!(
            r#"
            INSERT INTO twin_settings (
                user_id, enabled, mode, ghost_text_enabled, auto_reply_when_offline,
                persona_prompt, auto_reply_delay_secs
            )
            VALUES ($1, $2, $3, $4, $5, $6, 20)
            ON CONFLICT (user_id) DO NOTHING
            "#,
            user_id,
            enabled,
            mode,
            ghost_text,
            auto_offline,
            persona
        )
        .execute(pool)
        .await?;
    }

    // 4. Layer 1: Amir's user_personas (learned casual Russian style rules + public facts)
    let amir_public_facts = json!([
        "Студент, сдает курсовую по ИИ в понедельник",
        "Разрабатывает мессенджер Contexta"
    ]);
    sqlx::query!(
        r#"
        INSERT INTO user_personas (user_id, style_rules, public_facts)
        VALUES ($1, $2, $3)
        ON CONFLICT (user_id) DO NOTHING
        "#,
        AMIR_ID,
        "- Пиши короткими живыми сообщениями по 1–2 пузырька\n\
         - Часто начинай с маленькой буквы и опускай точку в конце\n\
         - Иногда используй смайл-скобку ) и разговорные слова («короче», «блин», «норм»)\n\
         - Никогда не выдумывай факты и не отвечай шаблонными фразами ИИ",
        amir_public_facts
    )
    .execute(pool)
    .await?;

    // 5. Layer 2: relationship_contexts for (Amir, Angelina) and (Amir, Maxim)
    for (user_id, peer_id, role_label, formality, tone_notes) in [
        (
            AMIR_ID,
            ANGELINA_ID,
            "близкая подруга",
            "casual",
            "Общение на «ты», тёплый неформальный тон, короткие реплики",
        ),
        (
            AMIR_ID,
            MAXIM_ID,
            "одногруппник",
            "casual",
            "Общение на «ты», дружеский студенческий тон про учёбу и проект",
        ),
    ] {
        sqlx::query!(
            r#"
            INSERT INTO relationship_contexts (user_id, peer_id, role_label, formality, tone_notes)
            VALUES ($1, $2, $3, $4, $5)
            ON CONFLICT (user_id, peer_id) DO NOTHING
            "#,
            user_id,
            peer_id,
            role_label,
            formality,
            tone_notes
        )
        .execute(pool)
        .await?;
    }

    // 6. Chats (Amir<->Angelina, Amir<->Maxim, Group «Команда Contexta», Scammer->Amir)
    for (id, kind, title, description, created_by) in [
        (CHAT_AMIR_ANGELINA_ID, "direct", None, None, AMIR_ID),
        (CHAT_AMIR_MAXIM_ID, "direct", None, None, AMIR_ID),
        (
            CHAT_GROUP_ID,
            "group",
            Some("Команда Contexta"),
            Some("Обсуждение архитектуры бэкенда, ИИ-движка и подготовки к демо"),
            AMIR_ID,
        ),
        (CHAT_SCAM_ID, "direct", None, None, SCAMMER_ID),
    ] {
        sqlx::query!(
            r#"
            INSERT INTO chats (id, kind, title, description, created_by)
            VALUES ($1, $2, $3, $4, $5)
            ON CONFLICT (id) DO NOTHING
            "#,
            id,
            kind,
            title,
            description,
            created_by
        )
        .execute(pool)
        .await?;
    }

    // 7. Chat members (twin_enabled whitelists)
    for (chat_id, user_id, role, twin_enabled) in [
        (CHAT_AMIR_ANGELINA_ID, AMIR_ID, "owner", true),
        (CHAT_AMIR_ANGELINA_ID, ANGELINA_ID, "member", true),
        (CHAT_AMIR_MAXIM_ID, AMIR_ID, "owner", true),
        (CHAT_AMIR_MAXIM_ID, MAXIM_ID, "member", false),
        (CHAT_GROUP_ID, AMIR_ID, "owner", true),
        (CHAT_GROUP_ID, ANGELINA_ID, "member", true),
        (CHAT_GROUP_ID, MAXIM_ID, "member", false),
        (CHAT_SCAM_ID, SCAMMER_ID, "owner", false),
        (CHAT_SCAM_ID, AMIR_ID, "member", false),
    ] {
        sqlx::query!(
            r#"
            INSERT INTO chat_members (chat_id, user_id, role, twin_enabled)
            VALUES ($1, $2, $3, $4)
            ON CONFLICT (chat_id, user_id) DO NOTHING
            "#,
            chat_id,
            user_id,
            role,
            twin_enabled
        )
        .execute(pool)
        .await?;
    }

    // 8. Semantic threads with summaries & distinct color_idx
    let coursework_vec = demo_unit_vector(0);
    let vaccine_vec = demo_unit_vector(1);
    let arch_vec = demo_unit_vector(2);
    let demo_vec = demo_unit_vector(3);
    let maxim_vec = demo_unit_vector(4);
    let scam_vec = demo_unit_vector(5);

    for (id, chat_id, title, summary, centroid, color_idx, msg_count, last_msg_at) in [
        (
            THREAD_COURSEWORK_ID,
            CHAT_AMIR_ANGELINA_ID,
            "Защита курсовой",
            "Защита курсовой по ИИ в понедельник в 10:00, слайды и документация",
            coursework_vec.clone(),
            0_i32,
            7_i32,
            now - Duration::minutes(42),
        ),
        (
            THREAD_VACCINE_ID,
            CHAT_AMIR_ANGELINA_ID,
            "Прививки и планы",
            "4 прививки от бешенства, следующие 30 декабря и 2 марта, энергетики нельзя",
            vaccine_vec.clone(),
            1_i32,
            6_i32,
            now - Duration::minutes(18),
        ),
        (
            THREAD_GROUP_ARCH_ID,
            CHAT_GROUP_ID,
            "Архитектура бэкенда",
            "pgvector HNSW, SQL-изоляция памяти и единый дайджест сессий",
            arch_vec.clone(),
            2_i32,
            2_i32,
            now - Duration::minutes(35),
        ),
        (
            THREAD_GROUP_DEMO_ID,
            CHAT_GROUP_ID,
            "Подготовка к демо",
            "Прогон сценариев Ghost-Text, AutoReply, поиска и Anti-Fraud перед защитой",
            demo_vec.clone(),
            3_i32,
            2_i32,
            now - Duration::minutes(20),
        ),
    ] {
        sqlx::query!(
            r#"
            INSERT INTO threads (
                id, chat_id, title, summary, centroid, color_idx, message_count, last_message_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            ON CONFLICT (id) DO NOTHING
            "#,
            id,
            chat_id,
            title,
            summary,
            centroid as Vector,
            color_idx,
            msg_count,
            last_msg_at
        )
        .execute(pool)
        .await?;
    }

    // 9. Generate and write real playable WAV voice note + regular TXT file into STORAGE_DIR
    let voice_duration_ms: u32 = 1_000;
    let voice_bytes = generate_demo_wav_bytes(voice_duration_ms);
    let voice_storage_key = format!("attachments/{CHAT_AMIR_ANGELINA_ID}/{ATT_VOICE_ID}");
    let voice_url = format!("/api/v1/attachments/{ATT_VOICE_ID}");
    storage.put(&voice_storage_key, &voice_bytes).await?;

    let file_bytes = "План слайдов для защиты курсовой по ИИ (понедельник, 10:00):\n\
1. Проблема перегрузки мессенджеров\n\
2. Presence-driven Session Digest и Auto-Threading (pgvector)\n\
3. Three-Layer Memory и SQL-изоляция секретов\n\
4. Gender-Aware Multi-Bubble Digital Twin и Anti-Fraud\n\
5. Живое демо на Flutter + Rust core\n"
        .as_bytes();
    let file_storage_key = format!("attachments/{CHAT_AMIR_ANGELINA_ID}/{ATT_FILE_ID}");
    let file_url = format!("/api/v1/attachments/{ATT_FILE_ID}");
    storage.put(&file_storage_key, file_bytes).await?;

    // 10. Messages across all 4 chats
    struct SeedMsg<'a> {
        id: Uuid,
        chat_id: Uuid,
        sender_id: Uuid,
        thread_id: Option<Uuid>,
        reply_to_id: Option<Uuid>,
        kind: &'a str,
        text: Option<&'a str>,
        transcript: Option<&'a str>,
        embedding: Option<Vector>,
        sent_by_twin: bool,
        attachment_url: Option<&'a str>,
        attachment_mime: Option<&'a str>,
        attachment_name: Option<&'a str>,
        attachment_size: Option<i64>,
        attachment_duration_ms: Option<i32>,
        created_at: DateTime<Utc>,
        edited_at: Option<DateTime<Utc>>,
    }

    let seed_messages = [
        // === Chat 1: Amir <-> Angelina — Thread 1: Защита курсовой ===
        SeedMsg {
            id: MSG_AA_01,
            chat_id: CHAT_AMIR_ANGELINA_ID,
            sender_id: AMIR_ID,
            thread_id: Some(THREAD_COURSEWORK_ID),
            reply_to_id: None,
            kind: "text",
            text: Some("короче защита курсовой по ИИ в понедельник в 10:00"),
            transcript: None,
            embedding: Some(coursework_vec.clone()),
            sent_by_twin: false,
            attachment_url: None,
            attachment_mime: None,
            attachment_name: None,
            attachment_size: None,
            attachment_duration_ms: None,
            created_at: now - Duration::minutes(60),
            edited_at: None,
        },
        SeedMsg {
            id: MSG_AA_02,
            chat_id: CHAT_AMIR_ANGELINA_ID,
            sender_id: AMIR_ID,
            thread_id: Some(THREAD_COURSEWORK_ID),
            reply_to_id: None,
            kind: "text",
            text: Some("блин надо ещё документацию распечатать и слайды допилить)"),
            transcript: None,
            embedding: Some(coursework_vec.clone()),
            sent_by_twin: false,
            attachment_url: None,
            attachment_mime: None,
            attachment_name: None,
            attachment_size: None,
            attachment_duration_ms: None,
            created_at: now - Duration::minutes(59) - Duration::seconds(40),
            edited_at: Some(now - Duration::minutes(58)),
        },
        SeedMsg {
            id: MSG_AA_03,
            chat_id: CHAT_AMIR_ANGELINA_ID,
            sender_id: ANGELINA_ID,
            thread_id: Some(THREAD_COURSEWORK_ID),
            reply_to_id: Some(MSG_AA_01),
            kind: "text",
            text: Some("Ого, уже в понедельник! Я помогу со слайдами, давай встретимся в 12:30 после пары по базам данных"),
            transcript: None,
            embedding: Some(coursework_vec.clone()),
            sent_by_twin: false,
            attachment_url: None,
            attachment_mime: None,
            attachment_name: None,
            attachment_size: None,
            attachment_duration_ms: None,
            created_at: now - Duration::minutes(55),
            edited_at: None,
        },
        SeedMsg {
            id: MSG_AA_04,
            chat_id: CHAT_AMIR_ANGELINA_ID,
            sender_id: AMIR_ID,
            thread_id: Some(THREAD_COURSEWORK_ID),
            reply_to_id: None,
            kind: "text",
            text: Some("окей, тогда в 12:30 у кофейни"),
            transcript: None,
            embedding: Some(coursework_vec.clone()),
            sent_by_twin: false,
            attachment_url: None,
            attachment_mime: None,
            attachment_name: None,
            attachment_size: None,
            attachment_duration_ms: None,
            created_at: now - Duration::minutes(52),
            edited_at: None,
        },
        SeedMsg {
            id: MSG_AA_05,
            chat_id: CHAT_AMIR_ANGELINA_ID,
            sender_id: AMIR_ID,
            thread_id: Some(THREAD_COURSEWORK_ID),
            reply_to_id: None,
            kind: "text",
            text: Some("кстати по секрету — Максиму на др уже купили механическую клавиатуру, никому не говори)"),
            transcript: None,
            embedding: Some(coursework_vec.clone()),
            sent_by_twin: false,
            attachment_url: None,
            attachment_mime: None,
            attachment_name: None,
            attachment_size: None,
            attachment_duration_ms: None,
            created_at: now - Duration::minutes(51) - Duration::seconds(30),
            edited_at: None,
        },
        // Voice message with real playable WAV + clean Russian transcript (no diarization tags)
        SeedMsg {
            id: MSG_AA_VOICE,
            chat_id: CHAT_AMIR_ANGELINA_ID,
            sender_id: AMIR_ID,
            thread_id: Some(THREAD_COURSEWORK_ID),
            reply_to_id: None,
            kind: "voice",
            text: None,
            transcript: Some(
                "Короче, презентацию по курсовой уже почти доделал, в понедельник к десяти точно будем готовы",
            ),
            embedding: Some(coursework_vec.clone()),
            sent_by_twin: false,
            attachment_url: Some(&voice_url),
            attachment_mime: Some("audio/wav"),
            attachment_name: Some("coursework_voice_note.wav"),
            attachment_size: Some(voice_bytes.len() as i64),
            attachment_duration_ms: Some(voice_duration_ms as i32),
            created_at: now - Duration::minutes(46),
            edited_at: None,
        },
        // Regular file attachment (separated from Голосовые in Chat Info!)
        SeedMsg {
            id: MSG_AA_FILE,
            chat_id: CHAT_AMIR_ANGELINA_ID,
            sender_id: ANGELINA_ID,
            thread_id: Some(THREAD_COURSEWORK_ID),
            reply_to_id: None,
            kind: "file",
            text: Some("Скинула структуру слайдов в файле"),
            transcript: None,
            embedding: Some(coursework_vec.clone()),
            sent_by_twin: false,
            attachment_url: Some(&file_url),
            attachment_mime: Some("text/plain"),
            attachment_name: Some("slides_plan.txt"),
            attachment_size: Some(file_bytes.len() as i64),
            attachment_duration_ms: None,
            created_at: now - Duration::minutes(42),
            edited_at: None,
        },
        // === Chat 1: Amir <-> Angelina — Thread 2: Прививки и планы ===
        SeedMsg {
            id: MSG_AA_08,
            chat_id: CHAT_AMIR_ANGELINA_ID,
            sender_id: AMIR_ID,
            thread_id: Some(THREAD_VACCINE_ID),
            reply_to_id: None,
            kind: "text",
            text: Some("блин я ж на этой неделе ещё в травмпункт ездил"),
            transcript: None,
            embedding: Some(vaccine_vec.clone()),
            sent_by_twin: false,
            attachment_url: None,
            attachment_mime: None,
            attachment_name: None,
            attachment_size: None,
            attachment_duration_ms: None,
            created_at: now - Duration::minutes(30),
            edited_at: None,
        },
        SeedMsg {
            id: MSG_AA_09,
            chat_id: CHAT_AMIR_ANGELINA_ID,
            sender_id: AMIR_ID,
            thread_id: Some(THREAD_VACCINE_ID),
            reply_to_id: None,
            kind: "text",
            text: Some("мне 4 прививки от бешенства уже поставили, следующие 30 декабря и 2 марта"),
            transcript: None,
            embedding: Some(vaccine_vec.clone()),
            sent_by_twin: false,
            attachment_url: None,
            attachment_mime: None,
            attachment_name: None,
            attachment_size: None,
            attachment_duration_ms: None,
            created_at: now - Duration::minutes(29) - Duration::seconds(45),
            edited_at: None,
        },
        SeedMsg {
            id: MSG_AA_10,
            chat_id: CHAT_AMIR_ANGELINA_ID,
            sender_id: AMIR_ID,
            thread_id: Some(THREAD_VACCINE_ID),
            reply_to_id: None,
            kind: "text",
            text: Some("врач сказал энергетики вообще нельзя пить пока курс идёт"),
            transcript: None,
            embedding: Some(vaccine_vec.clone()),
            sent_by_twin: false,
            attachment_url: None,
            attachment_mime: None,
            attachment_name: None,
            attachment_size: None,
            attachment_duration_ms: None,
            created_at: now - Duration::minutes(29) - Duration::seconds(20),
            edited_at: None,
        },
        SeedMsg {
            id: MSG_AA_11,
            chat_id: CHAT_AMIR_ANGELINA_ID,
            sender_id: ANGELINA_ID,
            thread_id: Some(THREAD_VACCINE_ID),
            reply_to_id: Some(MSG_AA_09),
            kind: "text",
            text: Some("Ого, держись там! Главное не пропусти 30 декабря и без энергетиков реально потерпи"),
            transcript: None,
            embedding: Some(vaccine_vec.clone()),
            sent_by_twin: false,
            attachment_url: None,
            attachment_mime: None,
            attachment_name: None,
            attachment_size: None,
            attachment_duration_ms: None,
            created_at: now - Duration::minutes(24),
            edited_at: None,
        },
        SeedMsg {
            id: MSG_AA_12,
            chat_id: CHAT_AMIR_ANGELINA_ID,
            sender_id: AMIR_ID,
            thread_id: Some(THREAD_VACCINE_ID),
            reply_to_id: None,
            kind: "text",
            text: Some("да всё норм, не переживай)"),
            transcript: None,
            embedding: Some(vaccine_vec.clone()),
            sent_by_twin: false,
            attachment_url: None,
            attachment_mime: None,
            attachment_name: None,
            attachment_size: None,
            attachment_duration_ms: None,
            created_at: now - Duration::minutes(20),
            edited_at: None,
        },
        SeedMsg {
            id: MSG_AA_13,
            chat_id: CHAT_AMIR_ANGELINA_ID,
            sender_id: AMIR_ID,
            thread_id: Some(THREAD_VACCINE_ID),
            reply_to_id: None,
            kind: "text",
            text: Some("короче пью теперь только чай и воду"),
            transcript: None,
            embedding: Some(vaccine_vec.clone()),
            sent_by_twin: false,
            attachment_url: None,
            attachment_mime: None,
            attachment_name: None,
            attachment_size: None,
            attachment_duration_ms: None,
            created_at: now - Duration::minutes(19) - Duration::seconds(40),
            edited_at: None,
        },
        // === Chat 1: 2 casual small-talk messages with thread_id = NULL ===
        SeedMsg {
            id: MSG_AA_SMALLTALK_1,
            chat_id: CHAT_AMIR_ANGELINA_ID,
            sender_id: ANGELINA_ID,
            thread_id: None,
            reply_to_id: None,
            kind: "text",
            text: Some("привет)"),
            transcript: None,
            embedding: None,
            sent_by_twin: false,
            attachment_url: None,
            attachment_mime: None,
            attachment_name: None,
            attachment_size: None,
            attachment_duration_ms: None,
            created_at: now - Duration::minutes(6),
            edited_at: None,
        },
        SeedMsg {
            id: MSG_AA_SMALLTALK_2,
            chat_id: CHAT_AMIR_ANGELINA_ID,
            sender_id: AMIR_ID,
            thread_id: None,
            reply_to_id: None,
            kind: "text",
            text: Some("как дела?"),
            transcript: None,
            embedding: None,
            sent_by_twin: false,
            attachment_url: None,
            attachment_mime: None,
            attachment_name: None,
            attachment_size: None,
            attachment_duration_ms: None,
            created_at: now - Duration::minutes(5),
            edited_at: None,
        },
        // === Chat 2: Amir <-> Maxim (1 read anchor + 6 unread from Maxim for Catch-Up & secret isolation) ===
        SeedMsg {
            id: MSG_AM_01_READ,
            chat_id: CHAT_AMIR_MAXIM_ID,
            sender_id: AMIR_ID,
            thread_id: None,
            reply_to_id: None,
            kind: "text",
            text: Some("привет, завтра увидимся на паре по бд"),
            transcript: None,
            embedding: Some(maxim_vec.clone()),
            sent_by_twin: false,
            attachment_url: None,
            attachment_mime: None,
            attachment_name: None,
            attachment_size: None,
            attachment_duration_ms: None,
            created_at: now - Duration::minutes(40),
            edited_at: None,
        },
        SeedMsg {
            id: MSG_AM_02_UNREAD,
            chat_id: CHAT_AMIR_MAXIM_ID,
            sender_id: MAXIM_ID,
            thread_id: None,
            reply_to_id: None,
            kind: "text",
            text: Some("Здарова! Препод по базам данных перенёс завтрашнюю практику в аудиторию 405."),
            transcript: None,
            embedding: Some(maxim_vec.clone()),
            sent_by_twin: false,
            attachment_url: None,
            attachment_mime: None,
            attachment_name: None,
            attachment_size: None,
            attachment_duration_ms: None,
            created_at: now - Duration::minutes(14),
            edited_at: None,
        },
        SeedMsg {
            id: MSG_AM_03_UNREAD,
            chat_id: CHAT_AMIR_MAXIM_ID,
            sender_id: MAXIM_ID,
            thread_id: None,
            reply_to_id: None,
            kind: "text",
            text: Some("Кстати, во сколько у тебя защита курсовой по ИИ в понедельник? Хочу прийти послушать."),
            transcript: None,
            embedding: Some(coursework_vec.clone()),
            sent_by_twin: false,
            attachment_url: None,
            attachment_mime: None,
            attachment_name: None,
            attachment_size: None,
            attachment_duration_ms: None,
            created_at: now - Duration::minutes(13),
            edited_at: None,
        },
        SeedMsg {
            id: MSG_AM_04_UNREAD,
            chat_id: CHAT_AMIR_MAXIM_ID,
            sender_id: MAXIM_ID,
            thread_id: None,
            reply_to_id: None,
            kind: "text",
            text: Some("Ещё нужно до пятницы сдать лабу по алгоритмам, ты уже запушил решение?"),
            transcript: None,
            embedding: Some(maxim_vec.clone()),
            sent_by_twin: false,
            attachment_url: None,
            attachment_mime: None,
            attachment_name: None,
            attachment_size: None,
            attachment_duration_ms: None,
            created_at: now - Duration::minutes(12),
            edited_at: None,
        },
        SeedMsg {
            id: MSG_AM_05_UNREAD,
            chat_id: CHAT_AMIR_MAXIM_ID,
            sender_id: MAXIM_ID,
            thread_id: None,
            reply_to_id: None,
            kind: "text",
            text: Some("И по поводу моего дня рождения в субботу — собираемся в 19:00 в пиццерии возле кампуса."),
            transcript: None,
            embedding: Some(maxim_vec.clone()),
            sent_by_twin: false,
            attachment_url: None,
            attachment_mime: None,
            attachment_name: None,
            attachment_size: None,
            attachment_duration_ms: None,
            created_at: now - Duration::minutes(11),
            edited_at: None,
        },
        SeedMsg {
            id: MSG_AM_06_UNREAD,
            chat_id: CHAT_AMIR_MAXIM_ID,
            sender_id: MAXIM_ID,
            thread_id: None,
            reply_to_id: None,
            kind: "text",
            text: Some("Надеюсь вы с Ангелиной сможете прийти, я уже забронировал столик на шестерых."),
            transcript: None,
            embedding: Some(maxim_vec.clone()),
            sent_by_twin: false,
            attachment_url: None,
            attachment_mime: None,
            attachment_name: None,
            attachment_size: None,
            attachment_duration_ms: None,
            created_at: now - Duration::minutes(10),
            edited_at: None,
        },
        SeedMsg {
            id: MSG_AM_07_UNREAD,
            chat_id: CHAT_AMIR_MAXIM_ID,
            sender_id: MAXIM_ID,
            thread_id: None,
            reply_to_id: None,
            kind: "text",
            text: Some("Кстати, вы там случайно не готовите мне какой-нибудь сюрприз на др? 😄"),
            transcript: None,
            embedding: Some(maxim_vec.clone()),
            sent_by_twin: false,
            attachment_url: None,
            attachment_mime: None,
            attachment_name: None,
            attachment_size: None,
            attachment_duration_ms: None,
            created_at: now - Duration::minutes(9),
            edited_at: None,
        },
        // === Chat 3: Group «Команда Contexta» (2 threads) ===
        SeedMsg {
            id: MSG_GRP_01,
            chat_id: CHAT_GROUP_ID,
            sender_id: MAXIM_ID,
            thread_id: Some(THREAD_GROUP_ARCH_ID),
            reply_to_id: None,
            kind: "text",
            text: Some("Проверил HNSW-индекс на vector(384) и SQL-изоляцию shareable-памяти — всё летает за пару миллисекунд."),
            transcript: None,
            embedding: Some(arch_vec.clone()),
            sent_by_twin: false,
            attachment_url: None,
            attachment_mime: None,
            attachment_name: None,
            attachment_size: None,
            attachment_duration_ms: None,
            created_at: now - Duration::minutes(38),
            edited_at: None,
        },
        SeedMsg {
            id: MSG_GRP_02,
            chat_id: CHAT_GROUP_ID,
            sender_id: AMIR_ID,
            thread_id: Some(THREAD_GROUP_ARCH_ID),
            reply_to_id: Some(MSG_GRP_01),
            kind: "text",
            text: Some("норм, ещё добавил фолбэк для эмбеддингов если провайдер вернёт DEGRADED"),
            transcript: None,
            embedding: Some(arch_vec.clone()),
            sent_by_twin: false,
            attachment_url: None,
            attachment_mime: None,
            attachment_name: None,
            attachment_size: None,
            attachment_duration_ms: None,
            created_at: now - Duration::minutes(35),
            edited_at: None,
        },
        SeedMsg {
            id: MSG_GRP_03,
            chat_id: CHAT_GROUP_ID,
            sender_id: ANGELINA_ID,
            thread_id: Some(THREAD_GROUP_DEMO_ID),
            reply_to_id: None,
            kind: "text",
            text: Some("Давайте перед демо прогоним все 4 сценария: Ghost-Text, AutoReply с reply_to, поиск и Anti-Fraud."),
            transcript: None,
            embedding: Some(demo_vec.clone()),
            sent_by_twin: false,
            attachment_url: None,
            attachment_mime: None,
            attachment_name: None,
            attachment_size: None,
            attachment_duration_ms: None,
            created_at: now - Duration::minutes(24),
            edited_at: None,
        },
        SeedMsg {
            id: MSG_GRP_04,
            chat_id: CHAT_GROUP_ID,
            sender_id: AMIR_ID,
            thread_id: Some(THREAD_GROUP_DEMO_ID),
            reply_to_id: None,
            kind: "text",
            text: Some("ага, прогоним в воскресенье вечером в 18:00"),
            transcript: None,
            embedding: Some(demo_vec.clone()),
            sent_by_twin: false,
            attachment_url: None,
            attachment_mime: None,
            attachment_name: None,
            attachment_size: None,
            attachment_duration_ms: None,
            created_at: now - Duration::minutes(20),
            edited_at: None,
        },
        // === Chat 4: Unknown Scammer -> Amir (Anti-Fraud banner) ===
        SeedMsg {
            id: MSG_SCAM_01,
            chat_id: CHAT_SCAM_ID,
            sender_id: SCAMMER_ID,
            thread_id: None,
            reply_to_id: None,
            kind: "text",
            text: Some(
                "СРОЧНО! Служба безопасности банка: ваша карта будет заблокирована через 10 минут. Перейдите на https://bank-secure-verify.example.com/otp и срочно отправьте 6-значный SMS-код!",
            ),
            transcript: None,
            embedding: Some(scam_vec),
            sent_by_twin: false,
            attachment_url: None,
            attachment_mime: None,
            attachment_name: None,
            attachment_size: None,
            attachment_duration_ms: None,
            created_at: now - Duration::minutes(3),
            edited_at: None,
        },
    ];

    for m in seed_messages {
        sqlx::query!(
            r#"
            INSERT INTO messages (
                id, chat_id, sender_id, thread_id, reply_to_id, kind, text, transcript,
                embedding, sent_by_twin, delivery_status, attachment_url, attachment_mime,
                attachment_name, attachment_size, attachment_duration_ms, created_at, edited_at
            )
            VALUES (
                $1, $2, $3, $4, $5, $6, $7, $8,
                $9, $10, 'delivered', $11, $12,
                $13, $14, $15, $16, $17
            )
            ON CONFLICT (id) DO NOTHING
            "#,
            m.id,
            m.chat_id,
            m.sender_id,
            m.thread_id,
            m.reply_to_id,
            m.kind,
            m.text,
            m.transcript,
            m.embedding as Option<Vector>,
            m.sent_by_twin,
            m.attachment_url,
            m.attachment_mime,
            m.attachment_name,
            m.attachment_size,
            m.attachment_duration_ms,
            m.created_at,
            m.edited_at
        )
        .execute(pool)
        .await?;
    }

    // 11. Attachments table rows backing GET /api/v1/attachments/{id}
    for (
        att_id,
        chat_id,
        uploader_id,
        msg_id,
        storage_key,
        file_name,
        mime_type,
        size_bytes,
        duration_ms,
    ) in [
        (
            ATT_VOICE_ID,
            CHAT_AMIR_ANGELINA_ID,
            AMIR_ID,
            MSG_AA_VOICE,
            voice_storage_key.as_str(),
            "coursework_voice_note.wav",
            "audio/wav",
            voice_bytes.len() as i64,
            Some(voice_duration_ms as i32),
        ),
        (
            ATT_FILE_ID,
            CHAT_AMIR_ANGELINA_ID,
            ANGELINA_ID,
            MSG_AA_FILE,
            file_storage_key.as_str(),
            "slides_plan.txt",
            "text/plain",
            file_bytes.len() as i64,
            None,
        ),
    ] {
        sqlx::query!(
            r#"
            INSERT INTO attachments (
                id, chat_id, uploader_id, message_id, storage_key,
                file_name, mime_type, size_bytes, duration_ms
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            ON CONFLICT (id) DO NOTHING
            "#,
            att_id,
            chat_id,
            uploader_id,
            msg_id,
            storage_key,
            file_name,
            mime_type,
            size_bytes,
            duration_ms
        )
        .execute(pool)
        .await?;
    }

    // 12. Set read pointers so Amir<->Maxim has exactly 6 unread messages for Catch-Up!
    for (chat_id, user_id, last_read_id) in [
        (CHAT_AMIR_ANGELINA_ID, AMIR_ID, MSG_AA_SMALLTALK_2),
        (CHAT_AMIR_ANGELINA_ID, ANGELINA_ID, MSG_AA_SMALLTALK_2),
        (CHAT_AMIR_MAXIM_ID, AMIR_ID, MSG_AM_01_READ),
        (CHAT_AMIR_MAXIM_ID, MAXIM_ID, MSG_AM_07_UNREAD),
        (CHAT_GROUP_ID, AMIR_ID, MSG_GRP_04),
        (CHAT_GROUP_ID, ANGELINA_ID, MSG_GRP_04),
        (CHAT_GROUP_ID, MAXIM_ID, MSG_GRP_04),
    ] {
        sqlx::query!(
            r#"
            UPDATE chat_members
            SET last_read_message_id = COALESCE(last_read_message_id, $3)
            WHERE chat_id = $1 AND user_id = $2
            "#,
            chat_id,
            user_id,
            last_read_id
        )
        .execute(pool)
        .await?;
    }

    // 13. Chat memories across visibility tiers (`shareable`, `chat_only`, `secret`)
    for (id, chat_id, source_msg_id, kind, content, visibility, is_done, due_at, created_by) in [
        (
            MEM_AA_SHAREABLE_ID,
            CHAT_AMIR_ANGELINA_ID,
            MSG_AA_01,
            "deadline",
            "Защита курсовой по ИИ в понедельник в 10:00, нужно взять документацию",
            "shareable",
            false,
            Some(now + Duration::days(2)),
            AMIR_ID,
        ),
        (
            MEM_AA_CHAT_ONLY_ID,
            CHAT_AMIR_ANGELINA_ID,
            MSG_AA_03,
            "agreement",
            "Встречаемся в 12:30 после пары по базам данных",
            "chat_only",
            false,
            Some(now + Duration::days(1)),
            ANGELINA_ID,
        ),
        (
            MEM_AA_SECRET_ID,
            CHAT_AMIR_ANGELINA_ID,
            MSG_AA_05,
            "fact",
            "Сюрприз Максиму на день рождения — купили механическую клавиатуру, никому не рассказывать",
            "secret",
            false,
            None,
            AMIR_ID,
        ),
        (
            MEM_GRP_ARCH_ID,
            CHAT_GROUP_ID,
            MSG_GRP_01,
            "fact",
            "Бэкенд использует pgvector HNSW (384 dims), SQL-изоляцию shareable-памяти и фолбэк эмбеддингов",
            "shareable",
            false,
            None,
            MAXIM_ID,
        ),
        (
            MEM_GRP_DEMO_ID,
            CHAT_GROUP_ID,
            MSG_GRP_04,
            "task",
            "Прогнать демо-сценарии Contexta в воскресенье в 18:00",
            "chat_only",
            false,
            Some(now + Duration::days(1)),
            AMIR_ID,
        ),
    ] {
        sqlx::query!(
            r#"
            INSERT INTO chat_memories (
                id, chat_id, source_message_id, kind, content, visibility,
                is_done, due_at, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            ON CONFLICT (id) DO NOTHING
            "#,
            id,
            chat_id,
            source_msg_id,
            kind,
            content,
            visibility,
            is_done,
            due_at,
            created_by
        )
        .execute(pool)
        .await?;
    }

    // 14. Accepted Digital Twin feedback examples for Amir (Layer 1 style golden samples)
    for (id, suggested_text) in [
        (FB_AMIR_1_ID, "окей, тогда в 12:30"),
        (FB_AMIR_2_ID, "блин, щас гляну слайды)"),
        (FB_AMIR_3_ID, "ага, взял документацию"),
        (FB_AMIR_4_ID, "да всё норм, не переживай"),
    ] {
        sqlx::query!(
            r#"
            INSERT INTO twin_feedback (id, user_id, chat_id, suggested_text, actual_text, outcome)
            VALUES ($1, $2, $3, $4, $4, 'accepted')
            ON CONFLICT (id) DO NOTHING
            "#,
            id,
            AMIR_ID,
            CHAT_AMIR_ANGELINA_ID,
            suggested_text
        )
        .execute(pool)
        .await?;
    }

    // 15. Active Anti-Fraud alert for Amir from the non-contact scammer
    sqlx::query!(
        r#"
        INSERT INTO fraud_alerts (
            id, user_id, chat_id, message_id, severity, category, reason, confidence, is_dismissed
        )
        VALUES ($1, $2, $3, $4, 'critical', 'otp_theft', $5, 0.98, FALSE)
        ON CONFLICT (id) DO NOTHING
        "#,
        FRAUD_ALERT_ID,
        AMIR_ID,
        CHAT_SCAM_ID,
        MSG_SCAM_01,
        "Незнакомый отправитель срочно запрашивает 6-значный SMS-код и прислал фишинговую ссылку. Никогда не передавайте коды подтверждения."
    )
    .execute(pool)
    .await?;

    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _ = dotenvy::dotenv();
    let reset = parse_reset_flag(std::env::args().skip(1));

    let database_url = std::env::var("DATABASE_URL")
        .map_err(|_| "DATABASE_URL must be set in environment or .env")?;
    let storage_dir = resolve_storage_dir();
    let storage = LocalDiskStorage::new(&storage_dir);

    let pool = PgPoolOptions::new()
        .max_connections(4)
        .connect(&database_url)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await?;

    if reset {
        reset_demo_tables(&pool).await?;
        println!("Truncated all application tables (--reset).");
    }

    seed_demo_data(&pool, &storage).await?;

    println!(
        "Contexta Stage A–D demo dataset seeded successfully (storage: {}).",
        storage_dir.display()
    );
    println!("  Demo accounts:");
    println!(
        "    Amir                +996700000001  (@amir, male, Ghost-Text + Offline AutoReply ON)"
    );
    println!("    Ангелина            +996700000002  (@angelina, female, Ghost-Text ON)");
    println!("    Максим              +996700000003  (@maxim, male, 6 unread -> Catch-Up & secret isolation)");
    println!(
        "    Служба безопасности +996700099999  (@bank_security, non-contact Anti-Fraud test)"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use tempfile::TempDir;

    use super::*;

    #[test]
    fn demo_ids_are_unique_wav_is_valid_and_reset_flag_parses() {
        let ids = [
            AMIR_ID,
            ANGELINA_ID,
            MAXIM_ID,
            SCAMMER_ID,
            CHAT_AMIR_ANGELINA_ID,
            CHAT_AMIR_MAXIM_ID,
            CHAT_GROUP_ID,
            CHAT_SCAM_ID,
            THREAD_COURSEWORK_ID,
            THREAD_VACCINE_ID,
            THREAD_GROUP_ARCH_ID,
            THREAD_GROUP_DEMO_ID,
            MSG_AA_01,
            MSG_AA_02,
            MSG_AA_03,
            MSG_AA_04,
            MSG_AA_05,
            MSG_AA_VOICE,
            MSG_AA_FILE,
            MSG_AA_08,
            MSG_AA_09,
            MSG_AA_10,
            MSG_AA_11,
            MSG_AA_12,
            MSG_AA_13,
            MSG_AA_SMALLTALK_1,
            MSG_AA_SMALLTALK_2,
            MSG_AM_01_READ,
            MSG_AM_02_UNREAD,
            MSG_AM_03_UNREAD,
            MSG_AM_04_UNREAD,
            MSG_AM_05_UNREAD,
            MSG_AM_06_UNREAD,
            MSG_AM_07_UNREAD,
            MSG_GRP_01,
            MSG_GRP_02,
            MSG_GRP_03,
            MSG_GRP_04,
            MSG_SCAM_01,
            ATT_VOICE_ID,
            ATT_FILE_ID,
            MEM_AA_SHAREABLE_ID,
            MEM_AA_CHAT_ONLY_ID,
            MEM_AA_SECRET_ID,
            MEM_GRP_ARCH_ID,
            MEM_GRP_DEMO_ID,
            FB_AMIR_1_ID,
            FB_AMIR_2_ID,
            FB_AMIR_3_ID,
            FB_AMIR_4_ID,
            FRAUD_ALERT_ID,
        ];
        let unique: HashSet<Uuid> = ids.into_iter().collect();
        assert_eq!(unique.len(), ids.len(), "all demo UUIDs must be distinct");

        let vec = demo_unit_vector(2);
        let slice = vec.as_slice();
        assert_eq!(slice.len(), EMBEDDING_DIM);
        let norm: f32 = slice.iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 1e-6);

        // Verify valid 1-second 16kHz mono 16-bit PCM RIFF/WAV header + payload.
        let wav = generate_demo_wav_bytes(1_000);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[12..16], b"fmt ");
        assert_eq!(&wav[36..40], b"data");
        assert_eq!(wav.len(), 44 + 16_000 * 2);
        assert!(wav[44..].iter().any(|&b| b != 0));

        assert!(!parse_reset_flag(["--help"]));
        assert!(parse_reset_flag(["--reset"]));
        assert!(parse_reset_flag(["foo", "--reset"]));
    }

    #[tokio::test]
    #[ignore = "requires live postgres"]
    async fn seed_demo_data_is_idempotent_across_repeated_runs() {
        let _ = dotenvy::dotenv();
        let database_url = std::env::var("DATABASE_URL")
            .unwrap_or_else(|_| "postgres://contexta:contexta@localhost:5432/contexta".to_owned());
        let pool = PgPoolOptions::new()
            .max_connections(4)
            .connect(&database_url)
            .await
            .expect("connect to postgres");
        sqlx::migrate!("./migrations")
            .run(&pool)
            .await
            .expect("run migrations");

        let tmp = TempDir::new().expect("tempdir");
        let storage = LocalDiskStorage::new(tmp.path());

        seed_demo_data(&pool, &storage)
            .await
            .expect("first seed run");

        let aa_msg_count_first = sqlx::query_scalar!(
            r#"SELECT COUNT(*) AS "count!" FROM messages WHERE chat_id = $1"#,
            CHAT_AMIR_ANGELINA_ID
        )
        .fetch_one(&pool)
        .await
        .expect("count Amir<->Angelina messages after first seed");
        assert!(aa_msg_count_first >= 15);

        seed_demo_data(&pool, &storage)
            .await
            .expect("second seed run must be idempotent");

        let aa_msg_count_second = sqlx::query_scalar!(
            r#"SELECT COUNT(*) AS "count!" FROM messages WHERE chat_id = $1"#,
            CHAT_AMIR_ANGELINA_ID
        )
        .fetch_one(&pool)
        .await
        .expect("count Amir<->Angelina messages after second seed");
        assert_eq!(aa_msg_count_second, aa_msg_count_first);

        let visibility_count = sqlx::query_scalar!(
            r#"SELECT COUNT(DISTINCT visibility) AS "count!" FROM chat_memories WHERE chat_id = $1"#,
            CHAT_AMIR_ANGELINA_ID
        )
        .fetch_one(&pool)
        .await
        .expect("count distinct visibility levels");
        assert_eq!(visibility_count, 3);

        let alert_count = sqlx::query_scalar!(
            r#"SELECT COUNT(*) AS "count!" FROM fraud_alerts WHERE id = $1"#,
            FRAUD_ALERT_ID
        )
        .fetch_one(&pool)
        .await
        .expect("count seeded fraud alert");
        assert_eq!(alert_count, 1);

        // Verify real WAV and TXT files were persisted to storage
        let voice_bytes = storage
            .get(&format!(
                "attachments/{CHAT_AMIR_ANGELINA_ID}/{ATT_VOICE_ID}"
            ))
            .await
            .expect("seeded WAV exists on disk");
        assert_eq!(&voice_bytes[0..4], b"RIFF");

        let txt_bytes = storage
            .get(&format!(
                "attachments/{CHAT_AMIR_ANGELINA_ID}/{ATT_FILE_ID}"
            ))
            .await
            .expect("seeded slides_plan.txt exists on disk");
        assert!(!txt_bytes.is_empty());
    }

    #[tokio::test]
    #[ignore = "requires live postgres"]
    async fn seed_demo_reset_truncates_and_reseeds_in_isolated_schema() {
        let _ = dotenvy::dotenv();
        let database_url = std::env::var("DATABASE_URL")
            .unwrap_or_else(|_| "postgres://contexta:contexta@localhost:5432/contexta".to_owned());

        let admin_pool = PgPoolOptions::new()
            .max_connections(1)
            .connect(&database_url)
            .await
            .expect("connect admin");
        sqlx::query("DROP SCHEMA IF EXISTS seed_reset_test_isolated CASCADE")
            .execute(&admin_pool)
            .await
            .expect("cleanup stale test schema");
        sqlx::query("CREATE SCHEMA seed_reset_test_isolated")
            .execute(&admin_pool)
            .await
            .expect("create isolated schema");

        let isolated_pool = PgPoolOptions::new()
            .max_connections(1)
            .after_connect(move |conn, _meta| {
                Box::pin(async move {
                    sqlx::query("SET search_path TO seed_reset_test_isolated, public")
                        .execute(conn)
                        .await?;
                    Ok(())
                })
            })
            .connect(&database_url)
            .await
            .expect("connect isolated");

        sqlx::migrate!("./migrations")
            .run(&isolated_pool)
            .await
            .expect("migrate isolated schema");

        // Insert a stray user to prove `--reset` truncates all app tables cleanly.
        let stray_id = Uuid::new_v4();
        sqlx::query!(
            "INSERT INTO users (id, phone, first_name) VALUES ($1, '+19990000001', 'Stray')",
            stray_id
        )
        .execute(&isolated_pool)
        .await
        .expect("insert stray user");

        let tmp = TempDir::new().expect("tempdir");
        let storage = LocalDiskStorage::new(tmp.path());

        reset_demo_tables(&isolated_pool)
            .await
            .expect("reset demo tables");
        seed_demo_data(&isolated_pool, &storage)
            .await
            .expect("seed after reset");

        let user_count = sqlx::query_scalar!(r#"SELECT COUNT(*) AS "count!" FROM users"#)
            .fetch_one(&isolated_pool)
            .await
            .expect("count users");
        assert_eq!(
            user_count, 4,
            "stray user must be removed and 4 demo users seeded"
        );

        let phones: Vec<String> =
            sqlx::query_scalar!(r#"SELECT phone FROM users ORDER BY phone ASC"#)
                .fetch_all(&isolated_pool)
                .await
                .expect("fetch seeded phones");
        assert_eq!(
            phones,
            vec![
                "+996700000001",
                "+996700000002",
                "+996700000003",
                "+996700099999",
            ]
        );

        let aa_msg_count = sqlx::query_scalar!(
            r#"SELECT COUNT(*) AS "count!" FROM messages WHERE chat_id = $1"#,
            CHAT_AMIR_ANGELINA_ID
        )
        .fetch_one(&isolated_pool)
        .await
        .expect("count Amir<->Angelina messages");
        assert_eq!(aa_msg_count, 15);

        let unread_maxim = sqlx::query_scalar!(
            r#"
            SELECT COUNT(*) AS "count!"
            FROM messages m
            INNER JOIN chat_members cm ON cm.chat_id = m.chat_id AND cm.user_id = $2
            INNER JOIN messages lr ON lr.id = cm.last_read_message_id
            WHERE m.chat_id = $1
              AND m.sender_id <> $2
              AND m.created_at > lr.created_at
            "#,
            CHAT_AMIR_MAXIM_ID,
            AMIR_ID
        )
        .fetch_one(&isolated_pool)
        .await
        .expect("count unread Maxim messages");
        assert_eq!(
            unread_maxim, 6,
            "Amir<->Maxim must have 6 unread messages for Catch-Up"
        );

        isolated_pool.close().await;
        let _ = sqlx::query("DROP SCHEMA IF EXISTS seed_reset_test_isolated CASCADE")
            .execute(&admin_pool)
            .await;
    }
}
