kind: Tests: the h2-over-TLS parity probe no longer fails when an adapter cancels the handler on a reset stream
---
The "cut request body" row waited for the handler to report what it saw. An adapter that drops the handler when the client resets the stream (salvo, on a loaded runner) never reports, so the row read "never finished" and the parity matrix failed. The echo handler now records its own drop, and a dropped handler counts as the same answer as one handed the body error. A handler that neither ends nor is dropped is still "never finished". Test only, no library change.
