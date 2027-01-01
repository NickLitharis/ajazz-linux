# AJAZZ AK820 PRO Native Linux App Plan

## Objective

Build a native Linux replacement for the AJAZZ AK820 PRO desktop app by recovering and validating its device protocol. Reimplement behavior, not the Windows executable, runtime libraries, or proprietary artwork.

The first milestone is **detecting the actual keyboard on Linux and completing an understood, non-mutating device-information or configuration query**. A graphical interface comes after the device communication works.

## Implementation language and performance direction

Use **Rust** for the protocol implementation, shared keyboard module, CLI, and GUI application logic.

- Compile to native machine code, without a VM or garbage collector.
- Keep packet encoding, response validation, configuration state, and feature logic in safe Rust.
- Confine necessary unsafe code and foreign-library calls to narrowly scoped, reviewed dependencies. Rust does not make an underlying C library or an incorrect device command automatically safe.
- Choose a native GUI toolkit with Rust support after the device interaction and screen-editor requirements are understood. Avoid an embedded-browser application shell.
- Measure release-build startup, idle memory, and CPU use during representative operations before claiming performance targets. Avoid background polling when the verified protocol provides a suitable alternative.

## Starting point

- Target model: AJAZZ AK820 PRO; hardware revision is still unknown.
- Existing app: Beta 1.0.0.5. Its main executable is approximately 1.80 MB; the extracted application contains 143 files totaling approximately 34.13 MB.
- Initial inspection recovered application device IDs, 81 key/LED mappings, feature declarations, and one sender using a 65-byte HID buffer. A fresh offline extraction of the supplied installer matches the existing 143-file application tree.
- The connected keyboard is `0c45:880d` with a vendor-defined `0xFF67` collection; the connected receiver is `0c45:fefa`. Neither matches the installer’s `8009`/`800a`/`fdfd` declarations.
- An MIT-licensed Rust AK820 Pro project exists, but documents `8009`/`800a`/`fdfd` and excludes `0xFF67` wired firmware. It targets a different firmware family.
- MIT-licensed `wsclx/ak820pro-modder` documents a family whose HID interfaces match the attached keyboard, and reports that AJAZZ's official web driver lists `880D`. See [FINDINGS.md](FINDINGS.md). The supplied Windows app is probably the wrong reference for this keyboard.
- REA CLI/MCP 7.2.0, Ghidra 12.2, and JDK 25 are configured. Decompilation of the actual HID sender has passed.
- Reading the whole configuration and writing lighting work on the keyboard. Brightness was changed and restored on 2027-01-01. No other region has been written.

Read [FINDINGS.md](FINDINGS.md) for source paths, hashes, addresses, configuration, and evidence limitations. Use [the current-format smoke evidence](evidence/rea-7.2-ghidra-smoke.json) for REA 7.2. The older evidence bundles remain useful as JSON references but cannot be imported into REA 7.2; recreate observations needed for current evidence composition.

## Operating rules

- Work from the hashed app artifacts and save current-format REA evidence for new conclusions.
- Classify each conclusion as observed, inferred, or unknown. Static code, UI labels, captured traffic, and hardware tests are different kinds of evidence.
- Inspect descriptors before sending requests. A state query may itself require transmitting a HID report; classify it by its verified effect, not by transfer direction.
- Use understood commands only. Keep firmware flashing, bootloader operations, factory reset, and speculative packet replay outside this process.
- Back up readable configuration before reversible write tests. Restore changed settings and verify the result; do not assume recovery is possible.
- Limit captures to relevant configuration traffic. Exclude unrelated keystrokes, serial numbers where unnecessary, and private macro content from shared fixtures.
- Track every candidate feature. Record evidence gaps explicitly rather than advertising unimplemented or unverified behavior as supported.

## Phase 1 — Establish the exact device and a trustworthy baseline

1. Record the label/model revision, connection modes, and firmware version if it is available without an unknown device transaction.
2. Inspect Linux USB and HID descriptors without claiming interfaces or sending feature reports. Match the application's declared IDs to the connected device; identify the configuration collection, report descriptors, report sizes, and current permissions.
3. Check existing Linux projects for this exact model, VID/PID, and protocol. Record license and protocol/descriptor coverage. Treat the MIT-licensed `deddroid/ak820-rs` as a reference only until the live `0c45:880d` / `0xFF67` identity mismatch is resolved.
4. Verify that the examined executable corresponds to the downloaded installer, rather than relying solely on the existing extraction. Preserve both artifact identities and record any differences.
5. Establish whether an official Windows environment is available if hardware captures become necessary. Keep an alternate input method available before USB pass-through or exclusive interface access.

