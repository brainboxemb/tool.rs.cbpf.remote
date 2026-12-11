# I067 — SolidCraft discovery diagnostics (#195)

## Goal

Make a failed automatic Connect actionable without exposing the authentication token. The maintainer's Windows screenshot reports the same error for every discovery failure.

## Change

The documented control directories and current.port format agree in SolidCraft v0.57.0 and v0.61.0. Distinguish missing data directory, missing/unreadable discovery file, invalid port and absent/unreadable/non-file token path. Include the attempted path and safe OS error kind. Keep the existing worker responsible for reading the token and authenticating the selected loopback port. Do not scan ports, choose another running desktop, read token contents for logging, or silently change endpoint selection.

The Windows MSIX package can redirect LocalAppData into Packages/<package>/LocalCache/Local/SolidCraft/control. Mention the documented override SOLIDCRAFT_CONTROL_DIR and manual connection in the missing-file guidance; do not assume the maintainer uses MSIX or automatically select a package directory. The actual Windows installation must be checked to determine the reported failure's cause.

## Verification

Use temporary directories to test each failure class, successful nondefault port discovery and invalid UTF-8/oversized discovery data without echoing file contents. Retain the actual desktop discovery and manual connection tests on Linux and Windows.

## Status

Candidate diagnostic correction; no claim that the original Windows connection failure is reproduced or fixed.
