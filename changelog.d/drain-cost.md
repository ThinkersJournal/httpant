kind: the unread-body drain no longer wraps a request that cannot carry a body (partly recovers the actix-web ratio)
---
Since 0.7.10 (#71) every request passed through `drain::wrap`, which cost actix-web about 0.10 of its HTTPAnt/bare ratio (A/B: eca11ae with
the wrap removed 0.79, eca11ae 0.695, bc8826c 0.795). The drain is now a service of its own: a request with no `Content-Length` (or 0) and no
`Transfer-Encoding` goes straight to the inner service, with no clone, no extra future and no shared body. Requests that can carry a body are
drained exactly as before (caps, timeout, `Connection: close` unchanged). This partly recovers the ratio (actix-web constant route, 8 passes:
bc8826c 0.78, main 0.645, this change 0.685); it does not close the gap, and no cause is claimed for the rest.
