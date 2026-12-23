//! The messages to send. Each one is made with `new`, then completed.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::Value;

/// Options every message takes.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Options {
    #[serde(skip_serializing_if = "Option::is_none")]
    sends_at: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reply_to: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    group: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    metadata: Option<Value>,
}

/// A message of this library.
pub trait Message: Serialize + sealed::Sealed + Send + Sync {
    /// Last part of its path.
    #[doc(hidden)]
    const KIND: &'static str;
}

mod sealed {
    pub trait Sealed {}
}

macro_rules! message {
    ($name:ident, $kind:literal) => {
        impl sealed::Sealed for $name {}
        impl Message for $name {
            const KIND: &'static str = $kind;
        }
        impl $name {
            /// Sends it later.
            pub fn sends_at(mut self, date: impl Into<DateTime<Utc>>) -> Self {
                self.options.sends_at = Some(date.into());
                self
            }

            /// The message this one answers: the id of a received or of a sent one.
            pub fn reply_to(mut self, message: impl Into<String>) -> Self {
                self.options.reply_to = Some(message.into());
                self
            }

            /// Yours, an object: given back in the webhooks of this message.
            pub fn metadata(mut self, metadata: Value) -> Self {
                self.options.metadata = Some(metadata);
                self
            }
        }
    };
}

macro_rules! group {
    ($($name:ident),+) => {$(
        impl $name {
            /// The receiver is the id of a group.
            pub fn to_group(mut self) -> Self {
                self.options.group = Some(true);
                self
            }
        }
    )+};
}

macro_rules! view_once {
    ($($name:ident),+) => {$(
        impl $name {
            /// The receiver can open it only once.
            pub fn view_once(mut self) -> Self {
                self.view_once = Some(true);
                self
            }
        }
    )+};
}

macro_rules! caption {
    ($($name:ident),+) => {$(
        impl $name {
            /// The text under the file.
            pub fn caption(mut self, caption: impl Into<String>) -> Self {
                self.caption = Some(caption.into());
                self
            }
        }
    )+};
}

message!(Text, "text");
message!(Template, "template");
message!(Image, "image");
message!(Video, "video");
message!(Audio, "audio");
message!(Document, "document");
message!(Location, "location");
message!(Contact, "vcard");
group!(Text, Image, Video, Audio, Document, Location, Contact);
view_once!(Image, Video, Audio, Document);
caption!(Image, Video, Document);

/// A text.
#[derive(Debug, Clone, Serialize)]
pub struct Text {
    receiver: String,
    text: String,
    #[serde(flatten)]
    options: Options,
}

impl Text {
    /// The receiver is a phone number with its country code, such as 237690000000.
    pub fn new(receiver: impl Into<String>, text: impl Into<String>) -> Self {
        Self { receiver: receiver.into(), text: text.into(), options: Options::default() }
    }
}

/// A template approved by Meta. Official numbers only: the way to write first to someone.
#[derive(Debug, Clone, Serialize)]
pub struct Template {
    receiver: String,
    template: String,
    language: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    variables: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    header: Option<Header>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    buttons: Vec<Button>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    values: BTreeMap<String, String>,
    #[serde(flatten)]
    options: Options,
}

#[derive(Debug, Clone, Default, Serialize)]
struct Header {
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    filename: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct Button {
    index: u8,
    value: String,
}

impl Template {
    /// The language is as shown in the dashboard: fr, en_US, pt_BR...
    pub fn new(receiver: impl Into<String>, template: impl Into<String>, language: impl Into<String>) -> Self {
        Self {
            receiver: receiver.into(),
            template: template.into(),
            language: language.into(),
            variables: vec![],
            header: None,
            buttons: vec![],
            values: BTreeMap::new(),
            options: Options::default(),
        }
    }

    /// Values of {{1}}, {{2}}... in the text, in order.
    pub fn variables<T: ToString>(mut self, values: impl IntoIterator<Item = T>) -> Self {
        self.variables = values.into_iter().map(|value| value.to_string()).collect();
        self
    }

    /// For a header with a text that changes.
    pub fn header_text(mut self, text: impl Into<String>) -> Self {
        self.header = Some(Header { text: Some(text.into()), ..Header::default() });
        self
    }

    /// For a header with an image or a video: its public link.
    pub fn header_file(mut self, url: impl Into<String>) -> Self {
        self.header = Some(Header { url: Some(url.into()), ..Header::default() });
        self
    }

