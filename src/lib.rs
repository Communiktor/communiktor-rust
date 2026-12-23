//! Send and receive WhatsApp messages, verification codes and mobile money
//! payment links with the [Communiktor](https://communiktor.com) API.
//!
//! ```no_run
//! use communiktor::{Communiktor, Text};
//!
//! # async fn example() -> communiktor::Result<()> {
//! let wa = Communiktor::new("your API key").with_instance("BUV3WTC");
//! let id = wa.messages().send(Text::new("237690000000", "Your order is ready.")).await?;
//! # Ok(())
//! # }
//! ```
//!
//! Everything starts from [`Communiktor`]. The messages are in [`messages`],
//! what the API gives back is in [`types`], and [`verify_webhook`] reads the
//! events you receive. The README has an example of each.
#![warn(missing_docs)]

mod error;
pub mod messages;
pub mod types;
mod webhook;

use std::time::Duration;

use reqwest::Method;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

pub use error::Error;
pub use messages::{Audio, Contact, ContactCard, Document, Image, Location, Message, Template, Text, Video};
pub use types::{IncomingQuery, OtpRequest, PaymentLinkRequest};
pub use webhook::{Event, IncomingEvent, SentEvent, SentMessage, SignatureError, verify_webhook};

/// The result of a call.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// The Communiktor API. Cloning it costs nothing.
#[derive(Clone)]
pub struct Communiktor {
    api_key: String,
    instance: Option<String>,
    idempotency_key: Option<String>,
    base_url: String,
    http: reqwest::Client,
}

impl std::fmt::Debug for Communiktor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Not the key: it would end in the logs.
        f.debug_struct("Communiktor")
            .field("instance", &self.instance)
            .field("base_url", &self.base_url)
            .finish_non_exhaustive()
    }
}

impl Communiktor {
    /// From an API key of your dashboard. It waits 30 seconds for an answer.
    pub fn new(api_key: impl Into<String>) -> Self {
        // A redirect is not followed: the key and the message would go to another host.
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("the HTTP client starts");
        Self {
            api_key: api_key.into(),
            instance: None,
            idempotency_key: None,
            base_url: "https://api.communiktor.com".into(),
            http,
        }
    }

    /// The number to use, by its identifier. `client.with_instance("OTHER")` gives the
    /// same client for another number.
    pub fn with_instance(&self, instance: impl Into<String>) -> Self {
        Self { instance: Some(instance.into()), ..self.clone() }
    }

    /// The same client for one request that must not be done twice, with a key of
    /// yours: 1 to 255 characters, such as an order number. For 24 hours, the same
    /// request with the same key is done once, and gives the first answer again.
    /// With another content, it is refused with 422.
    ///
    /// It works for the messages, the codes and the payment links:
    /// `client.with_idempotency_key("order-1024-ready").messages().send(...)`.
    pub fn with_idempotency_key(&self, key: impl Into<String>) -> Self {
        Self { idempotency_key: Some(key.into()), ..self.clone() }
    }

    /// Another HTTP client, with its own timeout or proxy. Build it with
    /// `.redirect(reqwest::redirect::Policy::none())`: by default, reqwest follows a
    /// redirect to another host with your API key.
    pub fn with_http(&self, http: reqwest::Client) -> Self {
        Self { http, ..self.clone() }
    }

    /// Another address of the API, for your tests.
    pub fn with_base_url(&self, url: impl Into<String>) -> Self {
        Self { base_url: url.into().trim_end_matches('/').into(), ..self.clone() }
    }

    /// Your team and its credit. The simplest way to check a key.
    pub async fn account(&self) -> Result<types::Account> {
        self.request(Method::GET, "/account", &json!({})).await
    }

