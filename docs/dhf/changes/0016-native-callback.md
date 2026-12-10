# I016a — Prove the native CBPF callback (#42)

## 1. Purpose

Observe the real native request produced by CBPF before forwarding it to a real CAD desktop.

## 2. Change and requirements

Use the actual CBPF EmbeddedConnector and a synthetic Rust command handler. Do not reproduce the CBPF geometry translation.

The historical protocol exchanges one UTF-8 JSON object per line. Requests contain a strictly increasing ID, command and parameters; responses carry the matching ID and result. A final result is valid only after clean child exit and EOF.

The experiment allows eight callbacks, 4,096 bytes per frame, 36,864 bytes of total stdout framing, and 4,096 bytes each of stderr and source. Reject malformed or refused requests without retrying. Stop and reap the direct child on timeout; the synchronous native handler must respect its supplied deadline.

CAD transport and document ownership remain outside this crate. This is a trusted fixture, not a sandbox.

## 3. Acceptance criteria

- Mock tests verify framing, identities, error handling, quotas, timeout and recovery.
- The actual S125 absolute_box produces the exact upstream solid.box request and accepts the matching reference response.
- Refusal produces no successful Design, and the next valid run succeeds.
- Run the source task on both operating systems. Record load, execution and callback timings.

## 4. Status and verification history

Callback proof only; actual geometry is qualified separately in I016b. See [I016-01](../reports/I016-01.md). The historical fixture transport does not prescribe a separate product executable.

[Original change document and detailed verification history](https://github.com/brainboxemb/tool.rs.cbpf.remote/blob/416bd4112a59110ec0bb2188862a0e57a2ab1abf/docs/dhf/changes/0016-native-callback.md).