    /// For a header with a document: its public link, and the name shown to the receiver.
    pub fn header_document(mut self, url: impl Into<String>, filename: impl Into<String>) -> Self {
        self.header = Some(Header { url: Some(url.into()), filename: Some(filename.into()), text: None });
        self
    }

    /// The value of a button that changes, by position: the first is 0.
    pub fn button(mut self, index: u8, value: impl Into<String>) -> Self {
        self.buttons.push(Button { index, value: value.into() });
        self
    }

    /// Instead of the variables, the header and the buttons: the value of one of the `fields` of the template, by its key.
    pub fn value(mut self, key: impl Into<String>, value: impl ToString) -> Self {
        self.values.insert(key.into(), value.to_string());
        self
    }
}

/// An image, from its public link.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Image {
    receiver: String,
    url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    caption: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    view_once: Option<bool>,
    #[serde(flatten)]
    options: Options,
}

impl Image {
    /// The image at a public link.
    pub fn new(receiver: impl Into<String>, url: impl Into<String>) -> Self {
        Self { receiver: receiver.into(), url: url.into(), caption: None, view_once: None, options: Options::default() }
    }
}

/// A video, from its public link.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Video {
    receiver: String,
    url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    caption: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    as_gif: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    as_note: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    view_once: Option<bool>,
    #[serde(flatten)]
    options: Options,
}

impl Video {
    /// The video at a public link.
    pub fn new(receiver: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            receiver: receiver.into(),
            url: url.into(),
            caption: None,
            as_gif: None,
            as_note: None,
            view_once: None,
            options: Options::default(),
        }
    }

    /// Plays in a loop, without sound.
    pub fn as_gif(mut self) -> Self {
        self.as_gif = Some(true);
        self
    }

    /// Round video note.
    pub fn as_note(mut self) -> Self {
        self.as_note = Some(true);
        self
    }
}

/// An audio file, from its public link.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Audio {
    receiver: String,
    url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    as_note: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    view_once: Option<bool>,
    #[serde(flatten)]
    options: Options,
}

impl Audio {
    /// The audio file at a public link.
    pub fn new(receiver: impl Into<String>, url: impl Into<String>) -> Self {
        Self { receiver: receiver.into(), url: url.into(), as_note: None, view_once: None, options: Options::default() }
    }

    /// Voice note.
    pub fn as_note(mut self) -> Self {
        self.as_note = Some(true);
        self
    }
}

/// A file, from its public link.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    receiver: String,
    url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    filename: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    caption: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    view_once: Option<bool>,
    #[serde(flatten)]
    options: Options,
}

impl Document {
    /// The file at a public link.
    pub fn new(receiver: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            receiver: receiver.into(),
            url: url.into(),
            filename: None,
            caption: None,
            view_once: None,
            options: Options::default(),
        }
    }

    /// Name shown to the receiver.
    pub fn filename(mut self, filename: impl Into<String>) -> Self {
        self.filename = Some(filename.into());
        self
    }
}

/// A place on the map.
#[derive(Debug, Clone, Serialize)]
pub struct Location {
    receiver: String,
    location: Place,
    #[serde(flatten)]
    options: Options,
}

#[derive(Debug, Clone, Serialize)]
struct Place {
    latitude: f64,
    longitude: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    address: Option<String>,
}

impl Location {
    /// A place, by its latitude and its longitude.
    pub fn new(receiver: impl Into<String>, latitude: f64, longitude: f64) -> Self {
        Self {
            receiver: receiver.into(),
            location: Place { latitude, longitude, name: None, address: None },
            options: Options::default(),
        }
    }

    /// Name of the place.
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.location.name = Some(name.into());
        self
    }

    /// Address of the place.
    pub fn address(mut self, address: impl Into<String>) -> Self {
        self.location.address = Some(address.into());
        self
    }
}

/// A contact card.
#[derive(Debug, Clone, Serialize)]
pub struct Contact {
    receiver: String,
    name: String,
    contact: ContactCard,
    #[serde(flatten)]
    options: Options,
}

/// What a contact card holds. The full name and the phone are needed.
#[derive(Debug, Clone, Default, Serialize)]
#[allow(missing_docs)]
pub struct ContactCard {
    pub fullname: String,
    pub phone: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waid: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub organization: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl Contact {
    /// The message shows the full name of the contact.
    pub fn new(receiver: impl Into<String>, contact: ContactCard) -> Self {
        Self { receiver: receiver.into(), name: contact.fullname.clone(), contact, options: Options::default() }
    }

    /// Another name to show on the message.
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }
}
