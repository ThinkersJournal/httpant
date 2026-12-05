kind: poem: a failing response body is cut off; README shows routes, bodies and limits
---
- Fix: in every `httpant-server` release from 0.5.19 up to this one (published: 0.5.19, 0.5.21, 0.5.22, 0.7.1, 0.7.5, 0.7.10, 0.9.0, 0.9.2, 0.9.3, 0.9.4, 0.9.5) with the `poem` feature (HTTP/1.x), a response body stream that returned an error was ended as a
  complete-looking truncated response; it now drops the connection. Cause: poem 3.1.12
  awaits a failed connection once more, and the last chunk is written then. Conformance case 26 now has a body source that reports an error;
  it failed on poem only before the fix. Upstream: https://github.com/poem-web/poem/issues/1260. With `panic = "abort"` the body is left unfinished instead.
- The CHANGELOG entries of those eleven releases now carry a sentence saying so.
- README: a compiled example of a path parameter, a request body and a body limit.
- `HANDOFF.md`, a working note, is no longer tracked.
