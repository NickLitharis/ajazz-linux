# AJAZZ AK820 PRO: Initial Static Inspection

## Scope and status

Inspected the existing extracted application through the installed REA MCP server, with plain-file resource inspection and string extraction as supplementary evidence. No vendor application was launched, no keyboard device was opened, and no device configuration or firmware was changed.

This establishes application declarations and selected native transport code paths, not a complete protocol or verified hardware behavior. There is no Linux implementation yet.

## Inputs

- Target model supplied by the user: **AJAZZ AK820 PRO**.
- Download: `/home/user/ajazz-ak820pro/download/AJAZZ_AK820_Pro_V1.0.0.5.zip`.
- ZIP SHA-256: `98da8b9c801d413c1e84c4e08a2186922c1c297b9a173148123903b3867b8cf5`.
- Examined application root: `/home/user/ajazz-ak820pro/unpacked/app/app`.
- Examined executable: `DeviceDriver.exe`, 1,802,752 bytes.
- Executable SHA-256: `14b6919b59b86f6bd1465e544032b41ca4f12ca35e36bd81d3ab33aca14a605a`.
- Packaged `config.xml` declares software version **Beta 1.0.0.5**.

The supplied ZIP was independently re-extracted offline with `innoextract` 1.9 after the extractor's checksum test passed. All **143 regular files** in the existing application root match the fresh extraction by exact case-sensitive relative path, byte size, and SHA-256; there are zero mismatches or one-sided paths. Symlinks and directory metadata were excluded. The extracted nested installer is `AJAZZ_AK820 Pro_三模_0.85英寸彩屏_RGB_V1.0.0.5.exe` (SHA-256 `98439ddb0b38fc1b4ee63553618ce5f2df2614be36146a7f3d8735df63753b08`). This verifies the existing extraction against the supplied ZIP, not the publisher's authenticity. See [the comparison manifest](evidence/phase1-installer-file-comparison-20270101.json) and [current-format REA evidence](evidence/phase1-installer-rea-20270101.json). The installer inventory did not recurse into the Inno payload; `innoextract` performed that separate offline extraction. The setup-data version is 6.1.0 Unicode, newer than the extractor's advertised 6.0.5 maximum; its checksum test passed. The installer contains two `DeviceDriver.exe` entries with the same reported SHA-1; the extraction tool overwrote the first by default, so this check does not independently compare the duplicate entry bytes.

## Evidence index

The initial REA 6.9 records are preserved in [evidence/rea-static-inspection.json](evidence/rea-static-inspection.json). The bundle includes native disassembly and is approximately 50 MB. These legacy record IDs document the initial findings, but REA 7.2 cannot import this older bundle format. The files remain readable as JSON; recreate needed observations with the current release rather than re-exporting old identities. Directory identity covers examined metadata and read ranges, not every file's complete contents.

Current-format native smoke evidence is in [evidence/rea-7.2-ghidra-smoke.json](evidence/rea-7.2-ghidra-smoke.json).
Current-format Phase 1 installer inventory/extraction evidence is in [evidence/phase1-installer-rea-20270101.json](evidence/phase1-installer-rea-20270101.json). The full extracted-file comparison is in [evidence/phase1-installer-file-comparison-20270101.json](evidence/phase1-installer-file-comparison-20270101.json). Initial static transport/caller analysis is preserved in [evidence/phase2-native-transport-trace-20270101.json](evidence/phase2-native-transport-trace-20270101.json).

| Label | Operation | REA evidence ID |
| --- | --- | --- |
| APP | Application directory inspection | `ev_5f95769ac77ca747a365c774ca42a6672e57c606b76d663cf1d69915f28f2d08` |
| IMPORTS | Executable PE imports | `ev_21c814ad16da945c027432a8db3b1f16a315fb7af1fad1ef0cbb5600c7b69ddf` |
| UI-IMPORTS | `mui.dll` PE imports | `ev_933367c389a72fa9a541f0fb52eaf1ef09a4232d8e2823a07e65f822ed4b9a48` |
| UI-EXPORTS | `mui.dll` native exports | `ev_cbf137fe7b48f3e6c181cc31f184427d983b7950b9bf8c62c65d75d282df1c83` |
| ASM | Executable disassembly through REA's portable objdump integration | `ev_a8df147eb895074ec8b8ba7d26be2c85ca2b695a01eec0d83e17f9ea2fc3d3c7` |
| SECTIONS | Executable section addresses and file offsets | `ev_b79c1a06073a7e339951b5f709ed35707caf0fef95dc982be4ca9dfcafd13412` |
| CALLERS | Direct callers of `0x451440` | `ev_304b66c84bc3237f4aa0744d5ac31fc802acfd8579e2d2dd76ec83eb0c3226cc` |
| XPORT | Ghidra analyses of transport-adjacent routines and UI dispatch at `0x44eed0`, `0x44f0c0`, `0x44f3a0`, `0x427e10`, `0x4329e0`, `0x42aee0`, `0x4342f0`, and `0x4333e0` | See the current-format Phase 2 bundle; individual records identify each address. |