    /// Sends, cancels and reads messages.
    pub fn messages(&self) -> Messages<'_> {
        Messages(self)
    }

    /// Files that have no public link: made by your program, or kept in a private folder.
    pub fn files(&self) -> Files<'_> {
        Files(self)
    }

    /// Verification codes. They leave from the number of Communiktor, unless
    /// the request names one of yours: the number of the client is not used here.
    pub fn otp(&self) -> Otp<'_> {
        Otp(self)
    }

    /// Mobile money links.
    pub fn payment_links(&self) -> PaymentLinks<'_> {
        PaymentLinks(self)
    }

    /// Checks numbers, and keeps the address book of the number.
    pub fn contacts(&self) -> Contacts<'_> {
        Contacts(self)
    }

    /// Your numbers.
    pub fn instances(&self) -> Instances<'_> {
        Instances(self)
    }

    /// The approved templates of an official number, with what each one takes.
    pub async fn templates(&self) -> Result<Vec<types::TemplateInfo>> {
        self.field("templates", Method::GET, "/templates", json!({})).await
    }

    /// The groups of the number. Send to one with its id and `to_group()`.
    pub async fn groups(&self) -> Result<Vec<types::Group>> {
        self.about(Method::GET, "/groups", json!({})).await
    }

    /// The addresses that receive the events. To read an event, see [`verify_webhook`].
    pub fn webhooks(&self) -> Webhooks<'_> {
        Webhooks(self)
    }

    /// Any call of the API, for what has no method here yet. The path starts with
    /// "/". The values are the body of a POST, the query otherwise. Gives the
    /// `data` of the answer.
    ///
    /// A call is never repeated by itself: a message could leave twice.
    pub async fn request<T: DeserializeOwned>(&self, method: Method, path: &str, values: &impl Serialize) -> Result<T> {
        // Anything else could name another host, and give it the key: "@other.com".
        if !path.starts_with('/') {
            return Err(Error::InvalidPath);
        }
        let key = self.idempotency_key.as_deref();
        if key.is_some_and(|key| !(1..=255).contains(&key.len()) || !key.bytes().all(|b| matches!(b, b' '..=b'~'))) {
            return Err(Error::InvalidIdempotencyKey);
        }
        let request = self
            .http
            .request(method.clone(), format!("{}{path}", self.base_url))
            .header("Accept", "application/json")
            .header("User-Agent", concat!("communiktor-rust/", env!("CARGO_PKG_VERSION")))
            .header("X-API-KEY", &self.api_key);
        let request = if let Some(key) = key { request.header("Idempotency-Key", key) } else { request };
        let request = if method == Method::POST { request.json(values) } else { request.query(values) };
        let lost = |error: reqwest::Error| {
            if error.is_connect() || error.is_builder() { Error::Unreachable(error) } else { Error::NoAnswer(error) }
        };
        let response = request.send().await.map_err(lost)?;
        let status = response.status().as_u16();
        let body = response.bytes().await.map_err(lost)?;

        // An answer that is not JSON does not come from the API: a proxy on the way.
        let mut answer: Value = serde_json::from_slice(&body).unwrap_or_default();
        if !(200..300).contains(&status) || answer["success"] != true {
            let message = answer["message"].as_str().filter(|said| !said.is_empty());
            return Err(Error::Refused {
                status,
                message: message.map_or_else(|| format!("Communiktor answered {status}."), str::to_owned),
            });
        }
        serde_json::from_value(answer["data"].take()).map_err(Error::Unreadable)
    }

    /// A call about the number of the client.
    async fn about<T: DeserializeOwned>(&self, method: Method, path: &str, mut values: Value) -> Result<T> {
        values["instance"] = self.instance.as_deref().ok_or(Error::NoInstance)?.into();
        self.request(method, path, &values).await
    }

    /// The same, for an answer with only one useful field.
    async fn field<T: DeserializeOwned>(&self, name: &str, method: Method, path: &str, values: Value) -> Result<T> {
        let mut data: Value = self.about(method, path, values).await?;
        serde_json::from_value(data[name].take()).map_err(Error::Unreadable)
    }

    async fn done(&self, method: Method, path: &str, values: Value) -> Result<()> {
        self.about::<Value>(method, path, values).await.map(drop)
    }
}

