# Communiktor for Rust

Send and receive WhatsApp messages, verification codes and mobile money payment links with the [Communiktor](https://communiktor.com) API.

It is asynchronous, and runs with [Tokio](https://tokio.rs). Dates are those of `chrono`, and free data is a `serde_json::Value`.

```sh
cargo add communiktor
```

## Send a message

Create an API key in your dashboard, and copy the identifier of the number that sends (such as `BUV3WTC`).

```rust
use communiktor::{Communiktor, Text};

let key = std::env::var("COMMUNIKTOR_API_KEY").expect("COMMUNIKTOR_API_KEY");
let wa = Communiktor::new(key).with_instance("BUV3WTC");

let id = wa.messages().send(Text::new("237690000000", "Your order is ready.")).await?;
```

The receiver is a phone number with its country code. You get the identifier of the message, found again in the webhooks.

Every kind of message takes the same options:

```rust
use chrono::{TimeDelta, Utc};
use communiktor::Text;
use serde_json::json;

let reminder = Text::new("237690000000", "See you tomorrow at 9.")
    .sends_at(Utc::now() + TimeDelta::days(1)) // sends later
    .metadata(json!({ "booking": 42 })); // given back in the webhooks
let id = wa.messages().send(reminder).await?;

wa.messages().cancel(&id).await?; // as long as it has not left
```

## Files, places and contacts

```rust
use communiktor::{Audio, Contact, ContactCard, Document, Image, Location};

let to = "237690000000";
let messages = wa.messages();

messages.send(Image::new(to, "https://example.com/dress.jpg").caption("The blue one")).await?;
messages.send(Document::new(to, "https://example.com/invoice.pdf").filename("invoice.pdf")).await?;
messages.send(Audio::new(to, "https://example.com/voice.ogg").as_note()).await?;
messages.send(Location::new(to, 4.05, 9.7).name("Our shop")).await?;

let card = ContactCard { fullname: "Awa Ndiaye".into(), phone: "237690000009".into(), ..Default::default() };
messages.send(Contact::new(to, card)).await?;
```

There is also `Video`. The link of a file must be public. If yours has none, because your program makes it or keeps it in a private folder, hand it over first:

```rust
use communiktor::Document;

let content = std::fs::read("/private/invoice.pdf").expect("the invoice");
let file = wa.files().upload("invoice.pdf", content).await?;

wa.messages().send(Document::new("237690000000", file.url).filename("invoice.pdf")).await?;
```

It takes 60 MB at most, and its link works for 7 days, also in the header of a template.

## The official WhatsApp API

A number of yours is either linked to a WhatsApp app, or on Meta's [official WhatsApp API](https://docs.communiktor.com/docs/official-api). You use the same calls with both, and `wa.instances().list()` tells which is which: its type is `linked` or `official`.

With an official number:

- **You write freely for 24 hours after the last message of a customer.** To write first, or later than that, send a template approved by Meta. Any other message is accepted, then fails: the reason comes in the `message.sent.failed` event.
- **Messages are paid from your message credit.** When it is too low, the API answers 402.
- **Contacts, groups, QR and pairing codes are for linked numbers only.** The API refuses them with a 400.

`wa.templates()` gives the approved templates and what each one takes. This one has two variables, a document in its header and a button that changes:

```rust
use communiktor::Template;

let invoice = Template::new("237690000000", "invoice_ready", "en")
    .variables(["Awa", "1024"])
    .header_document("https://example.com/invoice.pdf", "invoice.pdf") // or header_file, header_text
    .button(0, "A-1024"); // the end of its link
wa.messages().send(invoice).await?;
```

When your users choose the template, show one input for each of its `fields`, then send the answers in `value` by key, instead of the variables, the header and the buttons: `.value("body_1", "Awa").value("body_2", 1024)`.

## Verification codes

```rust
use communiktor::OtpRequest;

let code = wa.otp().send(OtpRequest { receiver: "237690000000".into(), ..Default::default() }).await?;
// Keep code.id in the session of the visitor, with the number.

if wa.otp().verify(&code.id, "482913").await?.verified {
    println!("The number is theirs.");
}
```

The code leaves from Communiktor's number. Set `instance` to send it from yours. A wrong code is not an error: look at `verified`.

Keep the identifier of the code on your server with the number it was sent to, in the session for example, and never take them from the browser: someone could confirm their own number and claim another.

## Payment links

```rust
use communiktor::PaymentLinkRequest;

let request = PaymentLinkRequest {
    amount: 15_000, // XAF
    description: "2 chargers".into(),
    receiver: Some("237690000000".into()), // leave it out to share link.url yourself
    ..Default::default()
};
let link = wa.payment_links().create(request).await?;

let status = wa.payment_links().get(&link.id).await?.status; // open, paid, expired or cancelled
```

## Receive messages and events

Add the address of your server on the page of your number, or with `wa.webhooks().create()`, and keep its secret. Give `verify_webhook` the body exactly as it was received:

```rust
use communiktor::{IncomingEvent, verify_webhook};

/// The status to answer.
fn receive(body: &[u8], signature: &str, secret: &str) -> u16 {
    let Ok(event) = verify_webhook(body, signature, secret) else {
        return 401;
    };
    if event.name == "message.incoming" {
        if let Ok(data) = event.read::<IncomingEvent>() {
            println!("{:?}: {}", data.message.sender, data.message.text);
        }
    }
    200
}
```

The signature is the `X-Communiktor-Signature` header. With axum, take the body as `axum::body::Bytes`.

No server? Read what you received in the last 30 days, page after page:

```rust
use communiktor::IncomingQuery;

let mut query = IncomingQuery::default();
loop {
    let page = wa.messages().incoming(query.clone()).await?;
    for message in page.messages {
        println!("{} {}", message.timestamp, message.text);
    }
    if page.next_cursor.is_none() {
        break;
    }
    query.cursor = page.next_cursor;
}
```

## Errors

```rust
use communiktor::{Error, Text};

match wa.messages().send(Text::new("237690000000", "Hello")).await {
    Ok(id) => println!("{id}"),
    Err(Error::Refused { status, message }) => eprintln!("{status} {message}"),
    Err(error) => eprintln!("{error}"),
}
```

| Status | Meaning |
|---|---|
| 400 | Refused, and the message says why. |
| 401 | Wrong key or number, or no active subscription. |
| 402 | Not enough message credit. |
| 404 | Not found, or already sent. |
| 409 | The first request with the same key is still running: wait, then send it again. |
| 422 | A value is missing or wrong, or the key was used for something else. |
| 429, 503 | Too many requests, or too busy: wait, then send it again. |

The library never sends a request again by itself. When the answer is lost, look at `error.is_uncertain()`: when it is true, the message may have left without us knowing; when it is false, nothing left.

### Send it again without sending it twice

Give the message a key of yours, 1 to 255 characters. For 24 hours, the same message with the same key leaves once, so you can send it again after a lost answer:

```rust
use communiktor::Text;

let ready = Text::new("237690000000", "Order 1024 is ready.");
let once = wa.with_idempotency_key("order-1024-ready");

let mut sent = once.messages().send(ready.clone()).await;
if sent.as_ref().is_err_and(|error| error.is_uncertain()) {
    // Wait a little, then: if the first one left, nothing more leaves.
    sent = once.messages().send(ready).await;
}
let id = sent?;
```

The codes and the payment links take one the same way. Take a new key for each new message: the same one with another content is refused with 422.

## Also

`wa.contacts()` checks whether a number is on WhatsApp and reads its profile, `wa.instances()` links and restarts your numbers, `wa.groups()` lists the groups, and `wa.account()` gives your credit. `wa.with_instance("OTHER")` is the same client for another number. For what has no method here yet, use `wa.request()`.

Full documentation: [docs.communiktor.com](https://docs.communiktor.com)

## License

MIT
