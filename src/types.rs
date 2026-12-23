//! What the API gives back.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Your team and its credit.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Account {
    /// Name of the team.
    pub team: String,
    /// The message credit left.
    pub credit: Credit,
    /// Verification codes can leave from the number of Communiktor.
    pub otp_service: bool,
    /// Payment links can be made.
    pub payment_links: bool,
}

/// A credit and its currency.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
#[allow(missing_docs)]
pub struct Credit {
    pub balance: f64,
    pub currency: String,
}

/// A number of your team.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
pub struct Instance {
    /// The identifier to give to [`with_instance`](crate::Communiktor::with_instance).
    #[serde(rename = "instance")]
    pub id: String,
    /// Its name in the dashboard.
    pub name: String,
    /// None until it is linked to a number.
    pub phone: Option<String>,
    /// `linked`: a WhatsApp app. `official`: the WhatsApp API of Meta, which needs a template to write first.
    #[serde(rename = "type")]
    pub kind: String,
    /// `connected` when it can send.
    pub status: String,
    /// False when its subscription ended: it does not send anymore.
    pub active: bool,
}

/// An approved template, with what it takes.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
#[allow(missing_docs)]
pub struct TemplateInfo {
    #[serde(rename = "template")]
    pub name: String,
    pub language: String,
    pub category: String,
    pub body: Option<String>,
    /// How many values to give in `variables`.
    pub variables: usize,
    pub header: Option<TemplateHeader>,
    pub footer: Option<String>,
    pub buttons: Vec<TemplateButton>,
    /// What to ask for this template, to build a form. The answers go in [`Template::value`](crate::Template::value), by key.
    pub fields: Vec<TemplateField>,
}

/// What to ask to send a template.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
#[allow(missing_docs)]
pub struct TemplateField {
    pub key: String,
    pub label: String,
    pub example: Option<String>,
    pub required: bool,
}

/// Header of a template.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
#[allow(missing_docs)]
pub struct TemplateHeader {
    #[serde(rename = "type")]
    pub kind: String,
    pub text: Option<String>,
    /// `url`, `text`, or nothing.
    pub takes: Option<String>,
}

/// Button of a template.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
#[allow(missing_docs)]
pub struct TemplateButton {
    pub index: u8,
    #[serde(rename = "type")]
    pub kind: String,
    pub text: Option<String>,
    pub url: Option<String>,
    pub takes_value: bool,
}

/// A WhatsApp group.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
#[allow(missing_docs)]
pub struct Group {
    /// The receiver to give, with `to_group()`.
    pub id: String,
    pub subject: String,
    #[serde(default)]
    pub size: u32,
}

/// What WhatsApp shows of a number.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
#[allow(missing_docs)]
pub struct Profile {
    pub phone: String,
    pub on_whats_app: bool,
    pub name: Option<String>,
    pub picture: Option<String>,
    pub about: Option<About>,
    /// For business accounts: description, category, email, website and address.
    pub business: Option<Value>,
}

/// About text of a profile.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
#[allow(missing_docs)]
pub struct About {
    pub text: String,
    pub set_at: Option<DateTime<Utc>>,
}

/// A verification code to send. Only the receiver is needed.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OtpRequest {
    /// Phone number with its country code.
    pub receiver: String,
    /// One of your numbers. Without it, the code leaves from the number of Communiktor.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instance: Option<String>,
    /// Digits of the code, 4 to 10. Default: 6.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub length: Option<u32>,
    /// Seconds the code is valid, 60 to 3600. Default: 600.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_in: Option<u32>,
    /// Tries allowed, 1 to 10. Default: 5.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_attempts: Option<u32>,
    /// Language of the message: en, fr...
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// Name shown in the message (linked numbers).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brand: Option<String>,
    /// Your own text, with {code} (linked numbers).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// Authentication template to use (official numbers).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,
    /// Yours, given back in the webhooks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<Value>,
}

/// A verification code sent.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
#[allow(missing_docs)]
pub struct Otp {
    /// Give it to `verify` with the code typed.
    #[serde(rename = "otp")]
    pub id: String,
    pub receiver: String,
    pub expires_at: DateTime<Utc>,
    pub max_attempts: u32,
    /// `shared`: the number of Communiktor. `instance`: yours.
    pub sender: String,
    pub message: String,
    pub cost: Option<f64>,
}

