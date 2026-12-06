kind: SECURITY.md: no write timeout, no HTTP/2 frame-rate limit
---
`SECURITY.md` now states that HTTPAnt sets no write timeout and no HTTP/2 frame-rate limit, and advises a proxy or limits in front of untrusted clients. Documentation only; no code changed. Verified by reading the rendered line against the `Slow readers` entry it replaces.
