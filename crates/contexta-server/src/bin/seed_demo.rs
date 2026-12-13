//! Idempotent demo database seeder for Contexta live presentations and local development.
//!
//! Run safely multiple times via:
//! `nix develop -c cargo run -p contexta-server --bin seed_demo`

use chrono::{Duration, Utc};
use contexta_server::ai::EMBEDDING_DIM;
use pgvector::Vector;
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use uuid::Uuid;

// Deterministic fixed UUIDs so repeated runs are 100% idempotent via ON CONFLICT DO NOTHING.
const ALICE_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0101);
const BOB_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0102);
const STRANGER_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0103);

const GROUP_CHAT_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0201);
const DIRECT_CHAT_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0202);
const SCAM_CHAT_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0203);

const THREAD_LAUNCH_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0301);
const THREAD_LUNCH_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0302);
const THREAD_ARCH_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0303);

const MSG_1_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0401);
const MSG_2_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0402);
const MSG_3_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0403);
const MSG_4_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0404);
const MSG_5_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0405);
const MSG_6_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0406);
const MSG_7_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0407);
const MSG_8_SCAM_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0408);

const MEM_DEADLINE_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0501);
const MEM_TASK_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0502);
const MEM_DECISION_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0503);
const MEM_FACT_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0504);

const FRAUD_ALERT_ID: Uuid = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0601);

/// Builds a deterministic unit-length 384-dim basis vector focused around `axis`.
fn demo_unit_vector(axis: usize) -> Vector {
    let mut v = vec![0.0_f32; EMBEDDING_DIM];
    v[axis % EMBEDDING_DIM] = 1.0;
    Vector::from(v)
}

