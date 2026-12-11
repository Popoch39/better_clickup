# Sign in with ClickUp OAuth through a loopback redirect

_ADR 0004 moved the exchange to a Gateway; [ADR 0006](0006-call-clickup-directly-and-refresh-by-polling.md) brought it back to the app. The credential is now kept in the system keyring across launches._

Users sign in through ClickUp OAuth: the app opens the ClickUp authorization page in the browser, listens on `http://127.0.0.1:8919/callback` for the redirect, checks the `state` it sent, and exchanges the code for an Access Token sent as `Authorization: Bearer …`. ClickUp OAuth has no PKCE and requires the client secret for the exchange, so the OAuth App's client id and client secret are read from `CLICKUP_CLIENT_ID` and `CLICKUP_CLIENT_SECRET`; in a native app the secret cannot really be kept secret. The port is fixed because the OAuth App registers its redirect URL. A custom URI scheme was rejected because it needs registering with the desktop on every platform; an embedded web view was rejected because gpui has none. Pasting a Personal API Token (sent as the raw `Authorization` value) stays available beside it, and is the only way when no OAuth App is configured.

## Consequences

- The Access Token is kept in memory only, as the Personal API Token is: every launch signs in again through the browser. Keeping it across launches needs a decision on where it is stored.
- When another program holds port 8919, signing in fails until it is freed.
- Dropping the task of `RuntimeBridge::load` now cancels the work on the runtime, so that cancelling a sign-in frees the port.