fn value(from: impl Serialize) -> Result<Value> {
    serde_json::to_value(from).map_err(Error::Unreadable)
}

/// See [`Communiktor::messages`].
#[derive(Debug)]
pub struct Messages<'a>(&'a Communiktor);

impl Messages<'_> {
    /// Sends a [`Text`], a [`Template`], an [`Image`]... and gives its
    /// identifier, found again in the webhooks.
    pub async fn send<M: Message>(&self, message: M) -> Result<String> {
        self.0.field("message", Method::POST, &format!("/messages/{}", M::KIND), value(message)?).await
    }

    /// Cancels a scheduled message. Refused with 404 once it left.
    pub async fn cancel(&self, message: &str) -> Result<()> {
        self.0.done(Method::POST, "/messages/cancel", json!({ "message": message })).await
    }

    /// One page of the messages received in the last 30 days, the newest first.
    /// For the next page, give its `next_cursor` as `cursor`.
    pub async fn incoming(&self, query: IncomingQuery) -> Result<types::IncomingPage> {
        self.0.about(Method::GET, "/messages/incoming", value(query)?).await
    }
}

/// See [`Communiktor::files`].
#[derive(Debug)]
pub struct Files<'a>(&'a Communiktor);

impl Files<'_> {
    /// Hands over a file, 60 MB at most, and gives its link, for a message or
    /// the header of a template. The link works for 7 days. The extension of
    /// the name says what the file is.
    ///
    /// It waits 30 seconds, and one more for each 50 KB.
    pub async fn upload(&self, filename: &str, content: impl Into<Vec<u8>>) -> Result<types::UploadedFile> {
        #[derive(serde::Deserialize)]
        struct Prepared {
            upload: Address,
            #[serde(flatten)]
            file: types::UploadedFile,
        }
        #[derive(serde::Deserialize)]
        struct Address {
            url: String,
        }
        let content = content.into();
        let size = content.len() as u64;
        let prepared: Prepared =
            self.0.about(Method::POST, "/files", json!({ "filename": filename, "size": size })).await?;

        // Straight to the storage, without the API key.
        let request = self
            .0
            .http
            .put(prepared.upload.url)
            .header("Content-Type", "application/octet-stream")
            .timeout(Duration::from_secs(30) + Duration::from_millis(size / 50))
            .body(content);
        // The address lets anyone replace the file for a while: not in the logs.
        let lost = |error: reqwest::Error| Error::FileNotSent { status: None, source: Some(error.without_url()) };
        let status = request.send().await.map_err(lost)?.status();
        if !status.is_success() {
            return Err(Error::FileNotSent { status: Some(status.as_u16()), source: None });
        }
        Ok(prepared.file)
    }
}

/// See [`Communiktor::otp`].
#[derive(Debug)]
pub struct Otp<'a>(&'a Communiktor);

impl Otp<'_> {
    /// Sends a code.
    pub async fn send(&self, code: OtpRequest) -> Result<types::Otp> {
        self.0.request(Method::POST, "/otp/send", &code).await
    }

    /// Checks the code typed. A wrong code is not an error: look at `verified`.
    pub async fn verify(&self, id: &str, code: &str) -> Result<types::OtpResult> {
        self.0.request(Method::POST, "/otp/verify", &json!({ "otp": id, "code": code })).await
    }
}

/// See [`Communiktor::payment_links`].
#[derive(Debug)]
pub struct PaymentLinks<'a>(&'a Communiktor);

impl PaymentLinks<'_> {
    /// Makes a link and, when it has a receiver, sends it.
    pub async fn create(&self, link: PaymentLinkRequest) -> Result<types::PaymentLink> {
        self.0.about(Method::POST, "/payment-links", value(link)?).await
    }

    /// By its identifier or its code.
    pub async fn get(&self, link: &str) -> Result<types::PaymentLink> {
        self.0.about(Method::GET, "/payment-links", json!({ "link": link })).await
    }
}

