# I025 — Bounded model source transfer (#73)

## 1. Purpose

Allow ordinary CBPF model files to run without the operating system command-line length limit.

## 2. Change and requirements

Send model source through standard input before interpreter startup. The four-byte unsigned big-endian length is followed by exactly that number of UTF-8 bytes. The interpreter receives the validated source in its own argument list. The operating system command line does not carry the source.

| Limit | Value |
| --- | ---: |
| Model source | 128 KiB |
| Combined encoded fixture | 1 MiB |
| Callback frame | 4,096 bytes |
| Callback count | 8 |

Reject invalid lengths, malformed UTF-8 and NUL. Start output readers before the input writer. The supervisor applies the existing timeout to the initial transfer; terminate and reap the direct child if transfer fails or stalls. Keep the existing callback protocol. The CPython reference fixture retains its original 4,096-byte limit.

## 3. Acceptance criteria

- Verify valid framing and malformed, truncated and oversized input.
- Verify timeout and recovery when the child does not read input.
- Run a model exceeding 32 KiB using the actual pinned CBPF source and compare its callback with the reference.
- Qualify real CAD geometry on both platforms, preserving previous documents and source files.

## 4. Status and verification history

Integrated through I026, which uses the same executable in its internal model mode. The former companion worker is no longer distributed. This change does not add model import support, broader CAD operations or a security sandbox. See [I026-01](../reports/I026-01.md) and [original I025 document](https://github.com/brainboxemb/tool.rs.cbpf.remote/blob/365353a6c3fe1b4fff57bd0b5fcf26c908b321c3/docs/dhf/changes/0025-worker-source-frame.md).
