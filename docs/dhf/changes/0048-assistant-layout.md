# I048 — Compact Assistant setup (#145)

## Goal

Restore the compact Assistant layout from the previous Remote. The maintainer's Windows screenshot shows setup information occupying the panel and Connect hidden below the internal scroll area.

## Scope

Use the previous Remote's assistant_setup.rs and conversation-first layout (change 0130) as reference. Keep one selected agent and the explicit connection action in the fixed area. Group unavailable adapters and executable/working-directory details in collapsed sections. Retain custom profiles, installation hints, discovery and the local OS permissions warning. Do not start an agent automatically. Keep chat, source review, permission handling and execution unchanged.

## Verification

- Supported detected agents and custom profiles remain selectable; unavailable adapters are not launchable.
- Refresh retains the selected detected identity when still supported, otherwise selects an available candidate without launching it.
- Connect is outside the scrolling setup area; available in a narrow dock and native window.
- Existing real GUI Assistant and CAD fixtures pass on Linux and Windows.
- Inspect actual screenshots of the disconnected and connected states before claiming visual acceptance. Manual real-provider acceptance remains separate.

No new dependencies, build infrastructure, execution grants or sandbox changes.
