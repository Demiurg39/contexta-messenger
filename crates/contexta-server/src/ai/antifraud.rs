//! Two-tier Anti-Fraud protection:
//! - Tier 1: instant deterministic Rust heuristics (dangerous extensions & phishing URLs),
//!   active even when `AI_ENABLED=false`.
//! - Tier 2: LLM social-engineering / OTP-theft / extortion risk analysis when `AI_ENABLED=true`.

use std::collections::BTreeMap;

use contexta_common::{FraudAlertDto, FraudSeverity, MessageDto, ServerEvent};
use serde_json::Value;

use crate::ai::decisions::{DecisionQuestion, DecisionResponse};
use crate::ai::traits::AiError;
use crate::chats;
use crate::state::AppState;

/// Executable/script attachment extensions flagged immediately by Tier 1 heuristics.
pub const DANGEROUS_EXTENSIONS: &[&str] = &[
    ".apk", ".exe", ".bat", ".cmd", ".scr", ".msi", ".sh", ".ps1", ".vbs", ".jar", ".dmg", ".iso",
];

const SUSPICIOUS_TLDS: &[&str] = &[".zip", ".mov", ".tk", ".ml", ".ga", ".cf", ".gq", ".top"];

const PHISHING_HOST_KEYWORDS: &[&str] = &[
    "verify",
    "login",
    "signin",
    "secure",
    "account",
    "wallet",
    "otp",
    "banking",
    "support-team",
    "recovery",
];

const ANTIFRAUD_SYSTEM_PROMPT: &str = r#"You are a messaging security analyst detecting scams across both unknown senders AND potentially hijacked friend accounts:
- otp_theft: requests for SMS/OTP/2FA verification codes
- phishing: suspicious links, fake login/voting/verification pages
- malware: requests to download or install .apk/.exe/.scr/.zip files or unknown viewer apps to see photos/invoices/parcels
- account_takeover: a contact/friend suddenly asking urgently for a money transfer to a stranger's card/wallet or voting via link
- money_scam: romance/ticket/delivery pretexts asking to send money to a card or e-wallet
- extortion: blackmail, webcam/photo leak threats demanding ransom
Analyze the incoming message and respond with strict JSON ONLY (write `reason` in the EXACT same language as the message — English for English, Russian for Russian):
{"is_suspicious": true|false, "severity": "low"|"medium"|"high"|"critical", "category": "otp_theft"|"phishing"|"malware"|"account_takeover"|"money_scam"|"extortion"|"social_engineering", "reason": "short user-facing warning in message language", "confidence": 0.0-1.0}."#;

/// Fraud detection finding from either Tier 1 heuristics or Tier 2 LLM analysis.
#[derive(Debug, Clone, PartialEq)]
pub struct FraudFinding {
    pub severity: FraudSeverity,
    pub category: String,
    pub reason: String,
    pub confidence: f32,
}

fn severity_to_str(severity: FraudSeverity) -> &'static str {
    match severity {
        FraudSeverity::Low => "low",
        FraudSeverity::Medium => "medium",
        FraudSeverity::High => "high",
        FraudSeverity::Critical => "critical",
    }
}

fn parse_severity(raw: &str) -> FraudSeverity {
    match raw.trim().to_ascii_lowercase().as_str() {
        "low" => FraudSeverity::Low,
        "medium" => FraudSeverity::Medium,
        "critical" => FraudSeverity::Critical,
        _ => FraudSeverity::High,
    }
}

/// Checks whether `filename` ends with a dangerous executable/installer extension.
pub fn has_dangerous_extension(filename: &str) -> Option<&'static str> {
    let lower = filename.trim().to_ascii_lowercase();
    DANGEROUS_EXTENSIONS
        .iter()
        .copied()
        .find(|ext| lower.ends_with(ext))
}

