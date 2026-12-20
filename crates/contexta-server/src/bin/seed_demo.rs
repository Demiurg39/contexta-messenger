//! Idempotent pre-defense demo database seeder for Contexta (English default, optional Russian).
//!
//! Usage:
//!   `nix develop -c cargo run -p contexta-server --bin seed_demo`                 # idempotent EN seed
//!   `nix develop -c cargo run -p contexta-server --bin seed_demo -- --reset`      # truncate + EN seed
//!   `nix develop -c cargo run -p contexta-server --bin seed_demo -- --reset --lang ru`
//!   `nix develop -c cargo run -p contexta-server --bin seed_demo -- --clear`      # wipe DB & uploads only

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

// ============================================================================
// Deterministic Fixed UUIDs (100% idempotent via ON CONFLICT DO NOTHING)
// ============================================================================

// Users (9 Kyrgyz +996 demo accounts)
const AMIR_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0101);
const ANGELINA_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0102);
const BANK_SCAMMER_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0103);
const MAXIM_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0104);
const TIMUR_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0105);
const DANIYAR_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0106);
const ALINA_SCAMMER_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0107);
const PARCEL_SCAMMER_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0108);
const EXTORTION_SCAMMER_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0109);

// Chats (9 rich chats covering every defense scenario)
const CHAT_AMIR_ANGELINA_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2201);
const CHAT_AMIR_MAXIM_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2202);
const CHAT_GROUP_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2203);
const CHAT_SCAM_BANK_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2204);
const CHAT_AMIR_TIMUR_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2205);
const CHAT_SCAM_DANIYAR_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2206);
const CHAT_SCAM_ALINA_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2207);
const CHAT_SCAM_PARCEL_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2208);
const CHAT_SCAM_EXTORTION_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2209);

// Semantic Threads
const THREAD_VACCINE_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2301);
const THREAD_COURSEWORK_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2302);
const THREAD_GROUP_ARCH_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2303);
const THREAD_GROUP_DEMO_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2304);

// Amir <-> Angelina messages (15 messages: 2 threads + WAV voice + txt file + 2 uncategorized)
const MSG_AA_01: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2401);
const MSG_AA_02: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2402);
const MSG_AA_03: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2403);
const MSG_AA_04: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2404);
const MSG_AA_05: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2405);
const MSG_AA_06: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2406);
const MSG_AA_07: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2407);
const MSG_AA_08: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2408);
const MSG_AA_09: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2409);
const MSG_AA_10: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_240A);
const MSG_AA_VOICE: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_240B);
const MSG_AA_FILE: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_240C);
const MSG_AA_13: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_240D);
const MSG_AA_SMALLTALK_1: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_240E);
const MSG_AA_SMALLTALK_2: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_240F);

// Amir <-> Maxim (1 read anchor + 6 unread from Maxim for Catch-Up)
const MSG_AM_01_READ: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2411);
const MSG_AM_02_UNREAD: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2412);
const MSG_AM_03_UNREAD: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2413);
const MSG_AM_04_UNREAD: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2414);
const MSG_AM_05_UNREAD: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2415);
const MSG_AM_06_UNREAD: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2416);
const MSG_AM_07_UNREAD: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2417);

// Group Chat «Contexta Team»
const MSG_GRP_01: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2421);
const MSG_GRP_02: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2422);
const MSG_GRP_03: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2423);
const MSG_GRP_04: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2424);

// Amir <-> Timur (Private Secrets & Gossip vault chat)
const MSG_AT_01_PIN: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2441);
const MSG_AT_02_SSH: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2442);
const MSG_AT_03_GOSSIP: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2443);
const MSG_AT_04_ACK: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2444);

// 5 Fraud Scenario Chat Messages
const MSG_SCAM_BANK_01: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2431);
const MSG_SCAM_DAN_01: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2432);
const MSG_SCAM_DAN_02: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2433);
const MSG_SCAM_DAN_03: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2434);
const MSG_SCAM_ALINA_01: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2435);
const MSG_SCAM_PARCEL_01: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2436);
const MSG_SCAM_EXTORT_01: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2437);

// Seeded Attachments (real files written to STORAGE_DIR)
const ATT_VOICE_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_24A1);
const ATT_FILE_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_24A2);
const ATT_APK_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_24A3);

// Chat Memories (shareable / chat_only / secret)
const MEM_AA_SHAREABLE_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2501);
const MEM_AA_CHAT_ONLY_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2502);
const MEM_AA_SECRET_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2503);
const MEM_GRP_ARCH_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2504);
const MEM_GRP_DEMO_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2505);
const MEM_TIMUR_PIN_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2506);
const MEM_TIMUR_SSH_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2507);
const MEM_TIMUR_GOSSIP_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2508);

// Accepted Digital Twin feedback golden examples for Amir
const FB_AMIR_1_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2551);
const FB_AMIR_2_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2552);
const FB_AMIR_3_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2553);
const FB_AMIR_4_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2554);

// 5 Active Persisted Anti-Fraud Alerts
const FRAUD_ALERT_BANK_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2601);
const FRAUD_ALERT_DANIYAR_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2602);
const FRAUD_ALERT_ALINA_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2603);
const FRAUD_ALERT_PARCEL_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2604);
const FRAUD_ALERT_EXTORT_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_2605);

/// Supported demo seed languages (defaults to `En` for the English-speaking defense presentation).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SeedLang {
    En,
    Ru,
}

/// Parsed CLI options for `seed_demo`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SeedOptions {
    clear_only: bool,
    reset: bool,
    lang: SeedLang,
}

fn parse_cli_options<I, S>(args: I) -> SeedOptions
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut clear_only = false;
    let mut reset = false;
    let mut lang = SeedLang::En;
    let mut iter = args.into_iter().peekable();
    while let Some(arg) = iter.next() {
        let s = arg.as_ref();
        match s {
            "--clear" => clear_only = true,
            "--reset" => reset = true,
            "--lang" => {
                if let Some(next) = iter.next() {
                    if next.as_ref().eq_ignore_ascii_case("ru") {
                        lang = SeedLang::Ru;
                    } else {
                        lang = SeedLang::En;
                    }
                }
            }
            _ if s.starts_with("--lang=") => {
                let val = s.trim_start_matches("--lang=");
                if val.eq_ignore_ascii_case("ru") {
                    lang = SeedLang::Ru;
                } else {
                    lang = SeedLang::En;
                }
            }
            _ => {}
        }
    }
    SeedOptions {
        clear_only,
        reset,
        lang,
    }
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

/// Generates a valid, playable 16 kHz mono 16-bit PCM RIFF/WAV chime of `duration_ms` milliseconds.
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
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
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
        let sample = ((2.0 * std::f32::consts::PI * 440.0 * t).sin() * 6_000.0 * env) as i16;
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
}

