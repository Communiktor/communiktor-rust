use std::fmt;

/// Why a call failed.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// The API refused: 400 (the message says why), 401 wrong key or number, 402 not
    /// enough credit, 404 not found, 409 the first request with this key is still running,
    /// 422 a value is missing or wrong, 429 too many requests.
    Refused {
        /// Status of the HTTP answer.
        status: u16,
        /// What the API said.
        message: String,
    },
    /// Communiktor could not be reached: nothing was sent.
    Unreachable(reqwest::Error),
    /// No answer. The request may have been taken: check before you send it again.
    NoAnswer(reqwest::Error),
    /// A file could not be sent to the storage. No message left: you can try again.
    FileNotSent {
        /// Status of the HTTP answer, when there was one.
        status: Option<u16>,
        /// What cut the connection, when there was no answer.
        source: Option<reqwest::Error>,
    },
    /// The answer has not the expected shape.
    Unreadable(serde_json::Error),
    /// No number to use: see [`Communiktor::with_instance`](crate::Communiktor::with_instance).
    NoInstance,
    /// The path of a [`request`](crate::Communiktor::request) does not start with "/".
    InvalidPath,
    /// The key of [`with_idempotency_key`](crate::Communiktor::with_idempotency_key) has not
    /// 1 to 255 characters, or has accents.
    InvalidIdempotencyKey,
}

impl Error {
    /// Status of the answer, when there was one.
    pub fn status(&self) -> Option<u16> {
        match self {
            Self::Refused { status, .. } => Some(*status),
            Self::FileNotSent { status, .. } => *status,
            _ => None,
        }
    }

    /// True when the request may have been taken all the same: check before you send
    /// it again, or send it again with the same
    /// [idempotency key](crate::Communiktor::with_idempotency_key). When false, nothing was done.
    pub fn is_uncertain(&self) -> bool {
        match self {
            // A 503 comes before anything is done; the other failures of a server can come after.
            Self::Refused { status, .. } => {
                *status < 400 || matches!(*status, 408 | 409) || (*status >= 500 && *status != 503)
            }
            Self::NoAnswer(_) | Self::Unreadable(_) => true,
            Self::Unreachable(_)
            | Self::FileNotSent { .. }
            | Self::NoInstance
            | Self::InvalidPath
            | Self::InvalidIdempotencyKey => false,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused { message, .. } => f.write_str(message),
            Self::Unreachable(_) => f.write_str("Communiktor could not be reached"),
            Self::NoAnswer(_) => {
                f.write_str("no answer: the request may have been taken, check before you send it again")
            }
            Self::FileNotSent { status: Some(status), .. } => write!(f, "the file could not be sent ({status})"),
            Self::FileNotSent { .. } => f.write_str("the file could not be sent"),
            Self::Unreadable(_) => f.write_str("the answer could not be read"),
            Self::NoInstance => {
                f.write_str("say which number to use: Communiktor::new(key).with_instance(\"BUV3WTC\")")
            }
            Self::InvalidPath => f.write_str("a path starts with \"/\", such as /account"),
            Self::InvalidIdempotencyKey => f.write_str(
                "an idempotency key has 1 to 255 characters, without accents: an order number or a UUID for example",
            ),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Unreachable(error) | Self::NoAnswer(error) => Some(error),
            Self::FileNotSent { source, .. } => source.as_ref().map(|error| error as _),
            Self::Unreadable(error) => Some(error),
            _ => None,
        }
    }
}