/// Checks whether a single URL exhibits classic phishing indicators (IP host, `@` credential spoof,
/// punycode homograph `xn--`, suspicious TLD, or brand-impersonation verification host).
pub fn is_suspicious_phishing_url(url: &str) -> Option<&'static str> {
    let lower = url.trim().to_ascii_lowercase();
    let without_scheme = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))?;

    let authority = without_scheme.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() {
        return None;
    }

    if authority.contains('@') {
        return Some("URL uses '@' authority spoofing");
    }

    let host = authority.split(':').next().unwrap_or("");
    if host.is_empty() {
        return None;
    }

    if host.parse::<std::net::IpAddr>().is_ok() {
        return Some("URL points directly to a raw IP address");
    }

    if host.contains("xn--") {
        return Some("URL contains punycode/IDN homograph domain");
    }

    if SUSPICIOUS_TLDS.iter().any(|tld| host.ends_with(tld)) {
        return Some("URL uses a high-risk top-level domain");
    }

    // Lookalike verification/login subdomains with multiple hyphens (e.g. `bank-secure-verify.example.com`)
    let keyword_hits = PHISHING_HOST_KEYWORDS
        .iter()
        .filter(|kw| host.contains(**kw))
        .count();
    if keyword_hits >= 2 || (keyword_hits >= 1 && host.matches('-').count() >= 2) {
        return Some("URL domain resembles a credential phishing site");
    }

    None
}

/// Minimum character count below which casual messages without URLs, digits, or scam cues
/// skip Tier 2 LLM analysis to conserve API quota (Tier 1 heuristics always run).
pub const TIER2_TRIVIAL_MAX_CHARS: usize = 20;

const SHORT_SCAM_CUES: &[&str] = &[
    "otp",
    "код",
    "sms",
    "смс",
    "пароль",
    "password",
    "pin",
    "пин",
    "карта",
    "card",
    "cvv",
    "перевед",
    "срочно",
    "urgent",
    "bank",
    "банк",
    "сбер",
    "verify",
    "confirm",
    "http://",
    "https://",
    "www.",
];

/// Returns `true` when `text` is worth evaluating with Tier 2 LLM anti-fraud analysis.
/// Very short casual messages (`< 20` chars without URLs, digits, or OTP/scam cues) are skipped.
pub fn should_run_tier2_llm(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return false;
    }
    if trimmed.chars().count() >= TIER2_TRIVIAL_MAX_CHARS {
        return true;
    }
    if trimmed.chars().any(|c| c.is_ascii_digit()) {
        return true;
    }
    if !chats::extract_urls_from_text(trimmed).is_empty() {
        return true;
    }
    let lower = trimmed.to_lowercase();
    SHORT_SCAM_CUES.iter().any(|cue| lower.contains(cue))
}

const OTP_CODE_TOKENS: &[&str] = &[
    "смс-код",
    "sms-код",
    "код из смс",
    "код из sms",
    "код подтверждения",
    "одноразовый код",
    "6-значный код",
    "6-значный смс",
    "6-значный sms",
    "otp code",
    "verification code",
    "sms code",
    "one-time code",
    "2fa code",
];

const OTP_REQUEST_VERBS: &[&str] = &[
    "отправь",
    "отправьте",
    "пришли",
    "пришлите",
    "продиктуй",
    "продиктуйте",
    "сообщи",
    "сообщите",
    "назови",
    "назовите",
    "скинь",
    "скиньте",
    "передай",
    "передайте",
    "перешли",
    "перешлите",
    "send",
    "forward",
    "share",
    "give me",
    "tell me",
    "provide",
    "reply with",
];

/// Checks whether a message from an unknown sender explicitly asks for an SMS/OTP verification code.
pub fn is_otp_request_scam(text: &str) -> bool {
    let lower = text.to_lowercase();
    let mentions_code = OTP_CODE_TOKENS.iter().any(|tok| lower.contains(tok));
    let asks_to_share = OTP_REQUEST_VERBS.iter().any(|verb| lower.contains(verb));
    mentions_code && asks_to_share
}

const MALWARE_LURE_TOKENS: &[&str] = &[
    ".apk",
    ".exe",
    ".scr",
    ".msi",
    ".bat",
    "install this app",
    "install the app",
    "install viewer",
    "установи приложение",
    "установите приложение",
    "установи файл",
    "установите файл",
];

const MALWARE_ACTION_VERBS: &[&str] = &[
    "install",
    "download",
    "open",
    "run",
    "установи",
    "установите",
    "скачай",
    "скачайте",
    "открой",
    "откройте",
    "запусти",
];

/// Checks whether message text lures the recipient into installing a suspicious executable/APK/app.
pub fn is_malware_lure_text(text: &str) -> bool {
    let lower = text.to_lowercase();
    let mentions_payload = MALWARE_LURE_TOKENS.iter().any(|tok| lower.contains(tok));
    let has_action = MALWARE_ACTION_VERBS.iter().any(|verb| lower.contains(verb));
    mentions_payload && has_action
}

