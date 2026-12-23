use std::time::Duration;

use communiktor::{
    Communiktor, Contact, ContactCard, Error, IncomingQuery, Location, OtpRequest, PaymentLinkRequest, Template, Text,
};
use serde_json::{Value, json};
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, ResponseTemplate};

/// An API that gives the answers prepared, in order.
async fn api(answers: Vec<ResponseTemplate>) -> (MockServer, Communiktor) {
    let server = MockServer::start().await;
    for (index, answer) in answers.into_iter().enumerate() {
        let priority = u8::try_from(index + 1).unwrap();
        Mock::given(any()).respond_with(answer).up_to_n_times(1).with_priority(priority).mount(&server).await;
    }
    let client = Communiktor::new("key").with_base_url(format!("{}/", server.uri())).with_instance("SHOP");
    (server, client)
}

fn answer(data: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({ "success": true, "code": 200, "message": "OK", "data": data }))
}

fn refusal(status: u16, message: &str) -> ResponseTemplate {
    ResponseTemplate::new(status)
        .set_body_json(json!({ "success": false, "code": status, "message": message, "data": null }))
}

fn sent() -> ResponseTemplate {
    answer(json!({ "message": "m-1" }))
}

async fn bodies(server: &MockServer) -> Vec<Value> {
    let requests = server.received_requests().await.unwrap();
    requests.iter().map(|request| serde_json::from_slice(&request.body).unwrap_or_default()).collect()
}

#[tokio::test]
async fn sends_a_text_and_gives_its_identifier() {
    let (server, client) = api(vec![sent()]).await;
    let at = chrono::DateTime::parse_from_rfc3339("2027-01-05T10:00:00+01:00").unwrap();
    let text = Text::new("237690000000", "Ça va ?").sends_at(at).metadata(json!({ "order": 1024 }));
    assert_eq!(client.messages().send(text).await.unwrap(), "m-1");

    let request = &server.received_requests().await.unwrap()[0];
    assert_eq!((request.method.as_str(), request.url.path()), ("POST", "/messages/text"));
    assert_eq!(request.headers["X-API-KEY"], "key");
    assert!(request.headers["User-Agent"].to_str().unwrap().starts_with("communiktor-rust/"));
    assert_eq!(
        bodies(&server).await[0],
        json!({ "instance": "SHOP", "receiver": "237690000000", "text": "Ça va ?", "sendsAt": "2027-01-05T09:00:00Z", "metadata": { "order": 1024 } })
    );
}

#[tokio::test]
async fn says_which_number_is_missing_before_calling() {
    let error = Communiktor::new("key").messages().send(Text::new("1", "Hello")).await.unwrap_err();
    assert!(matches!(error, Error::NoInstance));
}

