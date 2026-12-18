kind: Tests: the h2 parity probe logs each reconnect retry, and a test shows the retry cannot hide a server that is not listening
---
`reconnect` (added in #115) now prints each failed try, and `reconnect_still_fails_when_nothing_is_listening` binds and closes a port and asserts that all five tries fail and the probe panics. Test only, no library change.
