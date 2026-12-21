kind: client resolver hook (additive)
---
`httpant-client`: `ClientBuilder::resolver(impl Resolve)` and the `Resolve` trait (a host name in, addresses out) for tests and custom DNS. The private-address guard still wraps it: what a resolver returns is filtered like the system's answer (private addresses dropped, an answer that is only private is the `PrivateAddress` error), and the address a connection reaches is still checked, so the hook cannot be used to get past `refuse_private_addresses`. A resolver is asked for names only, never for an IP address written in the URL. No new dependency.
