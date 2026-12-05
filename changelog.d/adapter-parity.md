kind: poem: a failing response body is cut off; README shows routes, bodies and limits
---
- Fix: in `httpant-server` 0.5.19 to 0.9.4 with the `poem` feature (HTTP/1.x), a response body stream that returned an error was ended as a
  complete-looking truncated response; it now drops the connection. Cause: poem 3.1.12
  awaits a failed connection once more, and the last chunk is written then. Conformance case 26 now has a body source that reports an error;
  it failed on poem only before the fix. With `panic = "abort"` the body is left unfinished instead.
- README: a compiled example of a path parameter, a request body and a body limit.
- `HANDOFF.md`, a working note, is no longer tracked.