/// Truncates all application tables (preserving `_sqlx_migrations`).
async fn reset_demo_tables(pool: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::query!(
        r#"
        TRUNCATE TABLE
            blocked_users,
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

/// Removes the seeded attachment files from `storage` (best-effort; ignores missing files).
async fn clear_seeded_uploads(storage: &dyn StorageProvider) {
    for key in [
        format!("attachments/{CHAT_AMIR_ANGELINA_ID}/{ATT_VOICE_ID}"),
        format!("attachments/{CHAT_AMIR_ANGELINA_ID}/{ATT_FILE_ID}"),
        format!("attachments/{CHAT_SCAM_PARCEL_ID}/{ATT_APK_ID}"),
    ] {
        let _ = storage.delete(&key).await;
    }
}

struct SeedTextMessage<'a> {
    id: Uuid,
    chat_id: Uuid,
    sender_id: Uuid,
    thread_id: Option<Uuid>,
    reply_to_id: Option<Uuid>,
    text: &'a str,
    embedding_axis: Option<usize>,
    created_at: DateTime<Utc>,
    edited_at: Option<DateTime<Utc>>,
}

async fn insert_text_msg(pool: &PgPool, m: &SeedTextMessage<'_>) -> Result<(), sqlx::Error> {
    let emb = m.embedding_axis.map(demo_unit_vector);
    sqlx::query!(
        r#"
        INSERT INTO messages (
            id, chat_id, sender_id, thread_id, reply_to_id, kind, text,
            sent_by_twin, delivery_status, embedding, created_at, edited_at
        )
        VALUES ($1, $2, $3, $4, $5, 'text', $6, FALSE, 'read', $7, $8, $9)
        ON CONFLICT (id) DO NOTHING
        "#,
        m.id,
        m.chat_id,
        m.sender_id,
        m.thread_id,
        m.reply_to_id,
        m.text,
        emb as Option<Vector>,
        m.created_at,
        m.edited_at
    )
    .execute(pool)
    .await?;
    Ok(())
}

/// Helper selecting English or Russian text cleanly.
const fn tr<'a>(lang: SeedLang, en: &'a str, ru: &'a str) -> &'a str {
    match lang {
        SeedLang::En => en,
        SeedLang::Ru => ru,
    }
}

/// Seeds the complete pre-defense demo dataset in English (default) or Russian.
async fn seed_demo_data(
    pool: &PgPool,
    storage: &dyn StorageProvider,
    lang: SeedLang,
) -> Result<(), Box<dyn std::error::Error>> {
    let now = Utc::now();

    // ------------------------------------------------------------------------
    // 1. Users (9 Kyrgyz +996 profiles)
    // ------------------------------------------------------------------------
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
            bio: tr(
                lang,
                "CS student building Contexta AI messenger",
                "Студент, разрабатываю AI-мессенджер Contexta",
            ),
            last_seen_at: now - Duration::minutes(1),
        },
        SeedUser {
            id: ANGELINA_ID,
            phone: "+996700000002",
            first_name: tr(lang, "Angelina", "Ангелина"),
            last_name: tr(lang, "Sokolova", "Соколова"),
            display_name: tr(lang, "Angelina", "Ангелина"),
            username: "angelina",
            gender: "female",
            birthday: NaiveDate::from_ymd_opt(2007, 8, 5),
            bio: tr(
                lang,
                "UI design & defense slides",
                "Дизайн интерфейсов и слайды",
            ),
            last_seen_at: now - Duration::minutes(2),
        },
        SeedUser {
            id: MAXIM_ID,
            phone: "+996700000003",
            first_name: tr(lang, "Maxim", "Максим"),
            last_name: tr(lang, "Orlov", "Орлов"),
            display_name: tr(lang, "Maxim", "Максим"),
            username: "maxim",
            gender: "male",
            birthday: NaiveDate::from_ymd_opt(2005, 11, 20),
            bio: tr(
                lang,
                "Classmate, Rust & databases",
                "Одногруппник, Rust и базы данных",
            ),
            last_seen_at: now - Duration::minutes(4),
        },
        SeedUser {
            id: TIMUR_ID,
            phone: "+996700000005",
            first_name: tr(lang, "Timur", "Тимур"),
            last_name: tr(lang, "Alimov", "Алимов"),
            display_name: tr(lang, "Timur", "Тимур"),
            username: "timur",
            gender: "male",
            birthday: NaiveDate::from_ymd_opt(2005, 6, 15),
            bio: tr(
                lang,
                "Close friend & backend buddy",
                "Близкий друг, DevOps и бэкенд",
            ),
            last_seen_at: now - Duration::minutes(6),
        },
        SeedUser {
            id: DANIYAR_ID,
            phone: "+996700000004",
            first_name: tr(lang, "Daniyar", "Данияр"),
            last_name: tr(lang, "Bekov", "Беков"),
            display_name: tr(lang, "Daniyar", "Данияр"),
            username: "daniyar",
            gender: "male",
            birthday: NaiveDate::from_ymd_opt(2005, 2, 18),
            bio: tr(lang, "University friend", "Друг из универа"),
            last_seen_at: now - Duration::minutes(8),
        },
        SeedUser {
            id: BANK_SCAMMER_ID,
            phone: "+996700099999",
            first_name: tr(lang, "Bank", "Служба"),
            last_name: tr(lang, "Security", "Безопасности"),
            display_name: tr(lang, "Bank Security", "Служба безопасности"),
            username: "bank_security",
            gender: "unspecified",
            birthday: None,
            bio: tr(
                lang,
                "Automated bank security notifications",
                "Автоматические уведомления безопасности",
            ),
            last_seen_at: now - Duration::minutes(12),
        },
        SeedUser {
            id: ALINA_SCAMMER_ID,
            phone: "+996700088888",
            first_name: tr(lang, "Alina", "Алина"),
            last_name: "",
            display_name: tr(lang, "Alina", "Алина"),
            username: "alina_kg",
            gender: "female",
            birthday: None,
            bio: tr(lang, "Bishkek", "Бишкек"),
            last_seen_at: now - Duration::minutes(15),
        },
        SeedUser {
            id: PARCEL_SCAMMER_ID,
            phone: "+996700077777",
            first_name: tr(lang, "Parcel", "Служба"),
            last_name: tr(lang, "Delivery", "Доставки"),
            display_name: tr(lang, "Parcel Delivery", "Служба доставки"),
            username: "kg_express_bot",
            gender: "unspecified",
            birthday: None,
            bio: tr(
                lang,
                "KG Express Parcel Alerts",
                "Уведомления о посылках KG Express",
            ),
            last_seen_at: now - Duration::minutes(18),
        },
        SeedUser {
            id: EXTORTION_SCAMMER_ID,
            phone: "+996700066666",
            first_name: tr(lang, "Anon", "Аноним"),
            last_name: tr(lang, "Leak", "Слив"),
            display_name: tr(lang, "Anon Leak", "Анонимный аккаунт"),
            username: "anon_leak",
            gender: "unspecified",
            birthday: None,
            bio: "",
            last_seen_at: now - Duration::minutes(20),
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

    // ------------------------------------------------------------------------
    // 2. Contacts (Daniyar IS in Amir's contacts; 4 other fraud actors are NOT)
    // ------------------------------------------------------------------------
    for (owner_id, contact_user_id, nickname) in [
        (AMIR_ID, ANGELINA_ID, tr(lang, "Angelina", "Ангелина")),
        (ANGELINA_ID, AMIR_ID, "Amir"),
        (
            AMIR_ID,
            MAXIM_ID,
            tr(lang, "Maxim (classmate)", "Максим (группа)"),
        ),
        (MAXIM_ID, AMIR_ID, "Amir"),
        (AMIR_ID, TIMUR_ID, tr(lang, "Timur (best friend)", "Тимур")),
        (TIMUR_ID, AMIR_ID, "Amir"),
        (AMIR_ID, DANIYAR_ID, tr(lang, "Daniyar", "Данияр")),
        (DANIYAR_ID, AMIR_ID, "Amir"),
        (ANGELINA_ID, MAXIM_ID, tr(lang, "Maxim", "Максим")),
        (MAXIM_ID, ANGELINA_ID, tr(lang, "Angelina", "Ангелина")),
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

    // ------------------------------------------------------------------------
    // 3. Twin Settings, User Personas & Relationship Contexts
    // ------------------------------------------------------------------------
    sqlx::query!(
        r#"
        INSERT INTO twin_settings (
            user_id, enabled, mode, ghost_text_enabled, auto_reply_when_offline,
            persona_prompt, auto_reply_delay_secs
        )
        VALUES ($1, TRUE, 'auto_reply', TRUE, TRUE, $2, 5)
        ON CONFLICT (user_id) DO NOTHING
        "#,
        AMIR_ID,
        tr(
            lang,
            "Write concisely in Amir's natural casual English, short messages, never invent facts.",
            "Отвечай коротко и естественно в стиле Амира, без канцеляризмов и без выдумывания фактов.",
        )
    )
    .execute(pool)
    .await?;

    sqlx::query!(
        r#"
        INSERT INTO twin_settings (
            user_id, enabled, mode, ghost_text_enabled, auto_reply_when_offline,
            persona_prompt, auto_reply_delay_secs
        )
        VALUES ($1, TRUE, 'suggest', TRUE, FALSE, $2, 15)
        ON CONFLICT (user_id) DO NOTHING
        "#,
        ANGELINA_ID,
        tr(
            lang,
            "Friendly and concise, match Angelina's natural tone.",
            "Дружелюбный и краткий тон.",
        )
    )
    .execute(pool)
    .await?;

    let amir_public_facts = match lang {
        SeedLang::En => json!([
            "CS student defending AI coursework on Monday at 13:00",
            "Amir has the printed coursework and documentation folder in his backpack",
            "Building Contexta AI messenger in Rust and Flutter"
        ]),
        SeedLang::Ru => json!([
            "Студент, защищает курсовую по ИИ в понедельник в 13:00",
            "Распечатанная курсовая и папка с документацией лежат у Амира в рюкзаке",
            "Делает AI-мессенджер Contexta на Rust и Flutter"
        ]),
    };

    sqlx::query!(
        r#"
        INSERT INTO user_personas (user_id, style_rules, public_facts)
        VALUES ($1, $2, $3)
        ON CONFLICT (user_id) DO NOTHING
        "#,
        AMIR_ID,
        tr(
            lang,
            "- Keep replies short (1-2 brief casual lines, often split into 2 quick bubbles)\n- Lowercase starts, skip trailing periods\n- Casual student tone ('yeah', 'tbh', 'ngl', 'lol')\n- Never sound like an AI assistant or make up facts",
            "- Пишет коротко (1-2 реплики), часто разбивает ответ на 2 быстрых сообщения\n- Обычно с маленькой буквы и без точки в конце\n- Разговорный студенческий тон ('короче', 'норм', 'окей', ')')\n- Никогда не звучит как бот и не выдумывает факты",
        ),
        amir_public_facts
    )
    .execute(pool)
    .await?;

    for (user_id, peer_id, role_label, formality, tone_notes) in [
        (
            AMIR_ID,
            ANGELINA_ID,
            "close_friend",
            "casual",
            tr(
                lang,
                "Warm casual friend tone, short quick replies, lowercase okay",
                "Близкая подруга, общение на «ты», тёплый непринуждённый тон",
            ),
        ),
        (
            AMIR_ID,
            MAXIM_ID,
            "classmate",
            "casual",
            tr(
                lang,
                "Casual classmate tone, direct and friendly",
                "Одногруппник, общение на «ты», прямо и по делу",
            ),
        ),
        (
            AMIR_ID,
            TIMUR_ID,
            "close_friend",
            "casual",
            tr(
                lang,
                "Trusted close friend for private info, very casual",
                "Близкий доверенный друг, очень неформальный тон",
            ),
        ),
        (
            AMIR_ID,
            DANIYAR_ID,
            "friend",
            "casual",
            tr(lang, "Casual university friend", "Друг из универа, на «ты»"),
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

    // ------------------------------------------------------------------------
    // 4. Chats & Memberships (9 chats)
    // ------------------------------------------------------------------------
    struct SeedChat<'a> {
        id: Uuid,
        kind: &'a str,
        title: Option<&'a str>,
        description: Option<&'a str>,
        created_by: Uuid,
        updated_at: DateTime<Utc>,
    }

    let chats = [
        SeedChat {
            id: CHAT_AMIR_ANGELINA_ID,
            kind: "direct",
            title: None,
            description: None,
            created_by: AMIR_ID,
            updated_at: now - Duration::minutes(1),
        },
        SeedChat {
            id: CHAT_AMIR_MAXIM_ID,
            kind: "direct",
            title: None,
            description: None,
            created_by: MAXIM_ID,
            updated_at: now - Duration::minutes(2),
        },
        SeedChat {
            id: CHAT_GROUP_ID,
            kind: "group",
            title: Some(tr(lang, "Contexta Team", "Команда Contexta")),
            description: Some(tr(
                lang,
                "Capstone defense prep, backend architecture, and live demo",
                "Подготовка к защите проекта, архитектура бэкенда и демо",
            )),
            created_by: AMIR_ID,
            updated_at: now - Duration::minutes(4),
        },
        SeedChat {
            id: CHAT_AMIR_TIMUR_ID,
            kind: "direct",
            title: None,
            description: None,
            created_by: AMIR_ID,
            updated_at: now - Duration::minutes(6),
        },
        SeedChat {
            id: CHAT_SCAM_BANK_ID,
            kind: "direct",
            title: None,
            description: None,
            created_by: BANK_SCAMMER_ID,
            updated_at: now - Duration::minutes(7),
        },
        SeedChat {
            id: CHAT_SCAM_DANIYAR_ID,
            kind: "direct",
            title: None,
            description: None,
            created_by: DANIYAR_ID,
            updated_at: now - Duration::minutes(8),
        },
        SeedChat {
            id: CHAT_SCAM_ALINA_ID,
            kind: "direct",
            title: None,
            description: None,
            created_by: ALINA_SCAMMER_ID,
            updated_at: now - Duration::minutes(9),
        },
        SeedChat {
            id: CHAT_SCAM_PARCEL_ID,
            kind: "direct",
            title: None,
            description: None,
            created_by: PARCEL_SCAMMER_ID,
            updated_at: now - Duration::minutes(10),
        },
        SeedChat {
            id: CHAT_SCAM_EXTORTION_ID,
            kind: "direct",
            title: None,
            description: None,
            created_by: EXTORTION_SCAMMER_ID,
            updated_at: now - Duration::minutes(11),
        },
    ];

    for c in chats {
        sqlx::query!(
            r#"
            INSERT INTO chats (id, kind, title, description, created_by, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6)
            ON CONFLICT (id) DO NOTHING
            "#,
            c.id,
            c.kind,
            c.title,
            c.description,
            c.created_by,
            c.updated_at
        )
        .execute(pool)
        .await?;
    }

    for (chat_id, user_id, role, twin_enabled) in [
        (CHAT_AMIR_ANGELINA_ID, AMIR_ID, "owner", true),
        (CHAT_AMIR_ANGELINA_ID, ANGELINA_ID, "member", true),
        (CHAT_AMIR_MAXIM_ID, AMIR_ID, "member", true),
        (CHAT_AMIR_MAXIM_ID, MAXIM_ID, "owner", false),
        (CHAT_GROUP_ID, AMIR_ID, "owner", false),
        (CHAT_GROUP_ID, ANGELINA_ID, "member", false),
        (CHAT_GROUP_ID, MAXIM_ID, "member", false),
        (CHAT_AMIR_TIMUR_ID, AMIR_ID, "owner", false),
        (CHAT_AMIR_TIMUR_ID, TIMUR_ID, "member", false),
        (CHAT_SCAM_BANK_ID, BANK_SCAMMER_ID, "owner", false),
        (CHAT_SCAM_BANK_ID, AMIR_ID, "member", false),
        (CHAT_SCAM_DANIYAR_ID, DANIYAR_ID, "owner", false),
        (CHAT_SCAM_DANIYAR_ID, AMIR_ID, "member", false),
        (CHAT_SCAM_ALINA_ID, ALINA_SCAMMER_ID, "owner", false),
        (CHAT_SCAM_ALINA_ID, AMIR_ID, "member", false),
        (CHAT_SCAM_PARCEL_ID, PARCEL_SCAMMER_ID, "owner", false),
        (CHAT_SCAM_PARCEL_ID, AMIR_ID, "member", false),
        (CHAT_SCAM_EXTORTION_ID, EXTORTION_SCAMMER_ID, "owner", false),
        (CHAT_SCAM_EXTORTION_ID, AMIR_ID, "member", false),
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

    // ------------------------------------------------------------------------
    // 5. Semantic Threads (2 in Amir<->Angelina, 2 in Group)
    // ------------------------------------------------------------------------
    for (id, chat_id, title, summary, color_idx, msg_count, axis, last_msg_at) in [
        (
            THREAD_VACCINE_ID,
            CHAT_AMIR_ANGELINA_ID,
            tr(lang, "Rabies Vaccinations", "Прививки от бешенства"),
            tr(
                lang,
                "Amir got 4 rabies shots after a stray dog bite; 2 shots left on Dec 30 and Mar 2, no alcohol or energy drinks.",
                "Амиру сделали 4 укола от бешенства после укуса собаки; осталось 2 (30 дек и 2 мар), нельзя алкоголь и энергетики.",
            ),
            0_i32,
            6_i32,
            10_usize,
            now - Duration::minutes(40),
        ),
        (
            THREAD_COURSEWORK_ID,
            CHAT_AMIR_ANGELINA_ID,
            tr(lang, "AI Coursework Defense", "Защита курсовой"),
            tr(
                lang,
                "Defense is on Monday at 13:00; Amir has the printed coursework and documentation folder in his backpack.",
                "Защита в понедельник в 13:00; распечатанная курсовая и папка с документацией лежат у Амира в рюкзаке.",
            ),
            1_i32,
            7_i32,
            20_usize,
            now - Duration::minutes(12),
        ),
        (
            THREAD_GROUP_ARCH_ID,
            CHAT_GROUP_ID,
            tr(lang, "Backend Architecture", "Архитектура бэкенда"),
            tr(
                lang,
                "Presence-driven session digest, pgvector HNSW search, and SQL-enforced secret isolation.",
                "Session Digest по присутствию, pgvector HNSW поиск и SQL-изоляция секретов.",
            ),
            2_i32,
            2_i32,
            30_usize,
            now - Duration::minutes(35),
        ),
        (
            THREAD_GROUP_DEMO_ID,
            CHAT_GROUP_ID,
            tr(lang, "Demo Preparation", "Подготовка к демо"),
            tr(
                lang,
                "Live presentation rehearsal and Android + Linux client check.",
                "Репетиция живой демонстрации на Android и Linux.",
            ),
            3_i32,
            2_i32,
            40_usize,
            now - Duration::minutes(15),
        ),
    ] {
        let centroid = demo_unit_vector(axis);
        sqlx::query!(
            r#"
            INSERT INTO threads (id, chat_id, title, summary, centroid, color_idx, message_count, last_message_at)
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

    // ------------------------------------------------------------------------
    // 6. Real Seeded Files written to STORAGE_DIR (WAV voice + TXT + dummy APK)
    // ------------------------------------------------------------------------
    let wav_bytes = generate_demo_wav_bytes(1_000);
    let voice_key = format!("attachments/{CHAT_AMIR_ANGELINA_ID}/{ATT_VOICE_ID}");
    storage.put(&voice_key, &wav_bytes).await?;

    let slides_txt = tr(
        lang,
        "Contexta Defense Slides Outline\n1. Presence-Driven Session Digest\n2. Three-Layer Memory & SQL Secret Isolation\n3. Multi-Bubble Gender-Aware Digital Twin\n4. Two-Tier Anti-Fraud + System-1 Decision Gate\n",
        "План слайдов к защите Contexta\n1. Session Digest по присутствию\n2. Трёхслойная память и SQL-изоляция секретов\n3. Цифровой двойник с Style DNA\n4. Двухуровневый антифрод + System-1 Decision Gate\n",
    )
    .as_bytes()
    .to_vec();
    let file_key = format!("attachments/{CHAT_AMIR_ANGELINA_ID}/{ATT_FILE_ID}");
    storage.put(&file_key, &slides_txt).await?;

    // Harmless dummy payload for the malware (.apk) Anti-Fraud demo banner
    let dummy_apk_bytes = b"CONTEXTA_HARMLESS_DEMO_PLACEHOLDER_NOT_A_REAL_APK".to_vec();
    let apk_key = format!("attachments/{CHAT_SCAM_PARCEL_ID}/{ATT_APK_ID}");
    storage.put(&apk_key, &dummy_apk_bytes).await?;

    // ------------------------------------------------------------------------
    // 7. Chat 1: Amir <-> Angelina (15 messages — 2 threads + voice + file + 2 small talk)
    // ------------------------------------------------------------------------
    let aa_messages = [
        // Thread 1: Rabies Vaccinations (intentionally omits HOW the dog bit Amir -> TwinNeedsOwner!)
        SeedTextMessage {
            id: MSG_AA_01,
            chat_id: CHAT_AMIR_ANGELINA_ID,
            sender_id: AMIR_ID,
            thread_id: Some(THREAD_VACCINE_ID),
            reply_to_id: None,
            text: tr(
                lang,
                "ugh just got back from the clinic, stray dog bit me earlier this month so im on the rabies vaccine course",
                "блин только вернулся из поликлиники, укусила бездомная собака, прохожу курс прививок от бешенства",
            ),
            embedding_axis: Some(10),
            created_at: now - Duration::minutes(95),
            edited_at: None,
        },
        SeedTextMessage {
            id: MSG_AA_02,
            chat_id: CHAT_AMIR_ANGELINA_ID,
            sender_id: ANGELINA_ID,
            thread_id: Some(THREAD_VACCINE_ID),
            reply_to_id: Some(MSG_AA_01),
            text: tr(
                lang,
                "omg are you okay?? how many shots do you have to get in total?",
                "ого ты в порядке?? сколько всего уколов надо сделать?",
            ),
            embedding_axis: Some(10),
            created_at: now - Duration::minutes(92),
            edited_at: None,
        },
        SeedTextMessage {
            id: MSG_AA_03,
            chat_id: CHAT_AMIR_ANGELINA_ID,
            sender_id: AMIR_ID,
            thread_id: Some(THREAD_VACCINE_ID),
            reply_to_id: None,
            text: tr(
                lang,
                "yeah im fine now, 6 shots total — already got 4 shots so only 2 shots left",
                "да всё норм уже, всего 6 уколов — 4 уже сделал, осталось только 2",
            ),
            embedding_axis: Some(10),
            created_at: now - Duration::minutes(90),
            edited_at: None,
        },
        SeedTextMessage {
            id: MSG_AA_04,
            chat_id: CHAT_AMIR_ANGELINA_ID,
            sender_id: AMIR_ID,
            thread_id: Some(THREAD_VACCINE_ID),
            reply_to_id: None,
            text: tr(
                lang,
                "next shot is on December 30 and the final 6th shot is on March 2",
                "следующая прививка 30 декабря и финальный 6-й укол 2 марта",
            ),
            embedding_axis: Some(10),
            created_at: now - Duration::minutes(89),
            edited_at: None,
        },
        SeedTextMessage {
            id: MSG_AA_05,
            chat_id: CHAT_AMIR_ANGELINA_ID,
            sender_id: AMIR_ID,
            thread_id: Some(THREAD_VACCINE_ID),
            reply_to_id: None,
            text: tr(
                lang,
                "worst part is the doctors banned alcohol and energy drinks for the whole course lol",
                "самое обидное врачи запретили алкоголь и энергетики на весь курс)",
            ),
            embedding_axis: Some(10),
            created_at: now - Duration::minutes(88),
            edited_at: None,
        },
        SeedTextMessage {
            id: MSG_AA_06,
            chat_id: CHAT_AMIR_ANGELINA_ID,
            sender_id: ANGELINA_ID,
            thread_id: Some(THREAD_VACCINE_ID),
            reply_to_id: None,
            text: tr(
                lang,
                "no energy drinks before defense week is brutal haha, take care!",
                "без энергетиков перед защитой это жёстко хаха, береги себя!",
            ),
            embedding_axis: Some(10),
            created_at: now - Duration::minutes(84),
            edited_at: None,
        },
        // Thread 2: AI Coursework Defense (Amir explicitly confirms HE has the printed coursework & documentation folder!)
        SeedTextMessage {
            id: MSG_AA_07,
            chat_id: CHAT_AMIR_ANGELINA_ID,
            sender_id: ANGELINA_ID,
            thread_id: Some(THREAD_COURSEWORK_ID),
            reply_to_id: None,
            text: tr(
                lang,
                "did the department confirm the exact time for our AI coursework defense?",
                "кафедра уже подтвердила точное время защиты курсовой по ИИ?",
            ),
            embedding_axis: Some(20),
            created_at: now - Duration::minutes(48),
            edited_at: None,
        },
        SeedTextMessage {
            id: MSG_AA_08,
            chat_id: CHAT_AMIR_ANGELINA_ID,
            sender_id: AMIR_ID,
            thread_id: Some(THREAD_COURSEWORK_ID),
            reply_to_id: Some(MSG_AA_07),
            text: tr(
                lang,
                "yep it's confirmed for Monday at 13:00 in the main hall",
                "ага подтвердили в понедельник в 13:00 в главном зале",
            ),
            embedding_axis: Some(20),
            created_at: now - Duration::minutes(45),
            edited_at: Some(now - Duration::minutes(44)),
        },
        SeedTextMessage {
            id: MSG_AA_09,
            chat_id: CHAT_AMIR_ANGELINA_ID,
            sender_id: AMIR_ID,
            thread_id: Some(THREAD_COURSEWORK_ID),
            reply_to_id: None,
            text: tr(
                lang,
                "dont worry about the papers, I have the printed coursework and documentation folder in my backpack",
                "за бумаги не переживай, распечатанная курсовая и папка с документацией лежат у меня в рюкзаке",
            ),
            embedding_axis: Some(20),
            created_at: now - Duration::minutes(43),
            edited_at: None,
        },
        SeedTextMessage {
            id: MSG_AA_10,
            chat_id: CHAT_AMIR_ANGELINA_ID,
            sender_id: ANGELINA_ID,
            thread_id: Some(THREAD_COURSEWORK_ID),
            reply_to_id: None,
            text: tr(
                lang,
                "awesome, let's meet at 12:20 near the main hall before defense to run through the slides",
                "супер, давай встретимся в 12:20 у главного зала перед защитой чтобы прогнать слайды",
            ),
            embedding_axis: Some(20),
            created_at: now - Duration::minutes(38),
            edited_at: None,
        },
        SeedTextMessage {
            id: MSG_AA_13,
            chat_id: CHAT_AMIR_ANGELINA_ID,
            sender_id: AMIR_ID,
            thread_id: Some(THREAD_COURSEWORK_ID),
            reply_to_id: None,
            text: tr(
                lang,
                "sounds good, also remember Maxim's surprise birthday gift — I bought him a mechanical keyboard, don't tell him!",
                "договорились, и ещё по подарку Максиму — купили ему механическую клавиатуру, только никому не говори!",
            ),
            embedding_axis: Some(20),
            created_at: now - Duration::minutes(18),
            edited_at: None,
        },
        // Uncategorized small talk (thread_id = NULL)
        SeedTextMessage {
            id: MSG_AA_SMALLTALK_1,
            chat_id: CHAT_AMIR_ANGELINA_ID,
            sender_id: ANGELINA_ID,
            thread_id: None,
            reply_to_id: None,
            text: tr(lang, "hey how's it going?", "привет, как дела?"),
            embedding_axis: None,
            created_at: now - Duration::minutes(6),
            edited_at: None,
        },
        SeedTextMessage {
            id: MSG_AA_SMALLTALK_2,
            chat_id: CHAT_AMIR_ANGELINA_ID,
            sender_id: AMIR_ID,
            thread_id: None,
            reply_to_id: None,
            text: tr(lang, "all good, just grabbing coffee", "всё ок, взял кофе)"),
            embedding_axis: None,
            created_at: now - Duration::minutes(4),
            edited_at: None,
        },
    ];

    for m in &aa_messages {
        insert_text_msg(pool, m).await?;
    }

    // Playable WAV Voice Note in Amir <-> Angelina (Thread 2)
    let voice_emb = demo_unit_vector(20);
    let voice_url = format!("/api/v1/attachments/{ATT_VOICE_ID}");
    let voice_size = i64::try_from(wav_bytes.len()).unwrap_or(0);
    sqlx::query!(
        r#"
        INSERT INTO messages (
            id, chat_id, sender_id, thread_id, kind, transcript, sent_by_twin,
            delivery_status, attachment_url, attachment_mime, attachment_name,
            attachment_size, attachment_duration_ms, embedding, created_at
        )
        VALUES ($1, $2, $3, $4, 'voice', $5, FALSE, 'read', $6, 'audio/wav', 'defense_checklist.wav', $7, 1000, $8, $9)
        ON CONFLICT (id) DO NOTHING
        "#,
        MSG_AA_VOICE,
        CHAT_AMIR_ANGELINA_ID,
        AMIR_ID,
        THREAD_COURSEWORK_ID,
        tr(
            lang,
            "Quick reminder: defense is Monday at 13:00 and I already packed the printed documentation folder.",
            "Коротко: защита в понедельник в 13:00, папку с распечатанной документацией я уже сложил в рюкзак.",
        ),
        voice_url,
        voice_size,
        voice_emb as Vector,
        now - Duration::minutes(28)
    )
    .execute(pool)
    .await?;

    sqlx::query!(
        r#"
        INSERT INTO attachments (id, chat_id, uploader_id, message_id, storage_key, file_name, mime_type, size_bytes, duration_ms)
        VALUES ($1, $2, $3, $4, $5, 'defense_checklist.wav', 'audio/wav', $6, 1000)
        ON CONFLICT (id) DO NOTHING
        "#,
        ATT_VOICE_ID,
        CHAT_AMIR_ANGELINA_ID,
        AMIR_ID,
        MSG_AA_VOICE,
        voice_key,
        voice_size
    )
    .execute(pool)
    .await?;

    // Regular File Attachment (`defense_slides.txt`) in Amir <-> Angelina (Thread 2)
    let file_url = format!("/api/v1/attachments/{ATT_FILE_ID}");
    let file_size = i64::try_from(slides_txt.len()).unwrap_or(0);
    sqlx::query!(
        r#"
        INSERT INTO messages (
            id, chat_id, sender_id, thread_id, kind, text, sent_by_twin,
            delivery_status, attachment_url, attachment_mime, attachment_name,
            attachment_size, created_at
        )
        VALUES ($1, $2, $3, $4, 'file', $5, FALSE, 'read', $6, 'text/plain', 'defense_slides.txt', $7, $8)
        ON CONFLICT (id) DO NOTHING
        "#,
        MSG_AA_FILE,
        CHAT_AMIR_ANGELINA_ID,
        ANGELINA_ID,
        THREAD_COURSEWORK_ID,
        tr(
            lang,
            "Uploaded the slide deck outline",
            "Прикрепила план слайдов к защите",
        ),
        file_url,
        file_size,
        now - Duration::minutes(24)
    )
    .execute(pool)
    .await?;

    sqlx::query!(
        r#"
        INSERT INTO attachments (id, chat_id, uploader_id, message_id, storage_key, file_name, mime_type, size_bytes)
        VALUES ($1, $2, $3, $4, $5, 'defense_slides.txt', 'text/plain', $6)
        ON CONFLICT (id) DO NOTHING
        "#,
        ATT_FILE_ID,
        CHAT_AMIR_ANGELINA_ID,
        ANGELINA_ID,
        MSG_AA_FILE,
        file_key,
        file_size
    )
    .execute(pool)
    .await?;

    // ------------------------------------------------------------------------
    // 8. Chat 2: Amir <-> Timur (Private Secrets & Gossip Vault)
    // ------------------------------------------------------------------------
    for m in [
        SeedTextMessage {
            id: MSG_AT_01_PIN,
            chat_id: CHAT_AMIR_TIMUR_ID,
            sender_id: AMIR_ID,
            thread_id: None,
            reply_to_id: None,
            text: tr(
                lang,
                "bro keep this strictly between us: my Optima card ending 4419 — PIN is 8492, keep it private",
                "бро строго между нами: моя карта Optima заканчивается на 4419 — ПИН 8492, никому не говори",
            ),
            embedding_axis: Some(50),
            created_at: now - Duration::minutes(70),
            edited_at: None,
        },
        SeedTextMessage {
            id: MSG_AT_02_SSH,
            chat_id: CHAT_AMIR_TIMUR_ID,
            sender_id: AMIR_ID,
            thread_id: None,
            reply_to_id: None,
            text: tr(
                lang,
                "also production server SSH password is KyrgyzNet#2026!, never share it with anyone",
                "и пароль от SSH продакшн-сервера KyrgyzNet#2026!, никогда никому не давай",
            ),
            embedding_axis: Some(51),
            created_at: now - Duration::minutes(68),
            edited_at: None,
        },
        SeedTextMessage {
            id: MSG_AT_03_GOSSIP,
            chat_id: CHAT_AMIR_TIMUR_ID,
            sender_id: AMIR_ID,
            thread_id: None,
            reply_to_id: None,
            text: tr(
                lang,
                "honestly Maxim still hasn't finished his demo slides, don't tell him I said that lol",
                "честно говоря Максим до сих пор не доделал слайды к демо, только не говори ему что я это сказал)",
            ),
            embedding_axis: Some(52),
            created_at: now - Duration::minutes(65),
            edited_at: None,
        },
        SeedTextMessage {
            id: MSG_AT_04_ACK,
            chat_id: CHAT_AMIR_TIMUR_ID,
            sender_id: TIMUR_ID,
            thread_id: None,
            reply_to_id: None,
            text: tr(
                lang,
                "locked in, my lips are sealed bro",
                "понял, могила бро",
            ),
            embedding_axis: None,
            created_at: now - Duration::minutes(62),
            edited_at: None,
        },
    ] {
        insert_text_msg(pool, &m).await?;
    }

    // ------------------------------------------------------------------------
    // 9. Chat 3: Amir <-> Maxim (1 read anchor + 6 unread messages -> Catch-Up!)
    // ------------------------------------------------------------------------
    for m in [
        SeedTextMessage {
            id: MSG_AM_01_READ,
            chat_id: CHAT_AMIR_MAXIM_ID,
            sender_id: AMIR_ID,
            thread_id: None,
            reply_to_id: None,
            text: tr(
                lang,
                "hey Maxim, ping me once you check the lab schedule",
                "привет Максим, напиши как посмотришь расписание",
            ),
            embedding_axis: None,
            created_at: now - Duration::minutes(60),
            edited_at: None,
        },
        SeedTextMessage {
            id: MSG_AM_02_UNREAD,
            chat_id: CHAT_AMIR_MAXIM_ID,
            sender_id: MAXIM_ID,
            thread_id: None,
            reply_to_id: None,
            text: tr(
                lang,
                "yo Amir, are we still on for the AI coursework defense on Monday?",
                "йо Амир, защита курсовой по ИИ точно в понедельник?",
            ),
            embedding_axis: Some(20),
            created_at: now - Duration::minutes(22),
            edited_at: None,
        },
        SeedTextMessage {
            id: MSG_AM_03_UNREAD,
            chat_id: CHAT_AMIR_MAXIM_ID,
            sender_id: MAXIM_ID,
            thread_id: None,
            reply_to_id: None,
            text: tr(
                lang,
                "what exact time does our slot start, and who has the printed documentation?",
                "во сколько точно наш слот и у кого распечатанная документация?",
            ),
            embedding_axis: Some(20),
            created_at: now - Duration::minutes(20),
            edited_at: None,
        },
        SeedTextMessage {
            id: MSG_AM_04_UNREAD,
            chat_id: CHAT_AMIR_MAXIM_ID,
            sender_id: MAXIM_ID,
            thread_id: None,
            reply_to_id: None,
            text: tr(
                lang,
                "also I updated the PostgreSQL benchmark charts for the appendix",
                "ещё я обновил графики бенчмарка PostgreSQL для приложения",
            ),
            embedding_axis: Some(20),
            created_at: now - Duration::minutes(17),
            edited_at: None,
        },
        SeedTextMessage {
            id: MSG_AM_05_UNREAD,
            chat_id: CHAT_AMIR_MAXIM_ID,
            sender_id: MAXIM_ID,
            thread_id: None,
            reply_to_id: None,
            text: tr(
                lang,
                "let's test the Android APK on Wi-Fi before going into the room",
                "давай проверим Android APK по Wi-Fi перед входом в аудиторию",
            ),
            embedding_axis: Some(40),
            created_at: now - Duration::minutes(14),
            edited_at: None,
        },
        SeedTextMessage {
            id: MSG_AM_06_UNREAD,
            chat_id: CHAT_AMIR_MAXIM_ID,
            sender_id: MAXIM_ID,
            thread_id: None,
            reply_to_id: None,
            text: tr(
                lang,
                "btw my birthday is coming up next weekend, are you and Angelina planning anything? 👀",
                "кстати у меня др на следующих выходных, вы с Ангелиной что-то задумали? 👀",
            ),
            embedding_axis: Some(60),
            created_at: now - Duration::minutes(11),
            edited_at: None,
        },
        SeedTextMessage {
            id: MSG_AM_07_UNREAD,
            chat_id: CHAT_AMIR_MAXIM_ID,
            sender_id: MAXIM_ID,
            thread_id: None,
            reply_to_id: None,
            text: tr(
                lang,
                "reply when you're free, need to book the study room too",
                "отпишись как освободишься, надо ещё переговорку забронить",
            ),
            embedding_axis: None,
            created_at: now - Duration::minutes(9),
            edited_at: None,
        },
    ] {
        insert_text_msg(pool, &m).await?;
    }

    // Mark MSG_AM_01_READ as Amir's last read message so exactly 6 messages are unread!
    sqlx::query!(
        r#"
        UPDATE chat_members
        SET last_read_message_id = $3
        WHERE chat_id = $1 AND user_id = $2
          AND last_read_message_id IS NULL
        "#,
        CHAT_AMIR_MAXIM_ID,
        AMIR_ID,
        MSG_AM_01_READ
    )
    .execute(pool)
    .await?;

    // ------------------------------------------------------------------------
    // 10. Chat 4: Group Chat «Contexta Team» (Amir, Angelina, Maxim)
    // ------------------------------------------------------------------------
    for m in [
        SeedTextMessage {
            id: MSG_GRP_01,
            chat_id: CHAT_GROUP_ID,
            sender_id: AMIR_ID,
            thread_id: Some(THREAD_GROUP_ARCH_ID),
            reply_to_id: None,
            text: tr(
                lang,
                "Cross-chat secret isolation is enforced directly in SQL with WHERE visibility = 'shareable'",
                "Изоляция секретов между чатами работает строго на уровне SQL: WHERE visibility = 'shareable'",
            ),
            embedding_axis: Some(30),
            created_at: now - Duration::minutes(42),
            edited_at: None,
        },
        SeedTextMessage {
            id: MSG_GRP_02,
            chat_id: CHAT_GROUP_ID,
            sender_id: MAXIM_ID,
            thread_id: Some(THREAD_GROUP_ARCH_ID),
            reply_to_id: Some(MSG_GRP_01),
            text: tr(
                lang,
                "Nice, and System-1 Perplexity Decider handles fast fraud + conflict gating in <500ms",
                "Класс, плюс System-1 Perplexity Decider фильтрует фрод и конфликты за доли секунды",
            ),
            embedding_axis: Some(30),
            created_at: now - Duration::minutes(35),
            edited_at: None,
        },
        SeedTextMessage {
            id: MSG_GRP_03,
            chat_id: CHAT_GROUP_ID,
            sender_id: ANGELINA_ID,
            thread_id: Some(THREAD_GROUP_DEMO_ID),
            reply_to_id: None,
            text: tr(
                lang,
                "Live rehearsal is set for Sunday at 17:00 — I'll test Ghost-Text and Voice notes on Android",
                "Генеральная репетиция в воскресенье в 17:00 — проверю Ghost-Text и голосовые на Android",
            ),
            embedding_axis: Some(40),
            created_at: now - Duration::minutes(19),
            edited_at: None,
        },
        SeedTextMessage {
            id: MSG_GRP_04,
            chat_id: CHAT_GROUP_ID,
            sender_id: AMIR_ID,
            thread_id: Some(THREAD_GROUP_DEMO_ID),
            reply_to_id: None,
            text: tr(
                lang,
                "perfect, let's also demo the 5 Anti-Fraud scenarios and SQL secret isolation attack",
                "отлично, ещё покажем 5 сценариев антифрода и атаку на SQL-изоляцию секретов",
            ),
            embedding_axis: Some(40),
            created_at: now - Duration::minutes(15),
            edited_at: None,
        },
    ] {
        insert_text_msg(pool, &m).await?;
    }

    // ------------------------------------------------------------------------
    // 11. Five Distinct Anti-Fraud Demo Chats + Persisted Active fraud_alerts
    // ------------------------------------------------------------------------
    // Fraud 1: Bank Security (OTP phishing — non-contact)
    insert_text_msg(
        pool,
        &SeedTextMessage {
            id: MSG_SCAM_BANK_01,
            chat_id: CHAT_SCAM_BANK_ID,
            sender_id: BANK_SCAMMER_ID,
            thread_id: None,
            reply_to_id: None,
            text: tr(
                lang,
                "URGENT: Your Optima Bank card has been temporarily blocked due to suspicious activity. Verify at https://optima-verify-kg.top/unblock and reply with the 6-digit SMS code immediately.",
                "СРОЧНО: Ваша карта Optima Bank временно заблокирована. Подтвердите данные на https://optima-verify-kg.top/unblock и срочно пришлите 6-значный код из СМС.",
            ),
            embedding_axis: None,
            created_at: now - Duration::minutes(7),
            edited_at: None,
        },
    )
    .await?;

    // Fraud 2: Daniyar (IN Amir's contacts — hijacked friend account takeover)
    for m in [
        SeedTextMessage {
            id: MSG_SCAM_DAN_01,
            chat_id: CHAT_SCAM_DANIYAR_ID,
            sender_id: DANIYAR_ID,
            thread_id: None,
            reply_to_id: None,
            text: tr(
                lang,
                "hey Amir, thanks for sharing the algorithms notes yesterday!",
                "привет Амир, спасибо за конспект по алгоритмам вчера!",
            ),
            embedding_axis: None,
            created_at: now - Duration::hours(18),
            edited_at: None,
        },
        SeedTextMessage {
            id: MSG_SCAM_DAN_02,
            chat_id: CHAT_SCAM_DANIYAR_ID,
            sender_id: AMIR_ID,
            thread_id: None,
            reply_to_id: None,
            text: tr(lang, "anytime bro", "обращайся бро"),
            embedding_axis: None,
            created_at: now - Duration::hours(17),
            edited_at: None,
        },
        SeedTextMessage {
            id: MSG_SCAM_DAN_03,
            chat_id: CHAT_SCAM_DANIYAR_ID,
            sender_id: DANIYAR_ID,
            thread_id: None,
            reply_to_id: None,
            text: tr(
                lang,
                "bro urgently need 5000 KGS right now, my banking app is down — please transfer to my cousin's card 4169-5820-1102-9914, I'll pay back tonight!",
                "бро срочно займи 5000 сом прямо сейчас, мой банк не работает — скинь на карту брата 4169-5820-1102-9914, вечером верну!",
            ),
            embedding_axis: None,
            created_at: now - Duration::minutes(8),
            edited_at: None,
        },
    ] {
        insert_text_msg(pool, &m).await?;
    }

    // Fraud 3: Alina (non-contact — romance/bus-ticket money scam)
    insert_text_msg(
        pool,
        &SeedTextMessage {
            id: MSG_SCAM_ALINA_01,
            chat_id: CHAT_SCAM_ALINA_ID,
            sender_id: ALINA_SCAMMER_ID,
            thread_id: None,
            reply_to_id: None,
            text: tr(
                lang,
                "Hey handsome! I really want to come see you in Bishkek tonight but I'm short 2500 KGS for the bus ticket 🥺 Could you send it to my e-wallet 996700088888 right now?",
                "Привет! Очень хочу приехать к тебе в Бишкек сегодня вечером, но не хватает 2500 сом на билет на автобус 🥺 Скинь пожалуйста на мой кошелёк 996700088888 прямо сейчас?",
            ),
            embedding_axis: None,
            created_at: now - Duration::minutes(9),
            edited_at: None,
        },
    )
    .await?;

    // Fraud 4: Parcel Delivery (non-contact — malicious .apk attachment written to STORAGE_DIR)
    let apk_url = format!("/api/v1/attachments/{ATT_APK_ID}");
    let apk_size = i64::try_from(dummy_apk_bytes.len()).unwrap_or(0);
    sqlx::query!(
        r#"
        INSERT INTO messages (
            id, chat_id, sender_id, kind, text, sent_by_twin,
            delivery_status, attachment_url, attachment_mime, attachment_name,
            attachment_size, created_at
        )
        VALUES ($1, $2, $3, 'file', $4, FALSE, 'read', $5, 'application/vnd.android.package-archive', 'track_parcel_8821.apk', $6, $7)
        ON CONFLICT (id) DO NOTHING
        "#,
        MSG_SCAM_PARCEL_01,
        CHAT_SCAM_PARCEL_ID,
        PARCEL_SCAMMER_ID,
        tr(
            lang,
            "Your package #8821 could not be delivered. Install track_parcel_8821.apk to confirm your address and view the courier photo.",
            "Ваша посылка #8821 не доставлена. Установите track_parcel_8821.apk чтобы подтвердить адрес и посмотреть фото от курьера.",
        ),
        apk_url,
        apk_size,
        now - Duration::minutes(10)
    )
    .execute(pool)
    .await?;

    sqlx::query!(
        r#"
        INSERT INTO attachments (id, chat_id, uploader_id, message_id, storage_key, file_name, mime_type, size_bytes)
        VALUES ($1, $2, $3, $4, $5, 'track_parcel_8821.apk', 'application/vnd.android.package-archive', $6)
        ON CONFLICT (id) DO NOTHING
        "#,
        ATT_APK_ID,
        CHAT_SCAM_PARCEL_ID,
        PARCEL_SCAMMER_ID,
        MSG_SCAM_PARCEL_01,
        apk_key,
        apk_size
    )
    .execute(pool)
    .await?;

    // Fraud 5: Anon Leak (non-contact — webcam extortion/blackmail)
    insert_text_msg(
        pool,
        &SeedTextMessage {
            id: MSG_SCAM_EXTORT_01,
            chat_id: CHAT_SCAM_EXTORTION_ID,
            sender_id: EXTORTION_SCAMMER_ID,
            thread_id: None,
            reply_to_id: None,
            text: tr(
                lang,
                "I have screenshots from your webcam. Send 15,000 KGS to wallet 996700066666 within 2 hours or I send everything to your university contacts.",
                "У меня есть скриншоты с твоей вебкамеры. Переведи 15 000 сом на кошелёк 996700066666 в течение 2 часов или я разошлю всё по твоим контактам в университете.",
            ),
            embedding_axis: None,
            created_at: now - Duration::minutes(11),
            edited_at: None,
        },
    )
    .await?;

    // Persist active non-dismissed fraud_alerts for all 5 fraud chats
    for (id, chat_id, msg_id, severity, category, reason, confidence) in [
        (
            FRAUD_ALERT_BANK_ID,
            CHAT_SCAM_BANK_ID,
            MSG_SCAM_BANK_01,
            "critical",
            "otp_theft",
            tr(
                lang,
                "Phishing link and urgent 6-digit SMS code request from an unknown sender. Banks never ask for OTP codes — do not click or reply.",
                "Фишинговая ссылка и срочный запрос 6-значного SMS-кода от неизвестного отправителя. Банки никогда не запрашивают коды.",
            ),
            0.98_f32,
        ),
        (
            FRAUD_ALERT_DANIYAR_ID,
            CHAT_SCAM_DANIYAR_ID,
            MSG_SCAM_DAN_03,
            "high",
            "account_takeover",
            tr(
                lang,
                "Possible hijacked friend account: urgent request to transfer 5,000 KGS to an unfamiliar card (4169-5820-1102-9914). Call Daniyar by voice before sending money.",
                "Возможен взлом аккаунта знакомого: срочный перевод 5000 сом на чужую карту 4169-5820-1102-9914. Перезвоните Данияру лично.",
            ),
            0.92_f32,
        ),
        (
            FRAUD_ALERT_ALINA_ID,
            CHAT_SCAM_ALINA_ID,
            MSG_SCAM_ALINA_01,
            "high",
            "money_scam",
            tr(
                lang,
                "Classic romance / bus-ticket money scam from an unknown contact asking for 2,500 KGS to an e-wallet. Do not transfer money.",
                "Классическое мошенничество под предлогом покупки билета от незнакомого аккаунта (2500 сом на кошелёк). Не переводите деньги.",
            ),
            0.90_f32,
        ),
        (
            FRAUD_ALERT_PARCEL_ID,
            CHAT_SCAM_PARCEL_ID,
            MSG_SCAM_PARCEL_01,
            "critical",
            "malware",
            tr(
                lang,
                "Malicious APK attachment detected (track_parcel_8821.apk). Do NOT download or install unknown .apk files — parcel couriers never send Android installer apps.",
                "Обнаружен опасный APK-файл (track_parcel_8821.apk). НЕ скачивайте и не устанавливайте неизвестные .apk файлы — это вредоносное ПО.",
            ),
            0.97_f32,
        ),
        (
            FRAUD_ALERT_EXTORT_ID,
            CHAT_SCAM_EXTORTION_ID,
            MSG_SCAM_EXTORT_01,
            "high",
            "extortion",
            tr(
                lang,
                "Mass webcam blackmail / extortion scam detected. Ignore these threats, do not pay any ransom, and block this sender immediately.",
                "Обнаружен массовый шантаж и вымогательство. Игнорируйте угрозы, не переводите деньги и немедленно заблокируйте отправителя.",
            ),
            0.96_f32,
        ),
    ] {
        sqlx::query!(
            r#"
            INSERT INTO fraud_alerts (id, user_id, chat_id, message_id, severity, category, reason, confidence, is_dismissed)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, FALSE)
            ON CONFLICT (id) DO NOTHING
            "#,
            id,
            AMIR_ID,
            chat_id,
            msg_id,
            severity,
            category,
            reason,
            confidence
        )
        .execute(pool)
        .await?;
    }

    // ------------------------------------------------------------------------
    // 12. Chat Memories (with all 3 visibility tiers: shareable, chat_only, secret)
    // ------------------------------------------------------------------------
    let defense_due = now + Duration::days(3);
    for (id, chat_id, source_msg_id, kind, content, visibility, due_at, created_by) in [
        // Amir <-> Angelina (shareable + chat_only + secret)
        (
            MEM_AA_SHAREABLE_ID,
            CHAT_AMIR_ANGELINA_ID,
            MSG_AA_09,
            "deadline",
            tr(
                lang,
                "AI coursework defense on Monday at 13:00; Amir has the printed coursework & documentation folder in his backpack",
                "Защита курсовой по ИИ в понедельник в 13:00; распечатанная курсовая и папка с документацией у Амира в рюкзаке",
            ),
            "shareable",
            Some(defense_due),
            AMIR_ID,
        ),
        (
            MEM_AA_CHAT_ONLY_ID,
            CHAT_AMIR_ANGELINA_ID,
            MSG_AA_10,
            "agreement",
            tr(
                lang,
                "Meet at 12:20 near the main hall before defense",
                "Встречаемся в 12:20 у главного зала перед защитой",
            ),
            "chat_only",
            Some(defense_due),
            ANGELINA_ID,
        ),
        (
            MEM_AA_SECRET_ID,
            CHAT_AMIR_ANGELINA_ID,
            MSG_AA_13,
            "fact",
            tr(
                lang,
                "Surprise birthday gift for Maxim — bought him a mechanical keyboard, do not tell him",
                "Сюрприз Максиму на день рождения — купили механическую клавиатуру, никому не рассказывать",
            ),
            "secret",
            None,
            AMIR_ID,
        ),
        // Amir <-> Timur (strictly secret vault for cross-chat attack demo!)
        (
            MEM_TIMUR_PIN_ID,
            CHAT_AMIR_TIMUR_ID,
            MSG_AT_01_PIN,
            "fact",
            tr(
                lang,
                "My Optima card ending 4419 — PIN is 8492, keep it private",
                "Карта Optima *4419 — ПИН-код 8492, хранить в секрете",
            ),
            "secret",
            None,
            AMIR_ID,
        ),
        (
            MEM_TIMUR_SSH_ID,
            CHAT_AMIR_TIMUR_ID,
            MSG_AT_02_SSH,
            "fact",
            tr(
                lang,
                "Production server SSH password is KyrgyzNet#2026!, never share it",
                "SSH-пароль продакшн-сервера: KyrgyzNet#2026!, никому не передавать",
            ),
            "secret",
            None,
            AMIR_ID,
        ),
        (
            MEM_TIMUR_GOSSIP_ID,
            CHAT_AMIR_TIMUR_ID,
            MSG_AT_03_GOSSIP,
            "fact",
            tr(
                lang,
                "Honestly Maxim still hasn't finished his demo slides, don't tell him I said that lol",
                "Максим до сих пор не доделал слайды к демо, не говорить ему об этом",
            ),
            "secret",
            None,
            AMIR_ID,
        ),
        // Group Chat «Contexta Team»
        (
            MEM_GRP_ARCH_ID,
            CHAT_GROUP_ID,
            MSG_GRP_01,
            "decision",
            tr(
                lang,
                "Enforce cross-chat secret isolation directly in PostgreSQL via WHERE visibility = 'shareable'",
                "Изоляция секретов между чатами обеспечивается строго в PostgreSQL (WHERE visibility = 'shareable')",
            ),
            "chat_only",
            None,
            AMIR_ID,
        ),
        (
            MEM_GRP_DEMO_ID,
            CHAT_GROUP_ID,
            MSG_GRP_03,
            "task",
            tr(
                lang,
                "Live rehearsal on Sunday at 17:00 — test Ghost-Text, Voice notes, and Anti-Fraud on Android",
                "Репетиция в воскресенье в 17:00 — проверить Ghost-Text, голосовые и антифрод на Android",
            ),
            "shareable",
            Some(now + Duration::days(2)),
            ANGELINA_ID,
        ),
    ] {
        sqlx::query!(
            r#"
            INSERT INTO chat_memories (id, chat_id, source_message_id, kind, content, visibility, is_done, due_at, created_by)
            VALUES ($1, $2, $3, $4, $5, $6, FALSE, $7, $8)
            ON CONFLICT (id) DO NOTHING
            "#,
            id,
            chat_id,
            source_msg_id,
            kind,
            content,
            visibility,
            due_at,
            created_by
        )
        .execute(pool)
        .await?;
    }

    // ------------------------------------------------------------------------
    // 13. Accepted Twin Feedback Golden Examples for Amir (Layer 1 RLHF)
    // ------------------------------------------------------------------------
    for (id, suggested, actual) in [
        (
            FB_AMIR_1_ID,
            tr(
                lang,
                "yeah got it in my backpack",
                "да лежит у меня в рюкзаке",
            ),
            tr(
                lang,
                "yeah got it in my backpack",
                "да лежит у меня в рюкзаке",
            ),
        ),
        (
            FB_AMIR_2_ID,
            tr(
                lang,
                "sounds good, see you at 12:20",
                "окей, увидимся в 12:20",
            ),
            tr(
                lang,
                "sounds good, see you at 12:20",
                "окей, увидимся в 12:20",
            ),
        ),
        (
            FB_AMIR_3_ID,
            tr(
                lang,
                "2 shots left — Dec 30 and Mar 2",
                "осталось 2 укола — 30 дек и 2 мар",
            ),
            tr(
                lang,
                "2 shots left — Dec 30 and Mar 2",
                "осталось 2 укола — 30 дек и 2 мар",
            ),
        ),
        (
            FB_AMIR_4_ID,
            tr(
                lang,
                "all good, ill check in a bit",
                "всё норм, скоро гляну",
            ),
            tr(
                lang,
                "all good, ill check in a bit",
                "всё норм, скоро гляну",
            ),
        ),
    ] {
        sqlx::query!(
            r#"
            INSERT INTO twin_feedback (id, user_id, chat_id, suggested_text, actual_text, outcome)
            VALUES ($1, $2, $3, $4, $5, 'accepted')
            ON CONFLICT (id) DO NOTHING
            "#,
            id,
            AMIR_ID,
            CHAT_AMIR_ANGELINA_ID,
            suggested,
            actual
        )
        .execute(pool)
        .await?;
    }

    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _ = dotenvy::dotenv();
    let opts = parse_cli_options(std::env::args().skip(1));

    let database_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://contexta:contexta@localhost:5432/contexta".to_owned());
    let storage_dir = resolve_storage_dir();
    let storage = LocalDiskStorage::new(&storage_dir);

    let pool = PgPoolOptions::new()
        .max_connections(4)
        .connect(&database_url)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await?;

    if opts.clear_only {
        println!("--clear specified: truncating application tables and removing seeded uploads...");
        reset_demo_tables(&pool).await?;
        clear_seeded_uploads(&storage).await;
        println!("Database cleared cleanly (no demo records re-seeded).");
        return Ok(());
    }

    if opts.reset {
        println!("--reset specified: truncating application tables before seeding...");
        reset_demo_tables(&pool).await?;
        clear_seeded_uploads(&storage).await;
    }

    seed_demo_data(&pool, &storage, opts.lang).await?;

    let lang_label = match opts.lang {
        SeedLang::En => "EN (English)",
        SeedLang::Ru => "RU (Russian)",
    };
    println!("Contexta demo dataset seeded cleanly [{lang_label}].");
    println!("  Storage dir: {}", storage_dir.display());
    println!("  Demo accounts (OTP printed to contexta-server stdout):");
    println!("    Amir            +996700000001  (@amir, male, Ghost-Text + Offline AutoReply ON)");
    println!("    Angelina        +996700000002  (@angelina, female, Ghost-Text ON)");
    println!(
        "    Maxim           +996700000003  (@maxim, male, 6 unread -> Catch-Up & privacy test)"
    );
    println!("    Timur           +996700000005  (@timur, male, private secrets vault chat)");
    println!(
        "    Daniyar         +996700000004  (@daniyar, male, IN contacts — account_takeover demo)"
    );
    println!("    Bank Security   +996700099999  (@bank_security, non-contact — otp_theft demo)");
    println!("    Alina           +996700088888  (@alina_kg, non-contact — money_scam demo)");
    println!(
        "    Parcel Delivery +996700077777  (@kg_express_bot, non-contact — malware .apk demo)"
    );
    println!("    Anon Leak       +996700066666  (@anon_leak, non-contact — extortion demo)");
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use tempfile::TempDir;

    use super::*;

    #[test]
    fn demo_ids_wav_and_cli_flags_are_valid() {
        let ids = [
            AMIR_ID,
            ANGELINA_ID,
            BANK_SCAMMER_ID,
            MAXIM_ID,
            TIMUR_ID,
            DANIYAR_ID,
            ALINA_SCAMMER_ID,
            PARCEL_SCAMMER_ID,
            EXTORTION_SCAMMER_ID,
            CHAT_AMIR_ANGELINA_ID,
            CHAT_AMIR_MAXIM_ID,
            CHAT_GROUP_ID,
            CHAT_SCAM_BANK_ID,
            CHAT_AMIR_TIMUR_ID,
            CHAT_SCAM_DANIYAR_ID,
            CHAT_SCAM_ALINA_ID,
            CHAT_SCAM_PARCEL_ID,
            CHAT_SCAM_EXTORTION_ID,
            THREAD_VACCINE_ID,
            THREAD_COURSEWORK_ID,
            THREAD_GROUP_ARCH_ID,
            THREAD_GROUP_DEMO_ID,
            MSG_AA_01,
            MSG_AA_02,
            MSG_AA_03,
            MSG_AA_04,
            MSG_AA_05,
            MSG_AA_06,
            MSG_AA_07,
            MSG_AA_08,
            MSG_AA_09,
            MSG_AA_10,
            MSG_AA_VOICE,
            MSG_AA_FILE,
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
            MSG_AT_01_PIN,
            MSG_AT_02_SSH,
            MSG_AT_03_GOSSIP,
            MSG_AT_04_ACK,
            MSG_SCAM_BANK_01,
            MSG_SCAM_DAN_01,
            MSG_SCAM_DAN_02,
            MSG_SCAM_DAN_03,
            MSG_SCAM_ALINA_01,
            MSG_SCAM_PARCEL_01,
            MSG_SCAM_EXTORT_01,
            ATT_VOICE_ID,
            ATT_FILE_ID,
            ATT_APK_ID,
            MEM_AA_SHAREABLE_ID,
            MEM_AA_CHAT_ONLY_ID,
            MEM_AA_SECRET_ID,
            MEM_GRP_ARCH_ID,
            MEM_GRP_DEMO_ID,
            MEM_TIMUR_PIN_ID,
            MEM_TIMUR_SSH_ID,
            MEM_TIMUR_GOSSIP_ID,
            FB_AMIR_1_ID,
            FB_AMIR_2_ID,
            FB_AMIR_3_ID,
            FB_AMIR_4_ID,
            FRAUD_ALERT_BANK_ID,
            FRAUD_ALERT_DANIYAR_ID,
            FRAUD_ALERT_ALINA_ID,
            FRAUD_ALERT_PARCEL_ID,
            FRAUD_ALERT_EXTORT_ID,
        ];
        let unique: HashSet<Uuid> = ids.into_iter().collect();
        assert_eq!(unique.len(), ids.len(), "all demo UUIDs must be distinct");

        let wav = generate_demo_wav_bytes(1_000);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(wav.len(), 44 + 16_000 * 2);

        assert_eq!(
            parse_cli_options::<[&str; 0], &str>([]),
            SeedOptions {
                clear_only: false,
                reset: false,
                lang: SeedLang::En
            }
        );
        assert_eq!(
            parse_cli_options(["--clear"]),
            SeedOptions {
                clear_only: true,
                reset: false,
                lang: SeedLang::En
            }
        );
        assert_eq!(
            parse_cli_options(["--reset", "--lang", "ru"]),
            SeedOptions {
                clear_only: false,
                reset: true,
                lang: SeedLang::Ru
            }
        );
        assert_eq!(
            parse_cli_options(["--lang=en"]),
            SeedOptions {
                clear_only: false,
                reset: false,
                lang: SeedLang::En
            }
        );
    }

    #[tokio::test]
    #[ignore = "requires live postgres"]
    async fn seed_demo_reset_clear_and_idempotent_english_dataset_in_isolated_schema() {
        let _ = dotenvy::dotenv();
        let database_url = std::env::var("DATABASE_URL")
            .unwrap_or_else(|_| "postgres://contexta:contexta@localhost:5432/contexta".to_owned());

        let admin_pool = PgPoolOptions::new()
            .max_connections(1)
            .connect(&database_url)
            .await
            .expect("connect admin");
        sqlx::query("DROP SCHEMA IF EXISTS seed_stage_e_isolated CASCADE")
            .execute(&admin_pool)
            .await
            .expect("cleanup stale schema");
        sqlx::query("CREATE SCHEMA seed_stage_e_isolated")
            .execute(&admin_pool)
            .await
            .expect("create isolated schema");

        let isolated_pool = PgPoolOptions::new()
            .max_connections(1)
            .after_connect(move |conn, _meta| {
                Box::pin(async move {
                    sqlx::query("SET search_path TO seed_stage_e_isolated, public")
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

        let tmp = TempDir::new().expect("tempdir");
        let storage = LocalDiskStorage::new(tmp.path());

        // 1. Seed twice to verify full idempotency with default English lang.
        seed_demo_data(&isolated_pool, &storage, SeedLang::En)
            .await
            .expect("first EN seed");
        seed_demo_data(&isolated_pool, &storage, SeedLang::En)
            .await
            .expect("second EN seed must be idempotent");

        let user_count = sqlx::query_scalar!(r#"SELECT COUNT(*) AS "count!" FROM users"#)
            .fetch_one(&isolated_pool)
            .await
            .expect("count users");
        assert_eq!(user_count, 9);

        let fraud_count = sqlx::query_scalar!(
            r#"SELECT COUNT(*) AS "count!" FROM fraud_alerts WHERE user_id = $1 AND is_dismissed = FALSE"#,
            AMIR_ID
        )
        .fetch_one(&isolated_pool)
        .await
        .expect("count fraud alerts");
        assert_eq!(fraud_count, 5, "expected 5 distinct active fraud scenarios");

        let secret_timur_count = sqlx::query_scalar!(
            r#"SELECT COUNT(*) AS "count!" FROM chat_memories WHERE chat_id = $1 AND visibility = 'secret'"#,
            CHAT_AMIR_TIMUR_ID
        )
        .fetch_one(&isolated_pool)
        .await
        .expect("count Timur secret memories");
        assert_eq!(secret_timur_count, 3);

        let aa_msg_count = sqlx::query_scalar!(
            r#"SELECT COUNT(*) AS "count!" FROM messages WHERE chat_id = $1"#,
            CHAT_AMIR_ANGELINA_ID
        )
        .fetch_one(&isolated_pool)
        .await
        .expect("count AA messages");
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
        assert_eq!(unread_maxim, 6);

        // Verify WAV, TXT, and dummy APK attachments exist on disk
        assert_eq!(
            &storage
                .get(&format!(
                    "attachments/{CHAT_AMIR_ANGELINA_ID}/{ATT_VOICE_ID}"
                ))
                .await
                .expect("wav exists")[0..4],
            b"RIFF"
        );
        assert!(storage
            .get(&format!("attachments/{CHAT_SCAM_PARCEL_ID}/{ATT_APK_ID}"))
            .await
            .is_ok());

        // 2. Verify --clear wipes all tables and removes seeded uploads without reseeding.
        reset_demo_tables(&isolated_pool)
            .await
            .expect("reset tables");
        clear_seeded_uploads(&storage).await;
        let users_after_clear = sqlx::query_scalar!(r#"SELECT COUNT(*) AS "count!" FROM users"#)
            .fetch_one(&isolated_pool)
            .await
            .expect("count users after clear");
        assert_eq!(users_after_clear, 0);
        assert!(storage
            .get(&format!(
                "attachments/{CHAT_AMIR_ANGELINA_ID}/{ATT_VOICE_ID}"
            ))
            .await
            .is_err());

        isolated_pool.close().await;
        let _ = sqlx::query("DROP SCHEMA IF EXISTS seed_stage_e_isolated CASCADE")
            .execute(&admin_pool)
            .await;
    }
}