/// Whether a code is the right one.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
#[allow(missing_docs)]
pub struct OtpResult {
    pub verified: bool,
    /// verified, pending (wrong, with tries left), expired, too_many_attempts, replaced.
    pub status: String,
    pub attempts_left: i32,
}

/// A mobile money link to create. With a receiver, it is also sent.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaymentLinkRequest {
    /// In CFA francs (XAF), 100 to 5,000,000.
    pub amount: i64,
    /// What it is for.
    pub description: String,
    /// Phone number the link is sent to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub receiver: Option<String>,
    /// 1 to 30. Default: 7.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_in_days: Option<u32>,
    /// Sent to the customer once paid.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confirmation_message: Option<String>,
    /// `Some(false)` creates the link without sending it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub send: Option<bool>,
    /// Yours, given back when the link is paid.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<Value>,
}

/// A mobile money link.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
#[allow(missing_docs)]
pub struct PaymentLink {
    #[serde(rename = "link")]
    pub id: String,
    pub code: String,
    pub url: String,
    /// open, paid, expired or cancelled.
    pub status: String,
    pub amount: i64,
    pub currency: String,
    pub description: String,
    pub receiver: Option<String>,
    pub expires_at: Option<DateTime<Utc>>,
    pub paid_at: Option<DateTime<Utc>>,
    pub metadata: Option<Value>,
    /// After `create`: whether the link left on WhatsApp.
    #[serde(default)]
    pub sent: bool,
    /// After `create`: the message that holds the link.
    pub message: Option<String>,
    /// After `create`: why it did not leave.
    pub reason: Option<String>,
}

/// A file ready to be sent.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct UploadedFile {
    /// To give to a message, or to the header of a template.
    pub url: String,
    /// The link works until then: do not schedule a message later.
    pub expires_at: DateTime<Utc>,
}

/// A message received.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
#[allow(missing_docs)]
pub struct IncomingMessage {
    pub id: String,
    /// text, image, video, audio, document, location or vcard.
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub text: String,
    pub mime: Option<String>,
    pub sender: Option<String>,
    pub name: Option<String>,
    pub timestamp: DateTime<Utc>,
    pub reply_to: Option<String>,
    pub media: Option<Media>,
    pub location: Option<Place>,
    pub contact: Option<Card>,
    /// In a webhook only: messages of groups are not kept.
    #[serde(default)]
    pub group: bool,
    pub group_id: Option<String>,
    pub participant: Option<String>,
}

/// File of a message received. Its link does not last: download it.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
#[allow(missing_docs)]
pub struct Media {
    pub url: Option<String>,
    pub expires_at: Option<DateTime<Utc>>,
    pub mime: Option<String>,
    pub size: Option<i64>,
    pub file_name: Option<String>,
}

/// A place received.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
#[allow(missing_docs)]
pub struct Place {
    pub latitude: f64,
    pub longitude: f64,
    pub name: Option<String>,
    pub address: Option<String>,
}

/// A contact card received.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
#[allow(missing_docs)]
pub struct Card {
    pub name: Option<String>,
    /// The card itself, in the vCard format.
    pub vcard: String,
}

/// Which received messages to read. All can be left out.
#[derive(Debug, Clone, Default, Serialize)]
pub struct IncomingQuery {
    /// Only the messages of this number.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phone: Option<String>,
    /// Received at this time or after.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub since: Option<DateTime<Utc>>,
    /// Received before this time.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub until: Option<DateTime<Utc>>,
    /// Messages per page, 1 to 100. Default: 50.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// `next_cursor` of the page before.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

/// A page of received messages, the newest first.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
#[allow(missing_docs)]
pub struct IncomingPage {
    pub messages: Vec<IncomingMessage>,
    /// None on the last page.
    pub next_cursor: Option<String>,
}

/// An address that receives the events.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
#[allow(missing_docs)]
pub struct Webhook {
    #[serde(rename = "webhook")]
    pub id: String,
    pub url: String,
    pub events: Vec<String>,
    /// After `create` only. It signs the events of this address: keep it.
    pub secret: Option<String>,
    pub source: Option<String>,
    /// Events it did not take since it last answered.
    #[serde(default)]
    pub lost: i32,
    pub created_at: Option<DateTime<Utc>>,
}
