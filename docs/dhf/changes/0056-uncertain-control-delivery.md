# I056 — Preserve uncertain delivery on backend-running control replies

## Purpose

A matched SolidCraft timeout response can explicitly report that the request is still running. The caller must not interpret that as a definitive refusal: a delayed CAD mutation may still take effect.

## Change and requirements

SolidCraft v0.57.0 control server constructs `{"ok":false,"running":true,"error":...}` when waiting for a dispatched request expires. The request remains pending or tracked as an orphan. Disconnect is not a general cancellation guarantee. Inspect the running flag after matching the reply ID and before handling definitive refusal. Return the existing PossiblySent state with a fixed, non-secret timeout diagnostic. Preserve the existing close-on-failure and no-automatic-retry behavior. Ordinary refusal (including busy rejection of a new request) remains distinct. This is a transport classification correction, not a cancellation mechanism or authority grant.

## Acceptance criteria

- Matching running replies on initial and authenticated requests produce PossiblySent and a timeout error.
- No server-supplied diagnostic content is exposed by this path; the socket is closed and the command is never resent.
- Definitive refusal and busy rejection continue to produce Refused, and an unrelated reply ID remains uncertain.
- Existing transport, application and CAD verification remain unchanged; qualify both platforms before integration.

## Status

Implementation proposed in issue #163. No production Assistant capability.