/// See [`Communiktor::contacts`].
#[derive(Debug)]
pub struct Contacts<'a>(&'a Communiktor);

impl Contacts<'_> {
    /// Whether a number is on WhatsApp.
    pub async fn check(&self, phone: &str) -> Result<bool> {
        match self.0.done(Method::POST, "/contacts/check", json!({ "phone": phone })).await {
            Ok(()) => Ok(true),
            Err(Error::Refused { status: 400, message })
                if message.to_lowercase().contains("not registered on whatsapp") =>
            {
                Ok(false)
            }
            Err(error) => Err(error),
        }
    }

    /// What WhatsApp shows of a number: picture, about text, business.
    pub async fn info(&self, phone: &str) -> Result<types::Profile> {
        self.0.about(Method::POST, "/contacts/info", json!({ "phone": phone })).await
    }

    /// Adds a contact to the address book of the number, or changes its name.
    pub async fn save(&self, phone: &str, firstname: &str, lastname: &str) -> Result<()> {
        self.0
            .done(
                Method::POST,
                "/contacts/push",
                json!({ "phone": phone, "firstname": firstname, "lastname": lastname }),
            )
            .await
    }

    /// Removes a contact from the address book of the number.
    pub async fn delete(&self, phone: &str) -> Result<()> {
        self.0.done(Method::POST, "/contacts/delete", json!({ "phone": phone })).await
    }
}

/// See [`Communiktor::instances`].
#[derive(Debug)]
pub struct Instances<'a>(&'a Communiktor);

impl Instances<'_> {
    /// The numbers of your team.
    pub async fn list(&self) -> Result<Vec<types::Instance>> {
        let mut data: Value = self.0.request(Method::GET, "/instances", &json!({})).await?;
        serde_json::from_value(data["instances"].take()).map_err(Error::Unreadable)
    }

    /// Starts the number of the client.
    pub async fn start(&self) -> Result<()> {
        self.0.done(Method::POST, "/instances/start", json!({})).await
    }

    /// Restarts it.
    pub async fn restart(&self) -> Result<()> {
        self.0.done(Method::POST, "/instances/restart", json!({})).await
    }

    /// Stops it. Its link with WhatsApp is kept.
    pub async fn stop(&self) -> Result<()> {
        self.0.done(Method::POST, "/instances/stop", json!({})).await
    }

    /// Logs it out of WhatsApp: it must be linked again.
    pub async fn disconnect(&self) -> Result<()> {
        self.0.done(Method::POST, "/instances/disconnect", json!({})).await
    }

    /// The content of the QR code to scan. It changes about every 20 seconds.
    pub async fn qr(&self) -> Result<String> {
        self.0.field("qrCode", Method::GET, "/instances/qr", json!({})).await
    }

    /// The code to type in WhatsApp instead of scanning.
    pub async fn pairing_code(&self, phone: &str) -> Result<String> {
        self.0.field("code", Method::POST, "/instances/code", json!({ "phone": phone })).await
    }
}

/// See [`Communiktor::webhooks`].
#[derive(Debug)]
pub struct Webhooks<'a>(&'a Communiktor);

impl Webhooks<'_> {
    /// Adds an address. The same one again changes its events and keeps its secret.
    pub async fn create(&self, url: &str, events: &[&str]) -> Result<types::Webhook> {
        self.0.about(Method::POST, "/webhooks", json!({ "url": url, "events": events })).await
    }

    /// The addresses added with the API.
    pub async fn list(&self) -> Result<Vec<types::Webhook>> {
        self.0.field("webhooks", Method::GET, "/webhooks", json!({})).await
    }

    /// Removes an address.
    pub async fn delete(&self, webhook: &str) -> Result<()> {
        self.0.done(Method::DELETE, "/webhooks", json!({ "webhook": webhook })).await
    }
}
