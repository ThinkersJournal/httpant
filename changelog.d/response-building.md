kind: header tuples, `From` conversions for `Body`, a clearer `Handler` error
---
- New: a handler may return `(StatusCode, HeaderMap, T)` or `(StatusCode, [(HeaderName, HeaderValue); N], T)`. A header given there replaces the one of the same name that `T` sets; a repeated name is sent each time.
- New: `Body: From<String>`, `From<&'static str>`, `From<Vec<u8>>`, `From<Bytes>`.
- A type that is not a handler is now reported with what a handler must look like, the return type included.
