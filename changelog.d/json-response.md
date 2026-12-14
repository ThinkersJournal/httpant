kind: `Json(value)` as a response
---
A handler can now return `Json(value)` for any `serde::Serialize` value: `200` with `application/json`, or `(status, Json(value))` for another status. A value that cannot be written as JSON answers `500`, and a status or headers given around it are not applied to that `500`. Additive. Tested in core and, for `201`, on every adapter. The README and guide, which said there was no JSON response type, use it.
