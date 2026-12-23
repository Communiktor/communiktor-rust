# Changelog

## 1.1.0

- `with_idempotency_key` gives a client for one request: for 24 hours, the same request with the same key is done once. A message can be sent again after a lost answer without leaving twice. It works with `request` too.
- An error 409 (the first request with this key is still running) is uncertain, like a lost answer.

## 1.0.0

First version.
