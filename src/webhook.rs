use std::time::{SystemTime, UNIX_EPOCH};

use hmac::{Hmac, KeyInit, Mac};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use sha2::Sha256;

use crate::types::IncomingMessage;

const TOLERANCE: u64 = 300;

/// An event that does not come from Communiktor, or is too old: answer 401.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignatureError;

impl std::fmt::Display for SignatureError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the signature is missing, wrong or too old")
    }
}

impl std::error::Error for SignatureError {}

/// What a webhook receives.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
pub struct Event {
    /// message.incoming, message.sent.failed, payment.completed...
    #[serde(rename = "event")]
    pub name: String,
    /// The number it is about.
    pub instance: String,
    /// Read it with [`Event::read`].
    #[serde(default)]
    pub data: Value,
}

impl Event {
    /// The data of the event: [`IncomingEvent`], [`SentEvent`],
    /// [`PaymentLink`](crate::types::PaymentLink) or a type of yours.
    pub fn read<T: DeserializeOwned>(&self) -> serde_json::Result<T> {
        T::deserialize(&self.data)
    }
}

/// Data of `message.incoming`.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
pub struct IncomingEvent {
    /// The message received.
    pub message: IncomingMessage,
}

/// Data of `message.sent`, `message.sent.failed`, `message.received` and `message.read`.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
pub struct SentEvent {
    /// The message it is about.
    pub message: SentMessage,
    /// Why it failed.
    pub reason: Option<String>,
    /// What you gave when you sent it.
    #[serde(default)]
    pub metadata: Value,
}

/// A message sent, in an event.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
#[allow(missing_docs)]
pub struct SentMessage {
    /// The identifier you got when you sent it.
    #[serde(rename = "message")]
    pub id: String,
    pub receiver: String,
    #[serde(default)]
    pub group: bool,
    pub text: Option<String>,
    pub url: Option<String>,
}

/// Checks that an event comes from Communiktor, and reads it.
///
/// Give the body as it was received, the `X-Communiktor-Signature` header, and
/// the secret of the address (`whsec_...`).
pub fn verify_webhook(body: &[u8], signature: &str, secret: &str) -> Result<Event, SignatureError> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs());
    verify_at(body, signature, secret, now)
}

fn verify_at(body: &[u8], signature: &str, secret: &str, now: u64) -> Result<Event, SignatureError> {
    let (time, hash) = signature.strip_prefix("t=").and_then(|rest| rest.split_once(",v1=")).ok_or(SignatureError)?;
    if time.len() > 15 || !time.bytes().all(|b| b.is_ascii_digit()) {
        return Err(SignatureError);
    }
    let seconds: u64 = time.parse().map_err(|_| SignatureError)?;
    if secret.is_empty() || now.abs_diff(seconds) > TOLERANCE {
        return Err(SignatureError);
    }
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).map_err(|_| SignatureError)?;
    mac.update(time.as_bytes());
    mac.update(b".");
    mac.update(body);
    // Compared in constant time.
    mac.verify_slice(&bytes(hash).ok_or(SignatureError)?).map_err(|_| SignatureError)?;
    serde_json::from_slice(body).map_err(|_| SignatureError)
}

fn bytes(hash: &str) -> Option<Vec<u8>> {
    if hash.len() != 64 || !hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return None;
    }
    (0..64).step_by(2).map(|i| u8::from_str_radix(&hash[i..i + 2], 16).ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: &str = r#"{"event":"instance.connected","instance":"SHOP","data":null}"#;
    /// Shared by all our libraries: a change here would break them.
    const SIGNATURE: &str = "t=1793181600,v1=e8c3f758bd2f87426cec60a62b1763754869168a30ab0d940dc79b8a4e6d5694";

    #[test]
    fn reads_an_event_that_comes_from_communiktor() {
        let event = verify_at(BODY.as_bytes(), SIGNATURE, "whsec_shared", 1793181600 + 299).unwrap();
        assert_eq!((event.name.as_str(), event.instance.as_str()), ("instance.connected", "SHOP"));
    }

    #[test]
    fn refuses_any_other() {
        let now = 1793181600;
        let evil = BODY.replace("SHOP", "EVIL");
        for (name, body, signature, secret, now) in [
            ("changed", evil.as_str(), SIGNATURE, "whsec_shared", now),
            ("another secret", BODY, SIGNATURE, "whsec_other", now),
            ("no secret set", BODY, SIGNATURE, "", now),
            ("too old", BODY, SIGNATURE, "whsec_shared", now + 301),
            ("not signed", BODY, "", "whsec_shared", now),
            ("badly written", BODY, &SIGNATURE.to_uppercase(), "whsec_shared", now),
            ("16 digits", BODY, &SIGNATURE.replace("1793181600", &"9".repeat(16)), "whsec_shared", now),
            ("400 digits", BODY, &SIGNATURE.replace("1793181600", &"9".repeat(400)), "whsec_shared", now),
            ("a sign", BODY, &SIGNATURE.replace("1793181600", "+1793181600"), "whsec_shared", now),
            ("cut", BODY, &SIGNATURE[..60], "whsec_shared", now),
            ("not hexadecimal", BODY, &SIGNATURE.replace("e8c3", "é8c"), "whsec_shared", now),
        ] {
            assert_eq!(verify_at(body.as_bytes(), signature, secret, now).unwrap_err(), SignatureError, "{name}");
        }
    }

    #[test]
    fn reads_the_data_of_the_events() {
        let event: Event = serde_json::from_str(
            r#"{"event":"message.sent.failed","instance":"SHOP","data":{"message":{"instanceId":"SHOP","message":"m-1","receiver":"1","group":false},"reason":"no","metadata":{"order":1024}}}"#,
        )
        .unwrap();
        let sent: SentEvent = event.read().unwrap();
        assert_eq!(
            (sent.message.id.as_str(), sent.reason.as_deref(), &sent.metadata["order"]),
            ("m-1", Some("no"), &Value::from(1024))
        );
        assert!(event.read::<IncomingEvent>().is_err());
    }
}
