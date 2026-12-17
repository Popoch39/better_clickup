# Refresh by polling ClickUp

_ADR 0004 replaced this cycle with pushed changes; [ADR 0006](0006-call-clickup-directly-and-refresh-by-polling.md) made it the only Refresh again._

The app sees a Remote change by asking ClickUp again on a timer: every 5 seconds it asks for the Tasks of the open List updated since the last cycle (`date_updated_gt`, one request) and, when a Task is open in the drawer, for the page of its 25 newest Comments. Every 60 seconds, and when the window regains focus, it loads the whole board again (and, on focus, the newest Comments of the open Task), because a deleted Task, an archived Task or a Task moved to another List never shows in the delta, and neither does an older Comment edited or deleted. The Refresh stops while the window has no focus. ClickUp API v2 has no WebSocket or SSE for clients; its only push mechanism is webhooks, which ClickUp sends to a URL it can reach. Webhooks were rejected because a desktop app would need a relay server to host, secure and pay for, and a webhook registered per Workspace. Loading the whole board every cycle was rejected because a token is limited to 100 requests per minute up to the Business plan, which a List of a few hundred Tasks would exhaust.

## Consequences

- A Remote change shows within about 5 seconds; a deletion, an archiving or a move out of the List within about 60 seconds.
- With the drawer open the Refresh costs about 24 requests per minute, plus the full loads, out of 100.
- A Remote change wins over a local gesture: a drag is cancelled when the dragged Task changed Status or left the List. The answer of a cycle requested before a local move settled is ignored for that Task, so that the Task does not bounce back to the Status it left.
- A failed cycle is silent: the board stays as it is and the "Updated … ago" of the header ages into a warning. After a 429 the Refresh waits for the reset time.
- The Spaces, Folders and Lists of the sidebar are refreshed only when the window regains focus.