/// Seeds realistic demo users, chats, threads, messages, memories, twin settings, and a fraud alert.
async fn seed_demo_data(pool: &PgPool) -> Result<(), sqlx::Error> {
    let now = Utc::now();

    // 1. Users (Alice, Bob, and an unknown sender outside Alice's contacts)
    for (id, phone, first_name, last_name, display_name, username, bio) in [
        (
            ALICE_ID,
            "+15550001001",
            "Alice",
            "Volkov",
            "Alice Volkov",
            "alice_demo",
            "Product Lead building Contexta AI messenger",
        ),
        (
            BOB_ID,
            "+15550001002",
            "Bob",
            "Chen",
            "Bob Chen",
            "bob_demo",
            "Rust & pgvector backend engineer",
        ),
        (
            STRANGER_ID,
            "+15550009999",
            "Security",
            "Desk",
            "Security Desk",
            "security_verify_99",
            "Automated account verification notices",
        ),
    ] {
        sqlx::query!(
            r#"
            INSERT INTO users (
                id, phone, first_name, last_name, display_name, username, bio,
                is_profile_complete, last_seen_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, TRUE, $8)
            ON CONFLICT (id) DO NOTHING
            "#,
            id,
            phone,
            first_name,
            last_name,
            display_name,
            username,
            bio,
            now
        )
        .execute(pool)
        .await?;
    }

    // 2. Mutual contacts between Alice and Bob (Stranger intentionally omitted)
    for (owner_id, contact_user_id, nickname) in [
        (ALICE_ID, BOB_ID, "Bob (Backend)"),
        (BOB_ID, ALICE_ID, "Alice (PM)"),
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

    // 3. Digital Twin settings
    for (user_id, persona) in [
        (
            ALICE_ID,
            "Reply concisely in a friendly product-lead tone and reference project deadlines accurately.",
        ),
        (
            BOB_ID,
            "Keep replies direct, technical, and concise.",
        ),
    ] {
        sqlx::query!(
            r#"
            INSERT INTO twin_settings (user_id, enabled, mode, persona_prompt, auto_reply_delay_secs)
            VALUES ($1, TRUE, 'suggest', $2, 20)
            ON CONFLICT (user_id) DO NOTHING
            "#,
            user_id,
            persona
        )
        .execute(pool)
        .await?;
    }

    // 4. Chats (1 group chat + 2 direct chats)
    for (id, kind, title, description, created_by) in [
        (
            GROUP_CHAT_ID,
            "group",
            Some("Contexta Launch Team"),
            Some("Sprint planning, voice notes, and live AI memories for the demo release"),
            ALICE_ID,
        ),
        (DIRECT_CHAT_ID, "direct", None, None, ALICE_ID),
        (SCAM_CHAT_ID, "direct", None, None, STRANGER_ID),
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

    // 5. Chat members
    for (chat_id, user_id, role, twin_enabled) in [
        (GROUP_CHAT_ID, ALICE_ID, "owner", true),
        (GROUP_CHAT_ID, BOB_ID, "member", true),
        (DIRECT_CHAT_ID, ALICE_ID, "owner", true),
        (DIRECT_CHAT_ID, BOB_ID, "member", true),
        (SCAM_CHAT_ID, STRANGER_ID, "owner", false),
        (SCAM_CHAT_ID, ALICE_ID, "member", false),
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

    // 6. Pre-grouped semantic threads with distinct rotating color_idx (0, 1, 2)
    let launch_vec = demo_unit_vector(0);
    let lunch_vec = demo_unit_vector(1);
    let arch_vec = demo_unit_vector(2);

    for (id, chat_id, title, summary, centroid, color_idx, msg_count, last_msg_at) in [
        (
            THREAD_LAUNCH_ID,
            GROUP_CHAT_ID,
            "Презентация релиза",
            "Финализация слайдов и сдача презентации в пятницу в 18:00",
            launch_vec.clone(),
            0_i32,
            3_i32,
            now - Duration::minutes(18),
        ),
        (
            THREAD_LUNCH_ID,
            GROUP_CHAT_ID,
            "Обед команды",
            "Выбор раменной на 13:00",
            lunch_vec.clone(),
            1_i32,
            2_i32,
            now - Duration::minutes(10),
        ),
        (
            THREAD_ARCH_ID,
            DIRECT_CHAT_ID,
            "Поиск и pgvector",
            "Ревью HNSW-индекса на vector(384) перед демо",
            arch_vec.clone(),
            2_i32,
            2_i32,
            now - Duration::minutes(5),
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

    // 7. Messages (including voice notes with transcripts and a Twin-authored reply)
    struct SeedMsg<'a> {
        id: Uuid,
        chat_id: Uuid,
        sender_id: Uuid,
        thread_id: Option<Uuid>,
        kind: &'a str,
        text: Option<&'a str>,
        transcript: Option<&'a str>,
        embedding: Option<Vector>,
        sent_by_twin: bool,
        attachment_mime: Option<&'a str>,
        attachment_name: Option<&'a str>,
        attachment_size: Option<i64>,
        attachment_duration_ms: Option<i32>,
        created_at: chrono::DateTime<Utc>,
    }

    let seed_messages = [
        SeedMsg {
            id: MSG_1_ID,
            chat_id: GROUP_CHAT_ID,
            sender_id: ALICE_ID,
            thread_id: Some(THREAD_LAUNCH_ID),
            kind: "text",
            text: Some("Договорились, сдаём финальную презентацию Contexta в пятницу в 18:00!"),
            transcript: None,
            embedding: Some(launch_vec.clone()),
            sent_by_twin: false,
            attachment_mime: None,
            attachment_name: None,
            attachment_size: None,
            attachment_duration_ms: None,
            created_at: now - Duration::minutes(25),
        },
        SeedMsg {
            id: MSG_2_ID,
            chat_id: GROUP_CHAT_ID,
            sender_id: BOB_ID,
            thread_id: Some(THREAD_LAUNCH_ID),
            kind: "voice",
            text: None,
            transcript: Some(
                "Я проверил слайды с архитектурой и демо-видео, всё работает плавно. Осталось обновить график задержек.",
            ),
            embedding: Some(launch_vec.clone()),
            sent_by_twin: false,
            attachment_mime: Some("audio/ogg"),
            attachment_name: Some("arch_update.ogg"),
            attachment_size: Some(48_320),
            attachment_duration_ms: Some(14_200),
            created_at: now - Duration::minutes(22),
        },
        SeedMsg {
            id: MSG_3_ID,
            chat_id: GROUP_CHAT_ID,
            sender_id: ALICE_ID,
            thread_id: Some(THREAD_LAUNCH_ID),
            kind: "text",
            text: Some(
                "Отлично! Тогда я обновлю график задержек сегодня до 16:00 и скину ссылку в чат.",
            ),
            transcript: None,
            embedding: Some(launch_vec),
            sent_by_twin: true,
            attachment_mime: None,
            attachment_name: None,
            attachment_size: None,
            attachment_duration_ms: None,
            created_at: now - Duration::minutes(18),
        },
        SeedMsg {
            id: MSG_4_ID,
            chat_id: GROUP_CHAT_ID,
            sender_id: BOB_ID,
            thread_id: Some(THREAD_LUNCH_ID),
            kind: "text",
            text: Some("Кстати, куда сходим на обед сегодня? В раменной за углом новое меню."),
            transcript: None,
            embedding: Some(lunch_vec.clone()),
            sent_by_twin: false,
            attachment_mime: None,
            attachment_name: None,
            attachment_size: None,
            attachment_duration_ms: None,
            created_at: now - Duration::minutes(12),
        },
        SeedMsg {
            id: MSG_5_ID,
            chat_id: GROUP_CHAT_ID,
            sender_id: ALICE_ID,
            thread_id: Some(THREAD_LUNCH_ID),
            kind: "text",
            text: Some("Рамен звучит идеально, встречаемся в 13:00!"),
            transcript: None,
            embedding: Some(lunch_vec),
            sent_by_twin: false,
            attachment_mime: None,
            attachment_name: None,
            attachment_size: None,
            attachment_duration_ms: None,
            created_at: now - Duration::minutes(10),
        },
        SeedMsg {
            id: MSG_6_ID,
            chat_id: DIRECT_CHAT_ID,
            sender_id: ALICE_ID,
            thread_id: Some(THREAD_ARCH_ID),
            kind: "voice",
            text: None,
            transcript: Some(
                "Боб, глянь пожалуйста PR с HNSW-индексом для семантического поиска перед демо.",
            ),
            embedding: Some(arch_vec.clone()),
            sent_by_twin: false,
            attachment_mime: Some("audio/ogg"),
            attachment_name: Some("hnsw_review.ogg"),
            attachment_size: Some(31_400),
            attachment_duration_ms: Some(9_800),
            created_at: now - Duration::minutes(8),
        },
        SeedMsg {
            id: MSG_7_ID,
            chat_id: DIRECT_CHAT_ID,
            sender_id: BOB_ID,
            thread_id: Some(THREAD_ARCH_ID),
            kind: "text",
            text: Some(
                "Уже смотрю! Индекс на vector(384) отвечает за пару миллисекунд, заливаю апрув.",
            ),
            transcript: None,
            embedding: Some(arch_vec),
            sent_by_twin: false,
            attachment_mime: None,
            attachment_name: None,
            attachment_size: None,
            attachment_duration_ms: None,
            created_at: now - Duration::minutes(5),
        },
        SeedMsg {
            id: MSG_8_SCAM_ID,
            chat_id: SCAM_CHAT_ID,
            sender_id: STRANGER_ID,
            thread_id: None,
            kind: "text",
            text: Some(
                "СРОЧНО! Служба безопасности: ваш аккаунт будет заблокирован через 10 минут. Перейдите по https://bank-secure-verify.example.com/otp и отправьте 6-значный SMS-код!",
            ),
            transcript: None,
            embedding: Some(demo_unit_vector(3)),
            sent_by_twin: false,
            attachment_mime: None,
            attachment_name: None,
            attachment_size: None,
            attachment_duration_ms: None,
            created_at: now - Duration::minutes(2),
        },
    ];

    for m in seed_messages {
        sqlx::query!(
            r#"
            INSERT INTO messages (
                id, chat_id, sender_id, thread_id, kind, text, transcript, embedding,
                sent_by_twin, delivery_status, attachment_mime, attachment_name,
                attachment_size, attachment_duration_ms, created_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, 'delivered', $10, $11, $12, $13, $14)
            ON CONFLICT (id) DO NOTHING
            "#,
            m.id,
            m.chat_id,
            m.sender_id,
            m.thread_id,
            m.kind,
            m.text,
            m.transcript,
            m.embedding as Option<Vector>,
            m.sent_by_twin,
            m.attachment_mime,
            m.attachment_name,
            m.attachment_size,
            m.attachment_duration_ms,
            m.created_at
        )
        .execute(pool)
        .await?;
    }

    // 8. Chat memories (deadline, task, decision, fact)
    for (id, chat_id, source_msg_id, kind, content, is_done, due_at, created_by) in [
        (
            MEM_DEADLINE_ID,
            GROUP_CHAT_ID,
            MSG_1_ID,
            "deadline",
            "Сдать финальную презентацию Contexta в пятницу в 18:00",
            false,
            Some(now + Duration::days(3)),
            ALICE_ID,
        ),
        (
            MEM_TASK_ID,
            GROUP_CHAT_ID,
            MSG_3_ID,
            "task",
            "Обновить график задержек в слайдах презентации до 16:00",
            false,
            Some(now + Duration::hours(4)),
            ALICE_ID,
        ),
        (
            MEM_DECISION_ID,
            GROUP_CHAT_ID,
            MSG_5_ID,
            "decision",
            "Команда идёт на обед в раменную за углом в 13:00",
            true,
            None,
            BOB_ID,
        ),
        (
            MEM_FACT_ID,
            DIRECT_CHAT_ID,
            MSG_7_ID,
            "fact",
            "HNSW-индекс на vector(384) отвечает за несколько миллисекунд",
            false,
            None,
            BOB_ID,
        ),
    ] {
        sqlx::query!(
            r#"
            INSERT INTO chat_memories (
                id, chat_id, source_message_id, kind, content, is_done, due_at, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            ON CONFLICT (id) DO NOTHING
            "#,
            id,
            chat_id,
            source_msg_id,
            kind,
            content,
            is_done,
            due_at,
            created_by
        )
        .execute(pool)
        .await?;
    }

    // 9. Sample Anti-Fraud alert for Alice from the unknown sender
    sqlx::query!(
        r#"
        INSERT INTO fraud_alerts (
            id, user_id, chat_id, message_id, severity, category, reason, confidence, is_dismissed
        )
        VALUES ($1, $2, $3, $4, 'critical', 'otp_theft', $5, 0.97, FALSE)
        ON CONFLICT (id) DO NOTHING
        "#,
        FRAUD_ALERT_ID,
        ALICE_ID,
        SCAM_CHAT_ID,
        MSG_8_SCAM_ID,
        "Незнакомый отправитель срочно запрашивает 6-значный SMS-код и прислал фишинговую ссылку. Никогда не передавайте коды подтверждения."
    )
    .execute(pool)
    .await?;

    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _ = dotenvy::dotenv();

    let database_url = std::env::var("DATABASE_URL")
        .map_err(|_| "DATABASE_URL must be set in environment or .env")?;

    let pool = PgPoolOptions::new()
        .max_connections(4)
        .connect(&database_url)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await?;
    seed_demo_data(&pool).await?;

    println!("Contexta demo dataset seeded successfully (idempotent).");
    println!("  Demo accounts:");
    println!("    Alice Volkov  +15550001001  (@alice_demo)");
    println!("    Bob Chen      +15550001002  (@bob_demo)");
    println!("    Security Desk +15550009999  (@security_verify_99, triggers sample fraud alert)");
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn demo_ids_are_unique_and_unit_vectors_have_expected_dimension() {
        let ids = [
            ALICE_ID,
            BOB_ID,
            STRANGER_ID,
            GROUP_CHAT_ID,
            DIRECT_CHAT_ID,
            SCAM_CHAT_ID,
            THREAD_LAUNCH_ID,
            THREAD_LUNCH_ID,
            THREAD_ARCH_ID,
            MSG_1_ID,
            MSG_2_ID,
            MSG_3_ID,
            MSG_4_ID,
            MSG_5_ID,
            MSG_6_ID,
            MSG_7_ID,
            MSG_8_SCAM_ID,
            MEM_DEADLINE_ID,
            MEM_TASK_ID,
            MEM_DECISION_ID,
            MEM_FACT_ID,
            FRAUD_ALERT_ID,
        ];
        let unique: HashSet<Uuid> = ids.into_iter().collect();
        assert_eq!(unique.len(), ids.len(), "all demo UUIDs must be distinct");

        let vec = demo_unit_vector(2);
        let slice = vec.as_slice();
        assert_eq!(slice.len(), EMBEDDING_DIM);
        let norm: f32 = slice.iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 1e-6);
    }

    #[tokio::test]
    #[ignore = "requires live postgres"]
    async fn seed_demo_data_is_idempotent_across_repeated_runs() {
        let _ = dotenvy::dotenv();
        let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL for live DB test");
        let pool = PgPoolOptions::new()
            .max_connections(4)
            .connect(&database_url)
            .await
            .expect("connect to postgres");
        sqlx::migrate!("./migrations")
            .run(&pool)
            .await
            .expect("run migrations");

        seed_demo_data(&pool).await.expect("first seed run");
        seed_demo_data(&pool)
            .await
            .expect("second seed run must be idempotent");

        let msg_count = sqlx::query_scalar!(
            r#"SELECT COUNT(*) AS "count!" FROM messages WHERE chat_id = $1"#,
            GROUP_CHAT_ID
        )
        .fetch_one(&pool)
        .await
        .expect("count seeded group messages");
        assert_eq!(msg_count, 5);

        let alert_count = sqlx::query_scalar!(
            r#"SELECT COUNT(*) AS "count!" FROM fraud_alerts WHERE id = $1"#,
            FRAUD_ALERT_ID
        )
        .fetch_one(&pool)
        .await
        .expect("count seeded fraud alert");
        assert_eq!(alert_count, 1);
    }
}