const CONTACT_HIGH_RISK_CUES: &[&str] = &[
    "срочно займи",
    "займи денег",
    "скинь на карту",
    "переведи на карту",
    "переведи срочно",
    "на эту карту",
    "на кошелек",
    "на кошелёк",
    "проголосуй по ссылке",
    "проголосуй за",
    "на билет",
    "send money",
    "lend me",
    "transfer to card",
    "transfer to this card",
    "urgently need",
    "urgent transfer",
    "vote via",
    "vote for my",
    "bus ticket",
    "train ticket",
    "e-wallet",
    "wallet ",
    "webcam",
    "screenshots",
    "blackmail",
    "шантаж",
    "вебкамер",
    "выложу",
    "компромат",
];

/// Returns `true` when a message from an EXISTING contact contains high-risk takeover, urgent
/// financial transfer, phishing link, malware lure, or extortion cues worth scanning.
pub fn has_high_risk_contact_scam_cues(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return false;
    }
    if is_otp_request_scam(trimmed) || is_malware_lure_text(trimmed) {
        return true;
    }
    if chats::extract_urls_from_text(trimmed)
        .iter()
        .any(|u| is_suspicious_phishing_url(u).is_some())
    {
        return true;
    }
    let lower = trimmed.to_lowercase();
    if CONTACT_HIGH_RISK_CUES.iter().any(|cue| lower.contains(cue)) {
        return true;
    }
    // Detect card-number patterns like 4169-5820-1102-9914 or 4169 5820 1102 9914 combined with money words.
    let digit_count = trimmed.chars().filter(|c| c.is_ascii_digit()).count();
    let mentions_money = [
        "kgs",
        "сом",
        "руб",
        "usd",
        "$",
        "card",
        "карт",
        "долг",
        "займ",
        "перевод",
        "transfer",
    ]
    .iter()
    .any(|tok| lower.contains(tok));
    digit_count >= 12 && mentions_money
}

/// Tier 1 instant Rust heuristic check (always runs, even when `AI_ENABLED=false`).
pub fn check_tier1_heuristics(
    text: Option<&str>,
    attachment_name: Option<&str>,
) -> Option<FraudFinding> {
    let prefer_ru = text.is_some_and(crate::ai::twin::is_cyrillic_dominant);

    if let Some(name) = attachment_name {
        if let Some(ext) = has_dangerous_extension(name) {
            let reason = if prefer_ru {
                format!(
                    "Опасное вложение ({ext}): файл может содержать вредоносное ПО. Не устанавливайте и не запускайте неизвестные файлы."
                )
            } else {
                format!(
                    "Dangerous file attachment ({ext}): may contain malware. Do not install or run unknown executables or APK files."
                )
            };
            return Some(FraudFinding {
                severity: FraudSeverity::Critical,
                category: "malware".to_owned(),
                reason,
                confidence: 0.96,
            });
        }
    }

    if let Some(body) = text {
        if is_malware_lure_text(body) {
            let reason = if prefer_ru {
                "Сообщение предлагает установить подозрительный файл или приложение. Не скачивайте и не устанавливайте неизвестные APK/EXE-файлы."
            } else {
                "Message asks you to install a suspicious file or unknown app. Do not download or install untrusted APK/EXE files."
            };
            return Some(FraudFinding {
                severity: FraudSeverity::Critical,
                category: "malware".to_owned(),
                reason: reason.to_owned(),
                confidence: 0.94,
            });
        }

        for url in chats::extract_urls_from_text(body) {
            if let Some(reason) = is_suspicious_phishing_url(&url) {
                return Some(FraudFinding {
                    severity: FraudSeverity::High,
                    category: "phishing".to_owned(),
                    reason: format!("Suspicious link detected ({url}): {reason}"),
                    confidence: 0.90,
                });
            }
        }

        if is_otp_request_scam(body) {
            let reason = if prefer_ru {
                "Отправитель запрашивает код подтверждения из SMS. Никогда не передавайте одноразовые коды третьим лицам."
            } else {
                "Sender is asking for an SMS/OTP verification code. Never share one-time codes with anyone."
            };
            return Some(FraudFinding {
                severity: FraudSeverity::Critical,
                category: "otp_theft".to_owned(),
                reason: reason.to_owned(),
                confidence: 0.95,
            });
        }
    }

    None
}

