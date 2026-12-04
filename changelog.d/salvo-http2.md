kind: salvo HTTP/2 restored on salvo_core 1.2
---
With `salvo_core` 1.2 or newer, the salvo adapter's HTTP/2 (TLS and cleartext) needs `salvo_core/http2-cleartext`; the `http2` feature now enables
it; before this version a fresh resolve with `salvo` and `http2` lost HTTP/2; workaround for older versions: `cargo update -p salvo_core --precise
1.0.1`. The `salvo` feature now needs `salvo_core` 1.2.2 or newer. Cleartext HTTP/2 is still refused unless `h2c(true)`.