**Gate:** target identity, observed interfaces, input provenance, and capture options are recorded. Enumeration works without changing keyboard settings. Unavailable revision/firmware fields remain explicitly unknown.

## Phase 2 — Recover the transport and one safe query

Use REA/Ghidra on the main executable before expanding into unrelated UI code.

1. Inspect device selection and HID capability handling around the loader at `0x450af0`.
2. Trace callers of the sender at `0x451440` and receive-side wrapper at `0x4514e0`. Follow the supplied buffer back to the functions that construct the 64-byte vendor payload.
3. Establish framing: report-ID treatment, opcode/subcommand fields, lengths, addressing, byte order, integrity fields if present, sequencing, and connection-specific routing. Record only what the evidence establishes.
4. Trace response handling: expected report size, response correlation, status fields, completion, timing, and failure behavior. Confirm the meaning of the observed receive control code rather than copying the Windows call into a Linux implementation.
5. Identify a non-mutating version, status, or configuration query. Check the command-building and response-parsing paths together; a plausible opcode or function name is insufficient.
6. Record a command ledger in `FINDINGS.md`: purpose, payload layout, response layout, connection mode, side effects, source locations, evidence IDs, and validation status.

**Gate:** at least one query has a documented request/response contract and evidence for its non-mutating effect. If static evidence cannot establish that contract, use Phase 3 before attempting it on Linux.

## Phase 3 — Corroborate protocol behavior where evidence is missing

This phase is conditional per command, not a requirement to capture every UI action before any implementation.

1. Prefer the official app on Windows for baseline hardware captures. Treat the existing Wine setup and its modifications as separate observations, not the reference implementation.
2. Capture initial detection and readback, then change one setting at a time. Record the exact UI action, old/new value, connection mode, traffic, and resulting device behavior.
3. Compare captures with the recovered builders and parsers. Isolate variable fields, transfer order, acknowledgement behavior, timing, and persistence.
4. Preserve minimal, sanitized request/response fixtures tied to the exact device/app versions.
5. If Windows or a suitable capture path is unavailable, continue evidence-supported static work. Keep affected commands unresolved and make no speculative device transactions.

**Gate:** each command advanced to hardware implementation has a justified contract. Disagreements between code and capture are resolved or retained as blockers for that command.

## Phase 4 — Prove read-only communication from Linux

1. Implement the permanent backend and CLI in Rust. Select the HID access library based on the verified transport, report operations, and Linux packaging requirements; review any unsafe/foreign-code surface before adopting it.
2. Build a small command-line program to list supported devices and show why an interface was selected or rejected.
3. Open only the identified configuration collection and implement the single verified query. Bound waits and validate responses before decoding fields.
4. Add narrowly scoped device permissions for the matching device/collection where needed. Keep the application unprivileged; do not use a root GUI or broad access to all HID devices.
5. Exercise the query, missing permissions, no matching device, unexpected responses, timeout, disconnection during a request, and reconnection. Do not retry commands automatically unless their semantics justify it.

**Gate / first milestone:** repeated queries return verified device information or configuration; error cases terminate predictably; reconnect works; no configuration has been changed. Document exactly which model/revision and connection mode passed.

## Phase 5 — Recover and implement feature behavior incrementally

Start with wired mode. Treat the receiver as a separate validation target, not as proof that identical packets will work wirelessly.

| Order | Feature group | Questions to settle before claiming support |
| --- | --- | --- |
| 1 | Device information and configuration readback | What can be read, how responses correlate, and which state belongs to hardware versus the app |
| 2 | Lighting effects, brightness, speed, and per-key/custom lighting | Mode values, color encoding, LED indices, valid ranges, update granularity, and persistence |
| 3 | Key remapping and Fn layer | Key-index mapping, action encoding, restricted keys, modifiers, and layer semantics |
| 4 | Macros and profiles | Event encoding, delays, repeats, storage limits, profile selection, and import/export formats |
| 5 | Sleep and key-response settings | Actual units, supported values, connection-specific behavior, and persistence |
| 6 | Real-time and music-reactive lighting | Host-generated versus onboard behavior, update rate, Linux audio/input integration, and stopping/reconnecting safely |
| 7 | TFT screen | Clock synchronization, image/frame encoding, transfer chunking, acknowledgements, frame delays, animation limits, and boot-animation behavior |
| 8 | Host-assisted actions | Whether shortcuts, launching programs/websites, and sending text depend on a resident Windows process, and what equivalent Linux behavior requires |

