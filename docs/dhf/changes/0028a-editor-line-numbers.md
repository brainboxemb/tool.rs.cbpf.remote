# I028a — Source line numbers

## Purpose

Show line numbers in the existing source editor so the maintainer can locate Python errors. The reported missing-model-object error is a compiler diagnostic, not a source line number. Improve the model-run failure text under I030r (#97).

## Change

Retain the existing egui TextEdit, clipboard, tab state, text buffer and scroll area. Reserve a small gutter beside it. Draw logical source line numbers against the actual TextEdit layout rows and text origin. A wrapped continuation does not acquire another number. Empty source, blank lines and a final newline retain their line numbers. Gutter and text scroll vertically together. The theme supplies the text color. No additional dependency or editor framework.

## Acceptance

- Number the first line 1, each source newline advances the number, including blank and final empty lines. Wrapped continuation rows are not numbered twice.
- Line-number placement uses the actual editor galley; check both themes and vertical scrolling, long lines, editing, multiple tabs and clipboard.
- Source text and dirty state must be unchanged by rendering. Keep existing GUI and model checks. Linux and Windows qualification required; manual appearance review separate.

## Status

Issue #98. Implementation pending at design commit.