Supplementary resource evidence, read directly from the application root rather than produced as REA records:

| Resource | SHA-256 |
| --- | --- |
| `config.xml` | `025e16c70edfb1eed0c5401a464ea711273586a1b9a909d68764a512f1a88e9c` |
| `layouts/rgb-keyboard.xml` | `55bb5e48628a7434b7b0b9529d650a0553def3bf54cb419c9d83aab6effd6752` |
| `language/1033.lan` | `e4b117ddae7e346347df6e4ff01d1705a22bc24602c17887b962975cadc0153d` |

## Observed application structure

- `DeviceDriver.exe` is a native 32-bit x86 Windows PE executable. Its GUI imports include C++ `MUI` classes from `mui.dll`; this is not an Electron/JavaScript extraction. Evidence: IMPORTS, UI-EXPORTS, SECTIONS.
- APP examined 155 directory entries and probed five files. It reported no candidates for its recognized runtime families; this does not establish an exact compiler or complete framework identification.
- IMPORTS contains 26 import descriptors and 681 imported functions, with complete import-table coverage and no reported issues. These declarations do not establish runtime reachability of every function.
- Keyboard definitions and feature flags are provided separately as XML. English UI labels are UTF-16 little-endian text, not an opaque binary resource.
- The English caption says `M87 keyboard`, and some lighting labels reuse numeric IDs. Treat this as shared application vocabulary, not reliable model identification or proof that every listed feature is implemented for this device.

## Declared device identities

Source: packaged `config.xml`. These are application matching rules, not observations of a connected keyboard.

| Connection declaration | VID:PID | Windows interface marker | Product label |
| --- | --- | --- | --- |
| USB | `0c45:8009` | `MI_00` | `AK820` |
| USB | `0c45:800a` | `MI_00` | `AK820` |
| 2.4 GHz Type-A receiver | `0c45:fdfd` | `MI_03` | `2.4G Dongle` |

The English UI explicitly says keyboard settings are unsupported in Bluetooth mode and directs users to USB or 2.4 GHz. The live Linux USB/HID enumeration is recorded below. The app-declared IDs do not match the currently attached keyboard or receiver.

## Observed Linux USB/HID baseline

Read-only observations from Linux sysfs and cached HID report descriptors; no hidraw device was opened and no feature report was sent.

- Attached keyboard reports USB `0c45:880d`, product string `AK820`, manufacturer string `hfdic`, `bcdDevice=0120`, and full-speed USB (12 Mb/s). Its printed/observed product string does not establish an AK820 PRO hardware revision or protocol compatibility. No hardware revision or firmware version was available from these observations.
- Keyboard interfaces `1-3:1.0`–`1-3:1.4` are HID: boot keyboard, boot mouse, and three vendor-defined interfaces. Their matching hidraw nodes are `hidraw8`–`hidraw12`.
- The three vendor collections expose different cached report descriptors: interface 2 (usage page `0xFF67`) has 64-byte feature and input reports plus a **4104-byte** output report (descriptor bytes `96 08 10`, a two-byte count of `0x1008`); interface 3 (`0xFF68`) has 64-byte input and output reports; interface 4 (`0xFF70`) has 64-byte input and output reports. These descriptor declarations identify candidate collections and report sizes; they do not identify command semantics.
- Attached 2.4 GHz receiver reports `0c45:fefa`, product string `2.4G Dongle`, `bcdDevice=0124`, and full speed. It exposes five HID interfaces; interfaces 2–4 are vendor-defined. Their hidraw nodes are `hidraw2`–`hidraw4`. The receiver's first vendor-defined interface has a 3-byte vendor input report; the other two vendor-defined interfaces each declare 64-byte input and output reports.
- The AJAZZ hidraw nodes are `root:root` mode `0660` with an ACL granting the logged-in user read/write (checked on `hidraw10`). The ACL comes from the already installed `/etc/udev/rules.d/70-ajazz-ak820pro.rules`, which matches `880d` and `fefa`. No further permission setup is needed for development on this machine.
- Neither live VID:PID matches the installer declarations (`0c45:8009`, `0c45:800a`, or receiver `0c45:fdfd`). Do not select or send a command to a collection based only on the similar product strings. First resolve whether this is an alternate hardware/firmware revision, a different device, or an app support gap.

