# Route everything through a Gateway

_Superseded by [ADR 0006](0006-call-clickup-directly-and-refresh-by-polling.md): the app calls ClickUp directly and refreshes by polling._

Every exchange between the app and ClickUp goes through the Gateway, an axum server we host: it runs the OAuth exchange and keeps the Access Token (or the Personal API Token a user pastes), gives the app a Session Token, forwards the app's requests to ClickUp on routes that mirror API v2, and sends a Change notice over SSE for each Remote change. ClickUp's only push mechanism is webhooks, which need a URL ClickUp can reach, so seeing a Remote change at once needs a server; ADR 0003 rejected it for its cost and settled for a 5-second poll. We accept that cost to show a Remote change at once and to stop spending a quarter of the 100 requests per minute on polling. A relay that only received webhooks, with the app still calling ClickUp directly, was rejected in favour of a full proxy: the client secret of the OAuth App leaves the binary (the weakness ADR 0002 records) and the app has one peer to authenticate to. A Gateway that caches Tasks was rejected because it is a synchronisation system to build; the Gateway stores Sessions, credentials and webhooks only, in SQLite on a single instance. One webhook per Workspace was rejected because a ClickUp webhook fires only for what its creator can see: each user gets their own webhook per Workspace, created when the app opens its stream and deleted once the user's last Session ends or after about 15 minutes without a stream. A Change notice names what changed without its content, so the app reads the Task again with its own Session and ClickUp applies that user's permissions.

## Consequences

- The Gateway holds ClickUp credentials that never expire, for every user: they are encrypted at rest with a key from the environment, and signing out deletes them. A Session lasts 30 days from its last use.
- When the Gateway is down the app cannot reach ClickUp at all.
- ClickUp drops a webhook delivery after five failed attempts, so push is not enough: the app loads the whole board again when the window regains focus, when the stream reconnects and every 5 minutes; while the stream is down it falls back to the cycle of ADR 0003, through the Gateway.
- The app's own changes come back as Change notices and are handled like any other; the rule of ADR 0003 on answers requested before a local move settled still prevents the bounce.
- The Session Token is kept in the system keyring, so a launch no longer signs in again through the browser.
- Without a public URL configured the Gateway registers no webhook and the app runs on the fallback cycle, which is how it is developed locally.
- Supersedes ADR 0002 on where the client secret lives and where the credential is kept (the loopback redirect stays, now fed by the Gateway with a one-time code), and ADR 0003 on the 5-second cycle as the normal way to see a Remote change.