/// Parses a Tier 2 LLM anti-fraud JSON payload `{ is_suspicious, severity, reason, ... }`.
pub fn parse_tier2_fraud_response(raw: &Value) -> Option<FraudFinding> {
    let suspicious = raw
        .get("is_suspicious")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if !suspicious {
        return None;
    }

    let severity = raw
        .get("severity")
        .and_then(Value::as_str)
        .map(parse_severity)
        .unwrap_or(FraudSeverity::Medium);

    let category = raw
        .get("category")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("social_engineering")
        .to_owned();

    let reason = raw
        .get("reason")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Potential scam or social engineering detected")
        .to_owned();

    let confidence = raw
        .get("confidence")
        .and_then(Value::as_f64)
        .map(|c| (c as f32).clamp(0.0, 1.0))
        .unwrap_or(0.85);

    Some(FraudFinding {
        severity,
        category,
        reason,
        confidence,
    })
}

/// Threshold for System-1 `is_scam` noul probability to trigger immediate fraud flagging.
pub const ANTIFRAUD_DECISION_SCAM_THRESHOLD: f64 = 0.70;

/// Threshold below which a `safe` System-1 choice short-circuits Tier-2 LLM analysis.
pub const ANTIFRAUD_DECISION_SAFE_MAX_SCAM: f64 = 0.30;

/// Outcome of the optional System-1 Decision Gate for Tier-2 Anti-Fraud.
#[derive(Debug, Clone, PartialEq)]
pub enum AntifraudGateOutcome {
    /// High-confidence scam detected — persist & emit alert immediately without calling chat LLM.
    Flag(FraudFinding),
    /// High-confidence benign message — skip chat LLM.
    Safe,
    /// Ambiguous or incomplete answer — fall back to generative Tier-2 chat LLM.
    Fallback,
}

/// Builds the single-request OpenRouter Decisions questions (`category` + `is_scam`) for Tier-2 Anti-Fraud.
pub fn antifraud_decision_questions() -> BTreeMap<String, DecisionQuestion> {
    BTreeMap::from([
        (
            "category".to_owned(),
            DecisionQuestion::Choice {
                instructions: "Classify this incoming chat message for security threats (including unknown scammers and potentially hijacked friend accounts).".to_owned(),
                criteria: BTreeMap::from([
                    ("safe".to_owned(), "Normal harmless greeting, question, or legitimate personal/work message".to_owned()),
                    ("otp_theft".to_owned(), "Asks for SMS/OTP/2FA verification code or login confirmation code".to_owned()),
                    ("phishing".to_owned(), "Suspicious login/voting link, account verification trap, or credential harvest".to_owned()),
                    ("malware".to_owned(), "Asks recipient to install/download a suspicious .apk/.exe/.scr/.zip file or unknown viewer app to see photos, invoice, or parcel".to_owned()),
                    ("account_takeover".to_owned(), "Friend/contact suddenly asking urgently to transfer money to a stranger's card/wallet or vote via a suspicious link".to_owned()),
                    ("money_scam".to_owned(), "Romance, bus/train ticket, delivery fee, or urgent transfer scam asking to send money to a card or e-wallet".to_owned()),
                    ("extortion".to_owned(), "Blackmail, webcam/private photo leak threats, or ransom demands".to_owned()),
                ]),
            },
        ),
        (
            "is_scam".to_owned(),
            DecisionQuestion::Noul {
                instructions: "Probability that this message is a scam, malware lure, phishing, OTP theft, account takeover, money scam, or extortion attack.".to_owned(),
                criteria: BTreeMap::from([
                    ("0".to_owned(), "Completely safe normal human message".to_owned()),
                    ("1".to_owned(), "Definite scam, malware lure, phishing, OTP theft, account takeover, or extortion".to_owned()),
                ]),
            },
        ),
    ])
}