#[tokio::test]
async fn a_redirect_is_not_followed() {
    let other = MockServer::start().await;
    let moved = || {
        ResponseTemplate::new(307)
            .insert_header("Location", format!("{}/taken", other.uri()))
            .set_body_json(json!({ "success": true }))
    };
    let storage = MockServer::start().await;
    Mock::given(any()).respond_with(moved()).mount(&storage).await;
    let prepared = answer(json!({
        "url": "https://files.test/a.pdf", "expiresAt": "2026-12-30T10:00:00Z", "upload": { "url": storage.uri() },
    }));
    let (_server, client) = api(vec![moved(), moved(), prepared]).await;
    assert_eq!(client.account().await.unwrap_err().status(), Some(307));
    assert_eq!(client.messages().send(Text::new("1", "Hello")).await.unwrap_err().status(), Some(307));
    assert_eq!(client.files().upload("a.pdf", b"abc").await.unwrap_err().status(), Some(307));
    assert!(other.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn a_path_cannot_name_another_host() {
    let (server, client) = api(vec![]).await;
    for path in ["@other.test/x", ".other.test/x", ":1@other.test/x", "account", ""] {
        let error = client.request::<Value>(reqwest::Method::GET, path, &json!({})).await.unwrap_err();
        assert!(matches!(error, Error::InvalidPath) && !error.is_uncertain(), "{path}: {error:?}");
    }
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn another_number_is_another_client() {
    let (server, client) = api(vec![sent(), sent()]).await;
    client.with_instance("OTHER").messages().send(Text::new("1", "Hello")).await.unwrap();
    client.messages().send(Text::new("1", "Hello")).await.unwrap();
    let instances: Vec<_> = bodies(&server).await.iter().map(|body| body["instance"].clone()).collect();
    assert_eq!(instances, ["OTHER", "SHOP"]);
}

#[tokio::test]
async fn puts_templates_locations_and_contacts_in_the_shape_of_the_api() {
    let (server, client) = api(vec![sent(), sent(), sent()]).await;
    let messages = client.messages();
    let template =
        Template::new("1", "order_paid", "fr").variables(["Awa", "1024"]).header_text("Akwa").button(1, "A-1");
    messages.send(template).await.unwrap();
    messages.send(Location::new("1", 4.05, 9.7).name("Akwa")).await.unwrap();
    let card = ContactCard { fullname: "Awa Ndiaye".into(), phone: "237690000009".into(), ..Default::default() };
    messages.send(Contact::new("1", card)).await.unwrap();

    let bodies = bodies(&server).await;
    assert_eq!(
        bodies[0],
        json!({ "instance": "SHOP", "receiver": "1", "template": "order_paid", "language": "fr", "variables": ["Awa", "1024"], "header": { "text": "Akwa" }, "buttons": [{ "index": 1, "value": "A-1" }] })
    );
    assert_eq!(bodies[1]["location"], json!({ "latitude": 4.05, "longitude": 9.7, "name": "Akwa" }));
    assert_eq!(bodies[2]["name"], "Awa Ndiaye");
}

#[tokio::test]
async fn a_refusal_is_an_error_with_its_status() {
    let proxy = ResponseTemplate::new(502).set_body_string("<html>Bad gateway");
    let (_server, client) = api(vec![refusal(402, "Your message credit is too low"), proxy]).await;
    let error = client.messages().send(Text::new("1", "Hello")).await.unwrap_err();
    assert_eq!((error.status(), error.to_string().as_str()), (Some(402), "Your message credit is too low"));
    assert_eq!(client.account().await.unwrap_err().to_string(), "Communiktor answered 502.");
}

#[tokio::test]
async fn a_send_without_an_answer_is_not_repeated() {
    let (server, client) = api(vec![sent().set_delay(Duration::from_secs(5))]).await;
    let http = reqwest::Client::builder().timeout(Duration::from_millis(100)).build().unwrap();
    let error = client.with_http(http).messages().send(Text::new("1", "Hello")).await.unwrap_err();
    assert!(matches!(error, Error::NoAnswer(_)) && error.is_uncertain(), "{error:?}");
    assert_eq!(bodies(&server).await.len(), 1);

    let nobody = client.with_base_url("http://127.0.0.1:1");
    let error = nobody.account().await.unwrap_err();
    assert!(matches!(error, Error::Unreachable(_)) && !error.is_uncertain(), "{error:?}");
    let refused = |status| Error::Refused { status, message: String::new() }.is_uncertain();
    assert_eq!([402, 408, 503, 504].map(refused), [false, true, false, true]);
}

#[tokio::test]
async fn hands_over_a_file_and_gives_its_link() {
    let storage = MockServer::start().await;
    let prepared = |address: &str| {
        answer(json!({
            "url": "https://files.test/a.pdf", "expiresAt": "2026-12-30T10:00:00Z",
            "upload": { "method": "PUT", "url": format!("{address}/put?signature=secret") },
        }))
    };
    let answers = vec![prepared(&storage.uri()), prepared(&storage.uri()), prepared("http://127.0.0.1:1")];
    let (server, client) = api(answers).await;
    Mock::given(any()).respond_with(ResponseTemplate::new(200)).up_to_n_times(1).mount(&storage).await;
    Mock::given(any()).respond_with(ResponseTemplate::new(403)).with_priority(9).mount(&storage).await;

    let file = client.files().upload("été.pdf", "%PDF é").await.unwrap();
    assert_eq!((file.url.as_str(), file.expires_at.timestamp()), ("https://files.test/a.pdf", 1798624800));
    assert_eq!(bodies(&server).await[0], json!({ "instance": "SHOP", "filename": "été.pdf", "size": 7 }));
    let put = &storage.received_requests().await.unwrap()[0];
    assert_eq!((put.method.as_str(), put.url.query()), ("PUT", Some("signature=secret")));
    assert_eq!((put.body.as_slice(), &put.headers["Content-Length"]), ("%PDF é".as_bytes(), &"7".parse().unwrap()));
    assert_eq!(put.headers["Content-Type"], "application/octet-stream");
    assert!(!put.headers.contains_key("X-API-KEY"));

    let refused = client.files().upload("a.pdf", b"abc").await.unwrap_err();
    assert_eq!((refused.status(), refused.is_uncertain()), (Some(403), false));
    let lost = client.files().upload("a.pdf", b"abc").await.unwrap_err();
    assert_eq!((lost.status(), lost.is_uncertain()), (None, false));
    assert!(!format!("{lost:?}").contains("secret"), "{lost:?}");
}

#[tokio::test]
async fn tells_whether_a_number_is_on_whatsapp() {
    let unknown = refusal(400, "The phone number is not registered on WhatsApp.");
    let (_server, client) =
        api(vec![answer(Value::Null), unknown, refusal(400, "The instance is not connected")]).await;
    let contacts = client.contacts();
    assert!(contacts.check("237690000000").await.unwrap());
    assert!(!contacts.check("237690000400").await.unwrap());
    assert_eq!(contacts.check("1").await.unwrap_err().status(), Some(400));
}

#[tokio::test]
async fn codes_leave_from_the_number_of_communiktor_unless_one_is_named() {
    let code = json!({ "otp": "o", "receiver": "237690000000", "expiresAt": "2026-12-22T10:00:00.000Z", "maxAttempts": 5, "sender": "shared", "message": "m-1", "cost": null });
    let wrong = json!({ "otp": "o", "verified": false, "status": "pending", "attemptsLeft": 4 });
    let (server, client) = api(vec![answer(code), answer(wrong)]).await;
    let request = OtpRequest { receiver: "237690000000".into(), length: Some(6), ..Default::default() };
    let code = client.otp().send(request).await.unwrap();
    assert_eq!(bodies(&server).await[0], json!({ "receiver": "237690000000", "length": 6 }));
    let result = client.otp().verify(&code.id, "000000").await.unwrap();
    assert_eq!((result.verified, result.attempts_left), (false, 4));
}

#[tokio::test]
async fn reads_a_payment_link_and_the_received_messages() {
    let link = json!({ "link": "l-1", "code": "AB", "url": "https://pay.test/AB", "status": "open", "amount": 15000, "currency": "XAF", "description": "2 chargers", "receiver": null, "expiresAt": "2026-12-29T10:00:00.000Z", "sent": false, "message": null, "reason": null });
    let page = json!({ "messages": [{ "id": "a", "type": "text", "text": "Bonjour", "mime": null, "sender": "237690000009", "name": null, "timestamp": "2026-12-22T09:00:00.000Z", "reply_to": null, "media": null, "location": null, "contact": null }], "next_cursor": "c-1" });
    let (server, client) = api(vec![answer(link), answer(page)]).await;
    let request =
        PaymentLinkRequest { amount: 15000, description: "2 chargers".into(), send: Some(false), ..Default::default() };
    assert_eq!(client.payment_links().create(request).await.unwrap().id, "l-1");
    assert_eq!(
        bodies(&server).await[0],
        json!({ "instance": "SHOP", "amount": 15000, "description": "2 chargers", "send": false })
    );

    let since = chrono::DateTime::from_timestamp(1796083200, 0);
    let query = IncomingQuery { phone: Some("237690000009".into()), since, limit: Some(20), ..Default::default() };
    let page = client.messages().incoming(query).await.unwrap();
    assert_eq!((page.messages[0].text.as_str(), page.next_cursor.as_deref()), ("Bonjour", Some("c-1")));
    let asked = server.received_requests().await.unwrap()[1].url.query().unwrap().to_owned();
    assert_eq!(asked, "instance=SHOP&limit=20&phone=237690000009&since=2026-12-01T00%3A00%3A00Z");
}

#[tokio::test]
async fn the_key_is_not_written_in_the_logs() {
    let client = Communiktor::new("secret-key").with_base_url("http://127.0.0.1:1");
    let unreached = client.account().await.unwrap_err();
    assert!(!format!("{client:?} {:?} {unreached:?} {unreached}", client.messages()).contains("secret-key"));
    // reqwest refuses it before anything leaves.
    let refused = Communiktor::new("secret-key\r\nX-Other: 1").account().await.unwrap_err();
    assert!(matches!(refused, Error::Unreachable(_)) && !format!("{refused:?}").contains("secret-key"), "{refused:?}");
}

#[tokio::test]
async fn a_key_goes_in_a_header_for_all_that_is_sent() {
    let code = answer(
        json!({ "otp": "o-1", "receiver": "1", "expiresAt": "2027-01-05T09:00:00Z", "maxAttempts": 5, "sender": "shared", "message": "m-1", "cost": null }),
    );
    let (server, client) = api(vec![sent(), code, answer(json!(null)), sent()]).await;
    let once = client.with_idempotency_key("order 1024");
    once.messages().send(Text::new("1", "Hello")).await.unwrap();
    once.otp().send(OtpRequest { receiver: "1".into(), ..Default::default() }).await.unwrap();
    once.request::<Value>(reqwest::Method::POST, "/payment-links", &json!({})).await.unwrap();
    client.messages().send(Text::new("1", "Hello")).await.unwrap();

    let requests = server.received_requests().await.unwrap();
    let keys: Vec<_> = requests.iter().map(|request| request.headers.get("Idempotency-Key")).collect();
    let key = Some("order 1024");
    assert_eq!(keys.iter().map(|key| key.map(|k| k.to_str().unwrap())).collect::<Vec<_>>(), [key, key, key, None]);
    assert_eq!(bodies(&server).await[0], json!({ "instance": "SHOP", "receiver": "1", "text": "Hello" }));
}

#[tokio::test]
async fn a_key_that_cannot_be_sent_is_refused_before_calling() {
    let (server, client) = api(vec![]).await;
    for key in ["", "commandé", "a\r\nX-Other: 1", "a\n", &"a".repeat(256)] {
        let error = client.with_idempotency_key(key).messages().send(Text::new("1", "Hello")).await.unwrap_err();
        assert!(matches!(error, Error::InvalidIdempotencyKey) && !error.is_uncertain(), "{key}: {error:?}");
    }
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn the_first_request_with_a_key_can_still_be_running() {
    let (_server, client) = api(vec![refusal(409, "Still running")]).await;
    let error = client.with_idempotency_key("a").messages().send(Text::new("1", "Hello")).await.unwrap_err();
    assert!(error.status() == Some(409) && error.is_uncertain());
}
