//! SMS delivery abstraction, dev console provider, and OTP generation/validation logic.

use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use rand::Rng;
use thiserror::Error;

/// Number of numeric digits in a generated OTP code.
pub const OTP_LENGTH: usize = 6;

/// Default lifetime of an OTP code in seconds (5 minutes).
pub const OTP_TTL_SECS: i64 = 300;

/// Maximum verification attempts allowed before an OTP record is locked.
pub const OTP_MAX_ATTEMPTS: u32 = 5;

/// Errors returned by an [`SmsProvider`].
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SmsError {
    /// Target phone number failed validation.
    #[error("invalid phone number: {0}")]
    InvalidPhone(String),
    /// OTP code failed format validation before dispatch.
    #[error("invalid OTP code format")]
    InvalidCode,
    /// Underlying SMS transport failed to deliver the message.
    #[error("failed to deliver SMS: {0}")]
    DeliveryFailed(String),
}

/// Errors returned when validating an OTP code against an [`OtpRecord`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum OtpValidationError {
    /// Candidate code does not match the expected 6-digit numeric format.
    #[error("OTP code must be 6 ASCII digits")]
    InvalidFormat,
    /// OTP code has expired.
    #[error("OTP code has expired")]
    Expired,
    /// OTP code has already been used.
    #[error("OTP code has already been consumed")]
    AlreadyConsumed,
    /// Too many failed verification attempts.
    #[error("maximum OTP verification attempts exceeded")]
    TooManyAttempts,
    /// Candidate code did not match the issued code.
    #[error("OTP code mismatch")]
    Mismatch,
}

/// Trait abstracting outbound SMS OTP delivery so providers can be swapped cleanly.
#[async_trait]
pub trait SmsProvider: Send + Sync {
    /// Sends a one-time verification code to the given E.164 phone number.
    async fn send_otp(&self, phone: &str, code: &str) -> Result<(), SmsError>;
}

/// Development [`SmsProvider`] implementation that logs OTP codes via [`tracing`].
#[derive(Debug, Default, Clone, Copy)]
pub struct ConsoleSmsProvider;

#[async_trait]
impl SmsProvider for ConsoleSmsProvider {
    async fn send_otp(&self, phone: &str, code: &str) -> Result<(), SmsError> {
        if !is_valid_e164_phone(phone) {
            return Err(SmsError::InvalidPhone(phone.to_owned()));
        }
        if !is_valid_otp_format(code) {
            return Err(SmsError::InvalidCode);
        }

        tracing::info!(
            target: "contexta::sms",
            phone = %phone,
            code = %code,
            "Dispatching OTP via ConsoleSmsProvider"
        );

        Ok(())
    }
}

/// Generates a cryptographically random 6-digit numeric OTP code, zero-padded on the left.
pub fn generate_otp_code() -> String {
    let mut rng = rand::rng();
    let value: u32 = rng.random_range(0..1_000_000);
    format!("{value:0OTP_LENGTH$}")
}

/// Returns `true` if `code` is exactly [`OTP_LENGTH`] ASCII digits.
pub fn is_valid_otp_format(code: &str) -> bool {
    code.len() == OTP_LENGTH && code.bytes().all(|b| b.is_ascii_digit())
}

/// Returns `true` if `phone` is a valid E.164 phone number (`+` followed by 7 to 15 digits,
/// starting with a non-zero country code digit).
pub fn is_valid_e164_phone(phone: &str) -> bool {
    let Some(digits) = phone.strip_prefix('+') else {
        return false;
    };
    (7..=15).contains(&digits.len())
        && digits.as_bytes()[0].is_ascii_digit()
        && digits.as_bytes()[0] != b'0'
        && digits.bytes().all(|b| b.is_ascii_digit())
}

/// Stateful OTP challenge tracking expiration, attempts, and single-use consumption.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtpRecord {
    pub phone: String,
    pub code: String,
    pub expires_at: DateTime<Utc>,
    pub attempts: u32,
    pub consumed_at: Option<DateTime<Utc>>,
}

impl OtpRecord {
    /// Creates a new OTP record expiring at `now + ttl`.
    pub fn new(
        phone: impl Into<String>,
        code: impl Into<String>,
        now: DateTime<Utc>,
        ttl: Duration,
    ) -> Self {
        Self {
            phone: phone.into(),
            code: code.into(),
            expires_at: now + ttl,
            attempts: 0,
            consumed_at: None,
        }
    }

