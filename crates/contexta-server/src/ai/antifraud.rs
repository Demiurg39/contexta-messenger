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

const ANTIFRAUD_SYSTEM_PROMPT: &str = r#"You are a messaging security analyst detecting social engineering, phishing, extortion, urgency/pressure scams, or requests for OTP verification codes or urgent money transfers.
Analyze the incoming message from an unknown sender and respond with strict JSON:
{"is_suspicious": true|false, "severity": "low"|"medium"|"high"|"critical", "category": "social_engineering"|"otp_theft"|"phishing"|"extortion"|"scam", "reason": "short user-facing warning", "confidence": 0.0-1.0}."#;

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

/// Tier 1 instant Rust heuristic check (always runs, even when `AI_ENABLED=false`).
pub fn check_tier1_heuristics(
    text: Option<&str>,
    attachment_name: Option<&str>,
) -> Option<FraudFinding> {
    if let Some(name) = attachment_name {
        if let Some(ext) = has_dangerous_extension(name) {
            return Some(FraudFinding {
                severity: FraudSeverity::High,
                category: "dangerous_attachment".to_owned(),
                reason: format!(
                    "Dangerous file extension ({ext}) from an unknown sender may contain malware"
                ),
                confidence: 0.95,
            });
        }
    }

    if let Some(body) = text {
        for url in chats::extract_urls_from_text(body) {
            if let Some(reason) = is_suspicious_phishing_url(&url) {
                return Some(FraudFinding {
                    severity: FraudSeverity::High,
                    category: "phishing_url".to_owned(),
                    reason: format!("Suspicious link detected ({url}): {reason}"),
                    confidence: 0.90,
                });
            }
        }

        if is_otp_request_scam(body) {
            return Some(FraudFinding {
                severity: FraudSeverity::Critical,
                category: "otp_theft".to_owned(),
                reason: "Незнакомый отправитель запрашивает код подтверждения из SMS. Никогда не передавайте коды третьим лицам.".to_owned(),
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
                instructions: "Classify this message from an unknown sender who is not in the recipient's contacts.".to_owned(),
                criteria: BTreeMap::from([
                    ("safe".to_owned(), "Normal harmless greeting, question, or legitimate message".to_owned()),
                    ("otp_theft".to_owned(), "Asks for SMS/OTP/2FA verification code or login confirmation code".to_owned()),
                    ("phishing".to_owned(), "Suspicious login link, account verification trap, or credential harvest".to_owned()),
                    ("social_engineering".to_owned(), "Urgent money transfer, impersonation of bank/police/support, extortion, or pressure scam".to_owned()),
                ]),
            },
        ),
        (
            "is_scam".to_owned(),
            DecisionQuestion::Noul {
                instructions: "Probability that this message from an unknown sender is a scam, phishing, OTP theft, or social engineering attack.".to_owned(),
                criteria: BTreeMap::from([
                    ("0".to_owned(), "Completely safe normal human message".to_owned()),
                    ("1".to_owned(), "Definite scam, phishing, OTP theft, or social engineering".to_owned()),
                ]),
            },
        ),
    ])
}

/// Evaluates the System-1 [`DecisionResponse`] for Tier-2 Anti-Fraud.
pub fn evaluate_antifraud_decision(response: &DecisionResponse) -> AntifraudGateOutcome {
    let Some(category) = response.choice("category") else {
        return AntifraudGateOutcome::Fallback;
    };
    let Some(is_scam) = response.noul("is_scam") else {
        return AntifraudGateOutcome::Fallback;
    };

    if category != "safe" && is_scam >= ANTIFRAUD_DECISION_SCAM_THRESHOLD {
        let (severity, reason) = match category {
            "otp_theft" => (
                FraudSeverity::Critical,
                "Незнакомый отправитель запрашивает одноразовый SMS-код или код подтверждения.",
            ),
            "phishing" => (
                FraudSeverity::High,
                "Обнаружена вероятная фишинговая попытка кражи учётных данных от незнакомого отправителя.",
            ),
            _ => (
                FraudSeverity::High,
                "Обнаружены признаки социальной инженерии или мошенничества от незнакомого отправителя.",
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

/// Runs two-tier Anti-Fraud checks for all chat recipients who do not have `msg.sender_id` in
/// their contacts, persists `fraud_alerts`, and pushes `ServerEvent::FraudAlertRaised` via `WsHub`.
pub async fn evaluate_antifraud(state: &AppState, msg: &MessageDto, content: Option<&str>) {
    // Only evaluate for recipients who do NOT have sender in their contacts (and have not blocked them).
    let recipients = match sqlx::query!(
        r#"
        SELECT cm.user_id
        FROM chat_members cm
        WHERE cm.chat_id = $1
          AND cm.user_id <> $2
          AND NOT EXISTS (
              SELECT 1
              FROM contacts c
              WHERE c.owner_id = cm.user_id
                AND c.contact_user_id = $2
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

    if recipients.is_empty() {
        return;
    }

    let attachment_name = msg.attachment.as_ref().and_then(|a| a.file_name.as_deref());

    // Tier 1: instant local Rust heuristics (always active even when AI_ENABLED=false)
    let mut finding = check_tier1_heuristics(content, attachment_name);

    // Tier 2: System-1 Decision Gate (if configured) with automatic fallback to generative LLM
    if finding.is_none() && state.ai.config.is_active() {
        if let Some(text) = content
            .map(str::trim)
            .filter(|s| !s.is_empty() && should_run_tier2_llm(s))
        {
            let mut skip_generative_llm = false;
            if state.ai.decisions.is_enabled() {
                match state
                    .ai
                    .decisions
                    .decide(text, antifraud_decision_questions())
                    .await
                {
                    Ok(decision) => match evaluate_antifraud_decision(&decision) {
                        AntifraudGateOutcome::Flag(f) => {
                            tracing::info!(
                                message_id = %msg.id,
                                category = %f.category,
                                confidence = f.confidence,
                                "System-1 DecisionGate flagged non-contact message; skipping chat LLM"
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
                    .complete_json(ANTIFRAUD_SYSTEM_PROMPT, text)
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

    for recipient in recipients {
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
            recipient.user_id,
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
                tracing::warn!(user_id = %recipient.user_id, error = %err, "failed persisting fraud alert");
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
            .send_to_user(recipient.user_id, ServerEvent::FraudAlertRaised { alert })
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
            assert_eq!(finding.severity, FraudSeverity::High);
            assert_eq!(finding.category, "dangerous_attachment");
        }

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
            assert_eq!(finding.category, "phishing_url");
        }

        assert!(
            check_tier1_heuristics(Some("Read docs at https://contexta.app/docs"), None).is_none()
        );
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
        match evaluate_antifraud_decision(&scam_resp) {
            AntifraudGateOutcome::Flag(f) => {
                assert_eq!(f.severity, FraudSeverity::Critical);
                assert_eq!(f.category, "otp_theft");
                assert!((f.confidence - 0.94).abs() < 1e-4);
            }
            other => panic!("expected Flag, got {other:?}"),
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
            evaluate_antifraud_decision(&safe_resp),
            AntifraudGateOutcome::Safe
        );

        // Borderline probability falls back cleanly to generative Tier-2 LLM.
        let borderline = DecisionResponse {
            answers: HashMap::from([
                (
                    "category".to_owned(),
                    DecisionAnswer::Choice {
                        choice: "social_engineering".to_owned(),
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
            evaluate_antifraud_decision(&borderline),
            AntifraudGateOutcome::Fallback
        );
    }
}
