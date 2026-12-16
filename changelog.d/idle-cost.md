kind: the request-body read timeout no longer wraps a request that cannot carry a body
---
`idle::wrap` (the body read timeout) was a per-request layer on every request, with a clone and an extra future. It is now a service of its own:
an HTTP/1 request with no `Content-Length` (or 0) and no `Transfer-Encoding` goes straight to the inner service; HTTP/2 and later are never judged
from their headers, and every request that can carry a body is timed exactly as before. Same change as the drain in 0.10.3. The ratio effect is
measured in the PR (actix-web constant route), not claimed here.