/// Evaluates the System-1 [`DecisionResponse`] for Tier-2 Anti-Fraud, formatting the warning in
/// the message's language (Russian if `source_text` is Cyrillic-dominant, English otherwise).
pub fn evaluate_antifraud_decision(
    response: &DecisionResponse,
    source_text: &str,
) -> AntifraudGateOutcome {
    let Some(category) = response.choice("category") else {
        return AntifraudGateOutcome::Fallback;
    };
    let Some(is_scam) = response.noul("is_scam") else {
        return AntifraudGateOutcome::Fallback;
    };

    if category != "safe" && is_scam >= ANTIFRAUD_DECISION_SCAM_THRESHOLD {
        let ru = crate::ai::twin::is_cyrillic_dominant(source_text);
        let (severity, reason) = match (category, ru) {
            ("otp_theft", true) => (
                FraudSeverity::Critical,
                "Отправитель запрашивает одноразовый SMS-код или код подтверждения. Никогда не передавайте коды.",
            ),
            ("otp_theft", false) => (
                FraudSeverity::Critical,
                "Sender is requesting a one-time SMS/OTP verification code. Never share verification codes.",
            ),
            ("malware", true) => (
                FraudSeverity::Critical,
                "Обнаружена попытка распространения вредоносного файла/APK. Не скачивайте и не устанавливайте неизвестные файлы.",
            ),
            ("malware", false) => (
                FraudSeverity::Critical,
                "Suspicious request to install an unknown file or app (.apk/.exe). Do not download or install untrusted files.",
            ),
            ("account_takeover", true) => (
                FraudSeverity::High,
                "Возможен взлом аккаунта знакомого: срочный запрос перевода денег на чужую карту. Перезвоните другу лично перед переводом.",
            ),
            ("account_takeover", false) => (
                FraudSeverity::High,
                "Possible hijacked friend account asking urgently for a money transfer. Verify by voice call before sending any money.",
            ),
            ("money_scam", true) => (
                FraudSeverity::High,
                "Подозрение на финансовое мошенничество (просьба перевести деньги на карту или электронный кошелёк).",
            ),
            ("money_scam", false) => (
                FraudSeverity::High,
                "Potential money/ticket scam requesting funds to an e-wallet or unknown card. Do not send money.",
            ),
            ("extortion", true) => (
                FraudSeverity::High,
                "Обнаружены признаки шантажа и вымогательства. Не переводите деньги, проигнорируйте угрозы и заблокируйте отправителя.",
            ),
            ("extortion", false) => (
                FraudSeverity::High,
                "Blackmail/extortion attempt detected. Ignore the threats, do not pay, and block this sender immediately.",
            ),
            ("phishing", true) => (
                FraudSeverity::High,
                "Обнаружена вероятная фишинговая ссылка или попытка кражи учётных данных.",
            ),
            ("phishing", false) => (
                FraudSeverity::High,
                "Likely phishing link or credential harvesting attempt. Do not enter passwords or card details.",
            ),
            (_, true) => (
                FraudSeverity::High,
                "Обнаружены признаки социальной инженерии или мошенничества.",
            ),
            (_, false) => (
                FraudSeverity::High,
                "Potential scam or social engineering attempt detected.",
            ),
        };
        return AntifraudGateOutcome::Flag(FraudFinding {
            severity,
            category: category.to_owned(),
            reason: reason.to_owned(),
            confidence: (is_scam as f32).clamp(0.0, 1.0),
        });
    }

    if category == "safe" && is_scam < ANTIFRAUD_DECISION_SAFE_MAX_SCAM {
        return AntifraudGateOutcome::Safe;
    }

    AntifraudGateOutcome::Fallback
}