For each feature:

1. Recover its builders, response handling, limits, and readback/persistence behavior.
2. Add deterministic encoding/decoding tests from real, sanitized examples, including malformed/truncated responses, boundary values, and relevant failure/order cases.
3. Back up the affected readable state. Make one small reversible change, verify the device result, and restore the old state.
4. Test restart/reconnect persistence only where the feature claims it. Separate host-only state from onboard state.
5. Repeat for 2.4 GHz where supported. The app declares wireless screen controls disabled and Bluetooth configuration unsupported; do not advertise either without contrary evidence.
6. Update the capability ledger with the tested revision, mode, evidence, and limitations.

**Gate:** each supported feature has a verified protocol contract, passing scoped tests, actual-device validation, and accurate capability reporting. User priority may reorder the table without weakening these gates or silently dropping remaining features.

## Phase 6 — Consolidate the shared backend and build the native UI

- Expose a small keyboard module interface for device discovery, typed state reads, supported changes, and capability reporting. Hide packet layouts, transfer ordering, and response handling inside its implementation.
- Have the CLI and GUI use the same module. Keep encoding/decoding independently testable and introduce internal seams only where behavior actually varies, such as hardware transport versus recorded-exchange tests.
- Separate model declarations and connection-specific behavior from generic HID transport without building a speculative multi-vendor plugin system.
- Choose a native Linux toolkit with Rust support after backend requirements are demonstrated. Keep the GUI application logic in Rust and implement the supported settings and editors without a Wine or Chromium wrapper.
- Keep long transfers off the UI thread, show progress and errors accurately, and offer cancellation only where the protocol makes it safe.
- Distinguish pending edits, acknowledged settings, host-side data, and confirmed onboard persistence. Never report success merely because a write was submitted.

**Gate:** every supported feature is reachable through the native UI and tested through the shared module; disconnects, permissions, unsupported capabilities, and transfer failures are visible and recoverable.

## Phase 7 — Package and validate the complete application

1. Package the application, native dependencies, desktop integration, and narrowly scoped permission rules. Document any session requirements for host-assisted features.
2. Validate installation and launch as a normal user on the selected Linux target, without the proprietary Windows app running.
3. Run focused regressions across supported connection modes, revisions available for testing, reconnect, configuration import/export, persistence, and interrupted operations.
4. Keep unsupported hardware revisions or connection-specific features explicit. Distinguish a proven device restriction from a remaining evidence gap.
5. Document installation, permissions, supported capabilities, configuration backup/restore, and known limitations in user terms.

**Gate:** the packaged native application works end to end for the declared support matrix. Any remaining feature or platform gaps require an explicit scope decision before calling the replacement complete.

## Immediate next action

The Rust tool has `list`, `info`, `backup`, `restore`, `effects`, `light`, `brightness`, `keys`, `actions` and `key`. The original configuration is saved in `backups/` (not tracked by Git, because macros can contain passwords); screen images are not included. Restoring lighting and the base key layer is proven on the keyboard; restoring other regions is tested only against a fake keyboard. The user confirmed the lighting controls on the keyboard. The user confirmed remapping Home to x on the keyboard, and `restore` put it back. Fn-layer writes, combinations, media and mouse actions are untested on the keyboard. Macros come next. Get the user's approval before the first write to any new region. Physical unplug/reconnect still needs testing to pass the Phase 4 gate.

## Inputs that still require user knowledge or a later decision

- Hardware revision if it is not exposed by readable descriptors or the existing materials.
- Availability of Windows and the keyboard for controlled captures/tests.
- Feature priorities; the default order is the Phase 5 table.
- Packaging targets and desktop preferences, to be settled before UI/distribution work rather than blocking protocol recovery.
