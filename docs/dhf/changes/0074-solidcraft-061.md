# I074 — Verify the current SolidCraft desktop (#195)

## 1. Purpose

The reported Bolted Flange parameter-read failure was not reproduced with the earlier SolidCraft 0.57.0 test pin. The catalog DEV now selects SolidCraft 0.61.0. Test the current desktop separately before changing the CBPF source revision, so any behavior difference can be attributed to the desktop rather than two simultaneous upgrades.

## 2. Change and requirements

Update only the actual SolidCraft test package pin to the released 0.61.0 Linux x86_64 archive and Windows x64 portable archive. Use the SHA-256 digests published for those release assets. Keep the existing CBPF S125 source, reference fixtures, target/revision checks, authenticated direct control and ordinary/sandbox separation. No new dependency resolver or runtime. This is a compatibility candidate; changing the test pin does not install or update SolidCraft on the maintainer's machine.

If a command or response differs, retain the first failing observation and investigate the public SolidCraft command contract before adapting Remote. Do not retry an uncertain CAD write or accept a stale or wrong document revision. Reconcile the exact catalog flange verification (I070) when integrated; repeat its independent parameter and geometry checks on 0.61.0.

## 3. Acceptance criteria

- Both Standard platforms run the existing actual executable, connection, model and repeated Apply checks against the checksum-verified 0.61.0 desktop. Preserve original documents and exact source.
- Both independent Secure engine platform checks remain separate; shared transport incompatibility is reported, not masked.
- The exact catalog flange produces one closed body with nominal volume 87289.15187999241 mm³ ±0.01 and eight confirmed named parameters. Observe the same generated document and revision before and after the independent parameter read. Do not claim this final case before I070 is integrated into the candidate.
- Record actual desktop version, package digest, executable identity and failures. Manual installed Windows acceptance remains open.

## 4. Status

Compatibility test candidate, no release or promotion. CBPF upgrade is a separate follow-up.