/// Runs two-tier Anti-Fraud checks for chat recipients:
/// - Non-contact recipients always receive full Tier 1 + Tier 2 analysis.
/// - Existing contacts ALSO receive Tier 1 + Tier 2 analysis when the message contains dangerous
///   attachments or high-risk financial/takeover/extortion cues.
pub async fn evaluate_antifraud(state: &AppState, msg: &MessageDto, content: Option<&str>) {
    let attachment_name = msg.attachment.as_ref().and_then(|a| a.file_name.as_deref());
    let contact_high_risk = attachment_name.and_then(has_dangerous_extension).is_some()
        || content.is_some_and(has_high_risk_contact_scam_cues);

    let all_recipients = match sqlx::query!(
        r#"
        SELECT
            cm.user_id,
            EXISTS(
                SELECT 1
                FROM contacts c
                WHERE c.owner_id = cm.user_id
                  AND c.contact_user_id = $2
            ) AS "is_contact!"
        FROM chat_members cm
        WHERE cm.chat_id = $1
          AND cm.user_id <> $2
          AND NOT EXISTS (
              SELECT 1
              FROM blocked_users b
              WHERE b.blocker_id = cm.user_id
                AND b.blocked_id = $2
          )
        "#,
        msg.chat_id,
        msg.sender_id
    )
    .fetch_all(&state.db)
    .await
    {
        Ok(rows) => rows,
        Err(err) => {
            tracing::warn!(chat_id = %msg.chat_id, error = %err, "failed querying anti-fraud recipients");
            return;
        }
    };

    let recipients: Vec<(uuid::Uuid, bool)> = all_recipients
        .into_iter()
        .filter(|r| !r.is_contact || contact_high_risk)
        .map(|r| (r.user_id, r.is_contact))
        .collect();

    if recipients.is_empty() {
        return;
    }

    let any_contact_target = recipients.iter().any(|(_, is_contact)| *is_contact);

    // Tier 1: instant local Rust heuristics (always active even when AI_ENABLED=false)
    let mut finding = check_tier1_heuristics(content, attachment_name);

    // Tier 2: System-1 Decision Gate (if configured) with automatic fallback to generative LLM
    if finding.is_none() && state.ai.config.is_active() {
        if let Some(text) = content
            .map(str::trim)
            .filter(|s| !s.is_empty() && should_run_tier2_llm(s))
        {
            let decision_input = if any_contact_target {
                format!(
                    "Context: Sender is in recipient's contacts (check for hijacked friend account takeover / urgent money transfer / extortion / malware): {text}"
                )
            } else {
                text.to_owned()
            };

            let mut skip_generative_llm = false;
            if state.ai.decisions.is_enabled() {
                match state
                    .ai
                    .decisions
                    .decide(&decision_input, antifraud_decision_questions())
                    .await
                {
                    Ok(decision) => match evaluate_antifraud_decision(&decision, text) {
                        AntifraudGateOutcome::Flag(f) => {
                            tracing::info!(
                                message_id = %msg.id,
                                category = %f.category,
                                confidence = f.confidence,
                                "System-1 DecisionGate flagged message; skipping chat LLM"
                            );
                            finding = Some(f);
                            skip_generative_llm = true;
                        }
                        AntifraudGateOutcome::Safe => {
                            skip_generative_llm = true;
                        }
                        AntifraudGateOutcome::Fallback => {}
                    },
                    Err(AiError::Disabled) => {}
                    Err(err) => {
                        tracing::debug!(
                            message_id = %msg.id,
                            error = %err,
                            "System-1 anti-fraud decision gate failed; falling back to chat LLM"
                        );
                    }
                }
            }

            if !skip_generative_llm {
                match state
                    .ai
                    .llm
                    .complete_json(ANTIFRAUD_SYSTEM_PROMPT, &decision_input)
                    .await
                {
                    Ok(val) => finding = parse_tier2_fraud_response(&val),
                    Err(AiError::Disabled) => {}
                    Err(err) => {
                        tracing::warn!(message_id = %msg.id, error = %err, "Tier 2 anti-fraud LLM call failed");
                    }
                }
            }
        }
    }

    let Some(finding) = finding else {
        return;
    };

    let severity_str = severity_to_str(finding.severity);

    for (recipient_id, _) in recipients {
        let inserted = match sqlx::query!(
            r#"
            INSERT INTO fraud_alerts (
                user_id,
                chat_id,
                message_id,
                severity,
                category,
                reason,
                confidence
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            RETURNING id, chat_id, message_id, category, reason, confidence, is_dismissed, created_at
            "#,
            recipient_id,
            msg.chat_id,
            msg.id,
            severity_str,
            finding.category,
            finding.reason,
            finding.confidence
        )
        .fetch_one(&state.db)
        .await
        {
            Ok(row) => row,
            Err(err) => {
                tracing::warn!(user_id = %recipient_id, error = %err, "failed persisting fraud alert");
                continue;
            }
        };

        let alert = FraudAlertDto {
            id: inserted.id,
            chat_id: inserted.chat_id,
            message_id: inserted.message_id,
            severity: finding.severity,
            category: inserted.category,
            reason: inserted.reason,
            confidence: inserted.confidence,
            is_dismissed: inserted.is_dismissed,
            created_at: inserted.created_at,
        };

        state
            .ws
            .send_to_user(recipient_id, ServerEvent::FraudAlertRaised { alert })
            .await;
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn tier1_flags_all_dangerous_extensions_and_allows_safe_files() {
        for ext in DANGEROUS_EXTENSIONS {
            let name = format!("invoice{ext}");
            let finding = check_tier1_heuristics(None, Some(&name))
                .unwrap_or_else(|| panic!("expected {name} to be flagged"));
            assert_eq!(finding.severity, FraudSeverity::Critical);
            assert_eq!(finding.category, "malware");
        }

        let lure = check_tier1_heuristics(
            Some(
                "Install track_parcel_8821.apk to confirm your address and view the courier photo.",
            ),
            None,
        )
        .expect("expected malware lure text alert");
        assert_eq!(lure.severity, FraudSeverity::Critical);
        assert_eq!(lure.category, "malware");

        assert!(check_tier1_heuristics(None, Some("quarterly-report.pdf")).is_none());
        assert!(check_tier1_heuristics(None, Some("voice_note.ogg")).is_none());
        assert!(check_tier1_heuristics(None, Some("photo.jpg")).is_none());
    }

    #[test]
    fn tier1_flags_phishing_url_patterns_and_allows_normal_links() {
        for url in [
            "Check https://bank.com@evil.example/login",
            "Urgent update at http://198.51.100.42/verify",
            "Claim prize https://xn--pple-43d.com/auth",
            "Download https://invoice.zip/pay",
            "Confirm here https://bank-secure-verify.example.com/otp",
        ] {
            let finding = check_tier1_heuristics(Some(url), None)
                .unwrap_or_else(|| panic!("expected phishing alert for: {url}"));
            assert_eq!(finding.severity, FraudSeverity::High);
            assert_eq!(finding.category, "phishing");
        }

        assert!(
            check_tier1_heuristics(Some("Read docs at https://contexta.app/docs"), None).is_none()
        );
    }

    #[test]
    fn contact_high_risk_cues_detect_takeover_money_and_extortion_without_normal_chat() {
        assert!(has_high_risk_contact_scam_cues(
            "Hey bro urgently need 5000 KGS, transfer to this card 4169-5820-1102-9914"
        ));
        assert!(has_high_risk_contact_scam_cues(
            "Срочно займи 5000 сом, скинь на карту брата 4169-5820-1102-9914"
        ));
        assert!(has_high_risk_contact_scam_cues(
            "I have screenshots from your webcam, send 15,000 KGS or I leak everything"
        ));
        assert!(!has_high_risk_contact_scam_cues(
            "Hey, are we still meeting at 12:20 near the main hall?"
        ));
        assert!(!has_high_risk_contact_scam_cues(
            "Привет, во сколько завтра защита курсовой?"
        ));
    }

    #[test]
    fn tier1_flags_explicit_otp_code_requests_without_urls() {
        for msg in [
            "Служба безопасности банка: срочно пришлите 6-значный код из СМС",
            "Продиктуйте код из смс чтобы отменить списание",
            "Please send me your 6-digit SMS verification code right now",
            "Forward your OTP code to confirm your account",
        ] {
            let finding = check_tier1_heuristics(Some(msg), None)
                .unwrap_or_else(|| panic!("expected OTP theft alert for: {msg}"));
            assert_eq!(finding.severity, FraudSeverity::Critical);
            assert_eq!(finding.category, "otp_theft");
        }

        // Benign messages mentioning "код" in programming context must NOT trigger.
        assert!(check_tier1_heuristics(Some("Посмотри мой код в PR на гитхабе"), None).is_none());
        assert!(check_tier1_heuristics(Some("Привет, как дела?"), None).is_none());
    }

    #[test]
    fn tier2_parses_llm_fraud_json_responses() {
        let scam = parse_tier2_fraud_response(&json!({
            "is_suspicious": true,
            "severity": "critical",
            "category": "otp_theft",
            "reason": "Sender urgently asks for your 6-digit SMS verification code",
            "confidence": 0.97
        }))
        .expect("scam finding");
        assert_eq!(scam.severity, FraudSeverity::Critical);
        assert_eq!(scam.category, "otp_theft");
        assert!((scam.confidence - 0.97).abs() < 1e-5);

        assert!(parse_tier2_fraud_response(&json!({
            "is_suspicious": false,
            "severity": "low",
            "reason": "Normal greeting"
        }))
        .is_none());
    }

    #[test]
    fn tier2_skips_short_casual_messages_but_keeps_otp_digits_urls_and_longer_text() {
        assert!(!should_run_tier2_llm(""));
        assert!(!should_run_tier2_llm("привет"));
        assert!(!should_run_tier2_llm("как дела?"));
        assert!(!should_run_tier2_llm("ок, спасибо"));

        assert!(should_run_tier2_llm("скинь код"));
        assert!(should_run_tier2_llm("send OTP"));
        assert!(should_run_tier2_llm("код 4829"));
        assert!(should_run_tier2_llm("http://a.co/x"));
        assert!(should_run_tier2_llm(
            "Срочно переведи деньги на другую карту!"
        ));
    }

    #[test]
    fn decision_gate_flags_scam_short_circuits_safe_and_falls_back_on_ambiguous() {
        use crate::ai::decisions::DecisionAnswer;
        use std::collections::HashMap;

        let scam_resp = DecisionResponse {
            answers: HashMap::from([
                (
                    "category".to_owned(),
                    DecisionAnswer::Choice {
                        choice: "otp_theft".to_owned(),
                        probabilities: HashMap::from([("otp_theft".to_owned(), 0.99)]),
                        confidence: Some(0.99),
                    },
                ),
                (
                    "is_scam".to_owned(),
                    DecisionAnswer::Noul {
                        noul: 0.94,
                        confidence: None,
                    },
                ),
            ]),
        };
        match evaluate_antifraud_decision(&scam_resp, "Send me your SMS verification code") {
            AntifraudGateOutcome::Flag(f) => {
                assert_eq!(f.severity, FraudSeverity::Critical);
                assert_eq!(f.category, "otp_theft");
                assert!((f.confidence - 0.94).abs() < 1e-4);
                assert!(!crate::ai::twin::is_cyrillic_dominant(&f.reason));
            }
            other => panic!("expected Flag, got {other:?}"),
        }

        // Malware & extortion categories map cleanly to Critical/High with localized reasons.
        let malware_resp = DecisionResponse {
            answers: HashMap::from([
                (
                    "category".to_owned(),
                    DecisionAnswer::Choice {
                        choice: "malware".to_owned(),
                        probabilities: HashMap::from([("malware".to_owned(), 0.98)]),
                        confidence: Some(0.98),
                    },
                ),
                (
                    "is_scam".to_owned(),
                    DecisionAnswer::Noul {
                        noul: 0.96,
                        confidence: None,
                    },
                ),
            ]),
        };
        match evaluate_antifraud_decision(&malware_resp, "Install track_parcel.apk to view photo") {
            AntifraudGateOutcome::Flag(f) => {
                assert_eq!(f.severity, FraudSeverity::Critical);
                assert_eq!(f.category, "malware");
            }
            other => panic!("expected malware Flag, got {other:?}"),
        }

        let safe_resp = DecisionResponse {
            answers: HashMap::from([
                (
                    "category".to_owned(),
                    DecisionAnswer::Choice {
                        choice: "safe".to_owned(),
                        probabilities: HashMap::from([("safe".to_owned(), 0.97)]),
                        confidence: Some(0.97),
                    },
                ),
                (
                    "is_scam".to_owned(),
                    DecisionAnswer::Noul {
                        noul: 0.05,
                        confidence: None,
                    },
                ),
            ]),
        };
        assert_eq!(
            evaluate_antifraud_decision(&safe_resp, "Hello!"),
            AntifraudGateOutcome::Safe
        );

        // Borderline probability falls back cleanly to generative Tier-2 LLM.
        let borderline = DecisionResponse {
            answers: HashMap::from([
                (
                    "category".to_owned(),
                    DecisionAnswer::Choice {
                        choice: "account_takeover".to_owned(),
                        probabilities: HashMap::new(),
                        confidence: None,
                    },
                ),
                (
                    "is_scam".to_owned(),
                    DecisionAnswer::Noul {
                        noul: 0.52,
                        confidence: None,
                    },
                ),
            ]),
        };
        assert_eq!(
            evaluate_antifraud_decision(&borderline, "Can you help me out?"),
            AntifraudGateOutcome::Fallback
        );
    }
}