## Existing Linux support and compatibility

An exact-model Linux implementation exists: [deddroid/ak820-rs](https://github.com/deddroid/ak820-rs), a Rust CLI/GUI. Its README lists AK820 Pro USB `0c45:8009` / `0c45:800a` and receiver `0c45:fdfd`, with lighting, key remapping, macros, clock, and screen support. Its [protocol source](https://github.com/deddroid/ak820-rs/blob/main/src/protocol.rs) identifies wired configuration usage page `0xFF13`, screen-data page `0xFF68`, and receiver page `0xFF60`; the README explicitly excludes firmware exposing `0xFF67` instead of `0xFF13`. The repository has an MIT license ([LICENSE](https://github.com/deddroid/ak820-rs/blob/main/LICENSE)), so its code is license-compatible for reuse subject to preserving the license notice.

This is not currently a drop-in driver for the attached hardware: the keyboard is `0c45:880d`, and its interface 2 descriptor uses vendor page `0xFF67`; neither is among the project's listed supported PIDs/protocol pages. The receiver PID is `0c45:fefa` (not `fdfd`) and its configuration collection uses `0xFF60`. Do not opt into an unknown-PID fallback or issue protocol commands on the strength of the model name. The existing project is valuable as an independently implemented reference for supported `8009`/`800a`/`fdfd` revisions, but the currently attached revision needs separate compatibility evidence.

[TaxMachine/ajazz-keyboard-software-linux](https://github.com/TaxMachine/ajazz-keyboard-software-linux) documents a C++ implementation for VID/PID `0c45:8009` and describes USB capture-based protocol work. Its root `LICENSE` path was not present when checked; do not copy code unless its applicable license is established.

### Closest match: wsclx/ak820pro-modder, family A

[wsclx/ak820pro-modder](https://github.com/wsclx/ak820pro-modder) (MIT, Rust, macOS-first; read at commit `55a2ca250e7f7918e09eee506d54ef0d84fc66ff`) describes two incompatible AK820 Pro firmware families, distinguished by HID interfaces rather than PID:

| | Family A | Family B | Attached keyboard |
| --- | --- | --- | --- |
| Control | `0xFF68`, 64-byte output reports | `0xFF13`, feature reports | `0xFF68`, 64-byte input/output |
| Display | `0xFF67`, 4104-byte output report | `0xFF68`, 4096-byte output report | `0xFF67`, 4104-byte output report |
| Framing | `AA <cmd>` request, `55 <cmd>` response | `04 <cmd>` | Not tested |

- Observed: the attached keyboard's descriptors match family A and have no `0xFF13` collection.
- Inferred: it therefore speaks the `AA`/`55` protocol. That project has not tested PID `880d`; its supported-PID list omits it.
- That project's board scan reports that AJAZZ's official web driver (`ajazz.driveall.cn`) lists `880D` as `AK820` and `FEFA` as `2.4G Dongle`. Confirmed by our own inspection on 2027-01-01; see [PROTOCOL.md](PROTOCOL.md).
- Its `PROTOCOL.md` names both `0xFF68` and `0xFF67` as the control page in different places; its code uses `0xFF68` for control.
- The `04 f5`, `04 20`, and `04 02` buffers traced in the supplied Windows app resemble family B framing. That app is therefore probably the wrong reference for this keyboard.
- The local Wine copy's `config.xml` was edited to add `880D`/`FEFA`. Adding IDs does not change the protocol the app sends; avoid applying settings through it.

## Declared layout and capabilities

Source: `layouts/rgb-keyboard.xml`; these are declarations, not hardware-tested limits.

- 81 key entries, with 81 distinct, non-contiguous key indices. Each entry supplies a key code, key index, light index, geometry, and Fn-layer restriction. Do not substitute list position for the device index.
- Fn-layer editing is disabled for Esc, Backspace, Home, backslash, left Windows, and Fn in this layout.
- The wired menu enables macros, lighting modes, user lighting, custom lighting, music mode, and screen controls. The wireless menu explicitly disables screen controls while enabling macros, lighting modes, user lighting, and music mode.
- Fn-layer, sleep-time, and key-response-time controls are declared.
- Screen declaration: 128 by 128 pixels, a 256-byte GIF header setting, maximum 140 frames, and GIF count setting 1. Frame encoding and transfer format remain unknown.
- Lighting declaration: default mode 11, brightness 5, speed 3; maximum brightness and speed both 5.
- `cmd_delaytime` is declared as 35. Its unit and exact use were not traced.
- The layout's firmware version, file, and URL fields are empty. No firmware analysis or flashing was performed.

## Observed native transport paths

Addresses below are disassembly virtual addresses for the executable hash above. Names such as "sender" are descriptive analyst labels, not recovered source symbols.

### Dynamic HID loading

ASM at `0x450af0` loads the string `hid.dll` through `LoadLibraryA`, then resolves HID function names through `GetProcAddress`.

- `HidD_SetFeature` is resolved at `0x450b6e` and its pointer stored at `0x5950a0`.
- `HidD_GetFeature` is resolved at `0x450b84` and its pointer stored at `0x59509c`. Its resolution alone does not establish a call on an active path.
- Other embedded names include `HidD_GetAttributes`, `HidD_GetPreparsedData`, `HidP_GetCaps`, product/manufacturer/serial string accessors, and `HidD_FreePreparsedData`.

Function-name attribution combines IMPORTS and ASM with shell-extracted ASCII strings and SECTIONS. For example, `HidD_SetFeature` is at file offset `0x16e73c`, mapped to `0x56ff3c` by the `.rdata` section. The absence of `hid.dll` in the static import table does not mean HID is unused.

### Feature-report sender

ASM at `0x451440` contains a wrapper that:

1. Passes a length of `0x41` (65 bytes), the buffer in EDX, and a handle from the object in ECX to the resolved `HidD_SetFeature` pointer at `0x451458`.
2. Returns 65 on success or -1 on failure along its observed branches.

A caller sequence at `0x44ef3f` through `0x44ef76` zero-fills a 65-byte buffer, copies 64 bytes of supplied data beginning at buffer offset 1, and invokes that sender. The zero-fill call at `0x54dbe0` is an import thunk for `memset`, as confirmed by IMPORTS.

**Inference:** this path uses a leading zero HID report-ID byte followed by a 64-byte vendor payload. This is a static finding for an identified path, not proof that every command or connection mode uses that format. It is not sufficient justification to send arbitrary payloads.

### Receive-side wrapper

Ghidra pseudocode confirms that `0x4514e0` passes the same buffer as both input and output to `DeviceIoControl`, with the same caller-supplied length and control code `0x000b0192`, then waits with `GetOverlappedResult`. A failed overlapped operation calls `0x450a70`; the wrapper itself does not return the received byte count to its caller. A caller at `0x44efbc` invokes it after sending and compares buffer offset 4 against 1.

The meaning of the control code, response fields, timeout behavior, and whether that byte represents success still require confirmation. `0x44f3a0` has a send-then-receive path that may read a sequence of 64-byte buffers, with a bounded loop in the observed pseudocode; `0x42aee0` calls that path with an argument of 3 or 9 and subsequently consumes bytes from the supplied buffer. These facts do not establish that the transaction is read-only. Do not treat the Windows wrapper as an already verified Linux read operation.

### First caller-chain trace (static; not hardware validated)

Ghidra 12.2 analysis found three direct callers of the sender at `0x451440`: `0x44eed0`, `0x44f0c0`, and `0x44f3a0`. The first two send a zero-prefixed 65-byte HID buffer containing 64 copied bytes; `0x44f3a0` also calls the receive-side wrapper. These are generic transport routines, not command definitions. Ghidra reports complete direct references for the inspected functions, but indirect or computed callers remain unknown.

Two higher-level callers, `0x427e10` and `0x4329e0`, construct a 64-byte control buffer beginning with little-endian `0x2004`, use MUI key-item collections to supply subsequent data blocks (length `0xc0` or `0x200`, depending on a field), then construct `0x0204` and invoke the transport wrapper. Another routine at `0x42aee0` prepares a buffer beginning `04 f5`, invokes the transport path, reads key-item state, then sends a `0x0204` buffer. These call patterns are recorded as observations only: command meanings, side effects, response contract, and applicability to the attached `0xFF67` keyboard are not established. They are not permission to replay packets.

A `KeyboardDlg` method at `0x4342f0` dispatches on an object field and routes observed values 3, 6, and 7 to `0x42aee0`, `0x427e10`, and `0x4333e0`, respectively. Ghidra found no direct callers for that method; a reference at `0x56d560` is a table containing its pointer, and constructors at `0x415960` and `0x4164d0` install that table. The UI meaning of those numeric dispatch values is not recovered. `0x4333e0` updates `MUI::KeyboardCtrl` key-color state and can call `0x4329e0`; this links another key-color update path to the transport wrapper, but does not establish a device read or write contract.

A literal search of Ghidra's provider-reported strings for `version` found OS, SQLite, and application metadata strings, not a clearly identified device-version query label. The string inventory is not proof that no such command exists.

The call, xref, instruction, and string-search evidence is preserved in [the Phase 2 bundle](evidence/phase2-native-transport-trace-20270101.json). No vendor UI was launched and no device report was sent.

## Remaining questions

| Question | Status / next evidence |
| --- | --- |
| Correct app build and input identity? | All 143 regular files match the supplied ZIP's fresh offline Inno extraction. The two duplicate executable entries have the same reported SHA-1, but their entry bytes were not independently compared. Publisher authenticity remains unverified. |
| Correct Linux device and HID collection? | Current keyboard and receiver descriptors and permissions are recorded above. Their VID:PID values do not match this installer. Hardware revision, firmware, and applicability of these app declarations remain unknown. |
| Existing Linux support? | Rust implementation `deddroid/ak820-rs` is MIT-licensed and supports listed PIDs `8009`/`800a`/`fdfd` with expected wired usage page `FF13`. Attached keyboard is PID `880d` with usage page `FF67`; receiver is PID `fefa`. Compatibility is not established; no device commands sent. |
| Capture environment? | A saved Windows 11 Pro VMware VM exists on the host. It is shut down in the saved config and has USB controller support, but its present bootability, vendor-app installation, and physical-device pass-through have not been tested. The existing Wine prefix is also present; Wine output would be secondary evidence, not the official Windows baseline. |
| Transport framing? | The static call graph exposes generic 64-byte payload transport and candidate higher-level control/data flows; exact command meanings, response contract, and connection-specific behavior remain open. |
| Read-only version/configuration command? | Opcode and response interpretation not recovered. Trace packet-building callers before any device transaction. |
| Remapping, macros, lighting, and profiles? | UI/layout declarations recovered; command fields, bounds, storage, and persistence remain open. |
| Screen transfer? | Declared dimensions and settings recovered; encoding, chunking, ordering, and acknowledgements remain open. |
| Runtime and hardware behavior? | No live app traffic or device configuration requests captured. Hardware compatibility remains unverified. |

## Initial tooling constraint

The initial inspection used REA 6.9.0. No deep native analysis provider was configured at that point. Portable metadata inspection and objdump disassembly worked without one.

REA retained the complete disassembly when its inline response exceeded the transport budget. The complete result was exported instead of rerunning analysis or increasing limits. ASM reports exit code 0, complete output, no truncation, and unchanged executable bytes.

## Initial Ghidra configuration and smoke test (REA 6.9.0)

The existing Ghidra 12.1.4 release and Temurin JDK 21.0.12.1 were subsequently configured and verified through REA MCP. No software was downloaded or upgraded. The system Java installation is runtime-only; REA instead uses the existing full JDK shown below.

The initial setup used the persistent OMP registration at `/home/user/.omp/agent/mcp.json`, backed up to `/home/user/.omp/agent/mcp.json.rea.backup`. At that stage, the registration launched `/home/user/.local/bin/node /home/user/.npm-global/bin/rea mcp` with the following environment. The current settings after the upgrade are documented below.

| Environment variable | Value |
| --- | --- |
| `GHIDRA_INSTALL_DIR` | `/home/user/ghidra/ghidra_12.1.4_PUBLIC` |
| `JAVA_HOME` | `/home/user/jdk/jdk-21.0.12.1+1` |
| `REA_GHIDRA_CHECKPOINT_DIR` | `/mnt/Storage/rea/ghidra-checkpoints` |

Unrelated MCP configuration was verified unchanged against the backup. The checkpoint root has owner-only permissions (0700). The live REA server was reconnected with these settings.

Verification used the actual AJAZZ executable and explicitly selected the Ghidra provider. `procedure_pseudo_code` successfully decompiled the HID sender at `0x451440`; its pseudocode contains the resolved-function-pointer call with length `0x41`. Recovered types and signatures are decompiler inferences, not original source.

- Smoke-test evidence: [evidence/rea-ghidra-smoke.json](evidence/rea-ghidra-smoke.json).
- Evidence ID: `ev_385b93e0cb56afd50e129ec3ab753569f2ec247845c2acff8cca35f79d02fe7f`.
- Target SHA-256 matches the executable identified above.
- REA reported Ghidra 12.1.4 selected and Program checkpoint mode enabled.
- Initial completed analysis was checkpointed, and the engine was closed normally. The checkpoint contains `current.json` and a packed `.gzf` Program. Restoration in a later process has not yet been tested.
- No vendor application or keyboard commands were executed.

## Current tooling after the REA upgrade

- CLI and live MCP server: **REA 7.2.0**, matching the published npm release checked during the upgrade.
- Workflow skill: version 64. Live MCP catalog: 288 tools.
- Ghidra: **12.2**, installed side-by-side at `/mnt/Storage/rea/engines/ghidra_12.2_PUBLIC`.
- Java: existing full **Temurin JDK 25.0.5** at `/home/user/jdk/jdk-25.0.5+8`.
- Checkpoint root remains `/mnt/Storage/rea/ghidra-checkpoints`. New analysis uses a separate version/profile-bound checkpoint; the old Program remains present.
- The REA registration now sets `GHIDRA_INSTALL_DIR` and `JAVA_HOME` to these newer paths. Its pre-upgrade backup is `/home/user/.omp/agent/mcp.json.pre-rea-7.2.0.backup`. Other MCP registrations are unchanged.

REA 7.2 requires Ghidra 12.2 or newer, and Ghidra 12.2 requires JDK 25. The old Ghidra 12.1.4 and JDK 21 installations were retained, not replaced. No system Java alternative was changed.

The [official Ghidra 12.2 release](https://github.com/NationalSecurityAgency/ghidra/releases/tag/Ghidra_12.2_build) was downloaded and its ZIP verified against publisher SHA-256 `2c2cd776db3c1f6a097ba418922378ac3649cadd5e844a6f5f088ae628a7be67` before extraction. The downloaded ZIP was removed after installation; the extracted release remains.

Verification under the new stack:

- Live `binary_session` reports REA 7.2.0 with aligned package/server identity.
- `rea doctor --client omp --provider ghidra --skill` passes.
- The actual AJAZZ HID sender at `0x451440` was successfully decompiled with Ghidra 12.2; its pseudocode retains the call with report length `0x41`.
- Native evidence ID: `ev_260446906155d0d032e8a69648d2fd555e8b32e6c478af529dfd51acadba7a2b`, saved in [evidence/rea-7.2-ghidra-smoke.json](evidence/rea-7.2-ghidra-smoke.json).
- The Ghidra Program was checkpointed and the engine closed normally. No vendor application or keyboard commands were executed.

Compatibility notes:

- The two older bundles, `rea-static-inspection.json` and `rea-ghidra-smoke.json`, predate Evidence format revision 2. REA 7.2 explicitly rejects their import. They are retained as legacy references, not current importable checkpoints.
- The current `open_binary` MCP schema permits only automatic provider selection, despite its description mentioning explicit providers. Automatic selection chose Ghidra, the sole available native provider; the selected provider was verified. The schema discrepancy was reported.
- Restarting the MCP connection was necessary to replace the old in-memory runtime after the package update.

## Next step

The web driver confirms the `880D` entry, `AA`/`55` framing, and the `GET_DEVICE_INFO` request; [PROTOCOL.md](PROTOCOL.md) is now the protocol reference. Ghidra work on the supplied Windows app is paused. Next: build the Rust query tool and, after the user approves, send that one request.