    /// Validates `candidate` at timestamp `now`, consuming the record on success or recording
    /// a failed attempt on mismatch.
    pub fn validate(
        &mut self,
        candidate: &str,
        now: DateTime<Utc>,
    ) -> Result<(), OtpValidationError> {
        if self.consumed_at.is_some() {
            return Err(OtpValidationError::AlreadyConsumed);
        }
        if now >= self.expires_at {
            return Err(OtpValidationError::Expired);
        }
        if self.attempts >= OTP_MAX_ATTEMPTS {
            return Err(OtpValidationError::TooManyAttempts);
        }
        if !is_valid_otp_format(candidate) {
            self.attempts += 1;
            return Err(OtpValidationError::InvalidFormat);
        }

        if constant_time_eq(self.code.as_bytes(), candidate.as_bytes()) {
            self.consumed_at = Some(now);
            Ok(())
        } else {
            self.attempts += 1;
            Err(OtpValidationError::Mismatch)
        }
    }
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&a, &b) in left.iter().zip(right.iter()) {
        diff |= a ^ b;
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::sync::{Arc, Mutex};

    use chrono::TimeZone;
    use tracing_subscriber::fmt::MakeWriter;

    use super::*;

    #[derive(Clone, Default)]
    struct SharedBuffer(Arc<Mutex<Vec<u8>>>);

    struct BufferWriter(Arc<Mutex<Vec<u8>>>);

    impl io::Write for BufferWriter {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0
                .lock()
                .expect("lock log buffer")
                .extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl<'a> MakeWriter<'a> for SharedBuffer {
        type Writer = BufferWriter;

        fn make_writer(&'a self) -> Self::Writer {
            BufferWriter(Arc::clone(&self.0))
        }
    }

    fn base_time() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 13, 12, 0, 0).unwrap()
    }

    #[tokio::test]
    async fn console_sms_provider_logs_otp_and_succeeds() {
        let buffer = SharedBuffer::default();
        let subscriber = tracing_subscriber::fmt()
            .with_ansi(false)
            .with_writer(buffer.clone())
            .finish();

        let provider = ConsoleSmsProvider;
        let _guard = tracing::subscriber::set_default(subscriber);
        let result = provider.send_otp("+15550101234", "042199").await;

        assert!(result.is_ok());

        let logged = String::from_utf8(buffer.0.lock().expect("lock log buffer").clone())
            .expect("valid utf-8 log");
        assert!(logged.contains("+15550101234"));
        assert!(logged.contains("042199"));
        assert!(logged.contains("ConsoleSmsProvider"));
    }

    #[tokio::test]
    async fn console_sms_provider_rejects_invalid_inputs() {
        let provider = ConsoleSmsProvider;

        assert_eq!(
            provider.send_otp("15550101234", "123456").await,
            Err(SmsError::InvalidPhone("15550101234".to_owned()))
        );
        assert_eq!(
            provider.send_otp("+15550101234", "12ab56").await,
            Err(SmsError::InvalidCode)
        );
    }

    #[tokio::test]
    async fn sms_provider_trait_is_object_safe() {
        let provider: Arc<dyn SmsProvider> = Arc::new(ConsoleSmsProvider);
        assert!(provider.send_otp("+442079460958", "654321").await.is_ok());
    }

    #[test]
    fn generate_otp_code_always_returns_six_ascii_digits() {
        let mut codes = std::collections::HashSet::new();
        for _ in 0..100 {
            let code = generate_otp_code();
            assert_eq!(code.len(), OTP_LENGTH);
            assert!(is_valid_otp_format(&code));
            codes.insert(code);
        }
        assert!(codes.len() > 1, "generated OTP codes should vary");
    }

    #[test]
    fn otp_format_and_e164_phone_validation_edge_cases() {
        assert!(is_valid_otp_format("000000"));
        assert!(is_valid_otp_format("987654"));
        assert!(!is_valid_otp_format("12345"));
        assert!(!is_valid_otp_format("1234567"));
        assert!(!is_valid_otp_format("12345a"));
        assert!(!is_valid_otp_format(""));

        assert!(is_valid_e164_phone("+15550101234"));
        assert!(is_valid_e164_phone("+1234567"));
        assert!(is_valid_e164_phone("+123456789012345"));
        assert!(!is_valid_e164_phone("15550101234"));
        assert!(!is_valid_e164_phone("+01234567"));
        assert!(!is_valid_e164_phone("+123456"));
        assert!(!is_valid_e164_phone("+1234567890123456"));
        assert!(!is_valid_e164_phone("+1555-010-1234"));
    }

    #[test]
    fn otp_record_validates_happy_path_and_prevents_replay() {
        let issued_at = base_time();
        let mut record = OtpRecord::new(
            "+15550101234",
            "004291",
            issued_at,
            Duration::seconds(OTP_TTL_SECS),
        );

        let verify_at = issued_at + Duration::seconds(45);
        assert_eq!(record.validate("004291", verify_at), Ok(()));
        assert_eq!(record.consumed_at, Some(verify_at));
        assert_eq!(
            record.validate("004291", verify_at + Duration::seconds(1)),
            Err(OtpValidationError::AlreadyConsumed)
        );
    }

    #[test]
    fn otp_record_rejects_expired_code() {
        let issued_at = base_time();
        let mut record = OtpRecord::new(
            "+15550101234",
            "123456",
            issued_at,
            Duration::seconds(OTP_TTL_SECS),
        );

        assert_eq!(
            record.validate("123456", issued_at + Duration::seconds(OTP_TTL_SECS)),
            Err(OtpValidationError::Expired)
        );
        assert_eq!(
            record.validate("123456", issued_at + Duration::seconds(OTP_TTL_SECS + 10)),
            Err(OtpValidationError::Expired)
        );
    }

    #[test]
    fn otp_record_tracks_mismatch_and_enforces_max_attempts() {
        let issued_at = base_time();
        let mut record = OtpRecord::new(
            "+15550101234",
            "123456",
            issued_at,
            Duration::seconds(OTP_TTL_SECS),
        );

        let check_at = issued_at + Duration::seconds(10);
        for attempt in 1..=OTP_MAX_ATTEMPTS {
            assert_eq!(
                record.validate("000000", check_at),
                Err(OtpValidationError::Mismatch)
            );
            assert_eq!(record.attempts, attempt);
        }

        assert_eq!(
            record.validate("123456", check_at),
            Err(OtpValidationError::TooManyAttempts)
        );
        assert!(record.consumed_at.is_none());
    }

    #[test]
    fn otp_record_rejects_malformed_candidate() {
        let issued_at = base_time();
        let mut record = OtpRecord::new(
            "+15550101234",
            "123456",
            issued_at,
            Duration::seconds(OTP_TTL_SECS),
        );

        assert_eq!(
            record.validate("abc", issued_at + Duration::seconds(5)),
            Err(OtpValidationError::InvalidFormat)
        );
        assert_eq!(record.attempts, 1);
    }
}
