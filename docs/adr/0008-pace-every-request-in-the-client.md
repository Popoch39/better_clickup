# Pace every request in the client

Every request to ClickUp waits, in the `clickup` client, for room in a sliding minute shared by all the requests of the credential: 90 a minute at most, a few short of the 100 ClickUp allows a token up to the Business plan, and 60 for work done in the background (the walk of the Task index and the loads of the content of the Spaces, ADR 0005), so that what the user looks at always keeps 30. A 429 holds every request until the reset time ClickUp tells, or a minute. Before this, each part of the app paced itself without seeing the others: the background kept to 40 a minute and the Refresh (ADR 0003) to its cycle, but the reads of the Attachments of the cards, one request per card as it comes on screen, and the boards of a Folder were only held to a few at a time, so opening a board or two on top of the Refresh and the walk ran past the limit within a minute. Pacing each caller apart was rejected because the limit is per credential, not per caller: only the client sees every request.

## Consequences

- A burst, such as the Covers of a long board, no longer fails with a 429: the requests over the ceiling wait a few seconds for room.
- The background budget of the Session (40 a minute) still spreads the walk over the minute; the client caps it further when the foreground is busy.
- A board opened again within 5 minutes takes the Attachments another board of the launch read, without reading them again, and the Refresh reads the Attachments of a Task again only when its time of last change (`date_updated`) moved, not every time the overlapping reads bring it back.
