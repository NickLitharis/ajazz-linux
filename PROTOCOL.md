# AK820 Pro protocol (`0c45:880d`)

Source: static reading of AJAZZ's official web driver, `layout-classic-BmdWR_Ua.js`
(SHA-256 `b30a2995594f1a50f959cb9d4cc2d4d093992aef487be622aa15c08fc5bac5ed`).
Hashes for all 83 saved scripts: [manifest](evidence/web-driver-manifest-20270101.json).
The scripts are vendor code and are kept outside this repository.

**Tested on the keyboard over USB (2027-01-01):** every read in this document except the default base layer (`1F`). Two full passes returned identical data. The lighting write (`23`) also works: the user saw brightness, colors, effects, off, and waves moving right (0) and left (1). The base-layer key write (`22`) works: the user typed with a remapped key, and the original table was restored. The Fn-layer write (`26`) works: Fn+J changed the volume, and J alone, Fn+Up and Fn+Down kept their functions. The settings write (`21`) works: key delay and sleep time were changed and put back, each confirmed by reading. The per-key color write (`24`) is stored as sent, including the LED IDs and the final `00 00 AA 55`; the user saw the right color on all 81 keys, Fn included. The macro write (`25`) works: keys ran macros once, three times, and repeating until pressed again, with the right text and pauses. Mouse buttons in macros work too. Tap and hold, toggle, and all four pair modes work as described. All other write details are from the driver's code only.

## Device match

- The driver selects a configuration by `VID-PID-product name`. Ours resolves to `3141-34829-AK820`.
- That entry enables key remapping, lighting, macros, advanced keys (`SOCD`, `MT`, `TGL`, `CB`), screen, and settings. Screen: 128x128. Brightness and speed: 1-6. Fn-layer editing is disabled for F1-F12.
- The receiver, `0c45:fefa` / `2.4G Dongle`, has many entries. The one with our keyboard's image (`AK820_0d.png`) has no screen page.
- The control interface is the one exposing usage page `FF68`, `FF80`, `FF60`, `FF00`, `FF01`, or `FF1B`: `FF68` on our keyboard, `FF60` on the receiver. `FF67` is opened separately.
- The receiver takes the same requests as the cable. Tested with the cable unplugged: all reads, and the settings (`21`), key (`22`), lighting (`23`) and macro (`25`) writes, several times each without an error. Per-key colors, the Fn layer and the clock are untested there.

Select hidraw nodes by usage page. Node numbers change between boots.

## Frames

Output reports with report ID 0 and 64 data bytes. On Linux hidraw, write 65 bytes: `00`, then the frame.

| Byte | Request | Response |
| --- | --- | --- |
| 0 | `AA` | `55` |
| 1 | command | same command |
| 2 | payload length in this frame | length or type |
| 3-4 | address, little-endian | address, little-endian |
| 5 | option, normally 0 | |
| 6 | 1 on the last frame, otherwise 0 | |
| 7 | option, normally 0 | |
| 8-63 | payload | payload |

Longer transfers use 56-byte chunks, each answered before the next is sent. The driver waits 500 ms and resends up to three times. By default it matches responses on the command byte only, not the address.

## First query: `GET_DEVICE_INFO` (`0x10`)

```text
AA 10 30 00 00 00 01 00, then 56 zero bytes
```

Evidence that it only reads:

- It carries no payload, and the driver only parses the response.
- It is the first command the driver sends when loading a keyboard. No start command precedes it.
- The driver also uses it to identify devices it does not recognise.

This is strong static evidence, not proof of firmware behavior.

Response payload, offsets from frame byte 8:

| Offset | Field | Offset | Field |
| --- | --- | --- | --- |
| 0 | ROM size | 20-21 | axis info |
| 2-3 | macro space | 22-23 | max screen frames |
| 4-5 | VID | 24-25 | max GIF frames |
| 6-7 | PID | 26-27 | max LED frames |
| 8-9 | firmware version, hex digits: `0x0107` = 1.07 | 28 | screen direction; `FF` = no screen |
| 10-11 | sensor | 29 | RT precision |
| 12-13 | manufacturer | 30 | frame version |
| 14-15 | product | 31 | lighting version |
| 16 | work mode | 32 | firmware status |
| 17 | battery level | 33 | max profile |
| 18 | charge status | 35 | screen color byte order |
| 19 | current profile | 36-37 | external version; `FFFF` = none |
| | | 38 | material count |

The [real reply](tests/fixtures/device-info-880d.hex) from our keyboard, over USB:

- VID `0C45`, PID `8006`. The PID is internal and differs from the USB ID `880D`; the driver never uses it. Validate the VID only.
- Firmware `0x0120` = 1.20, equal to the USB `bcdDevice`.
- Macro space 3072, max screen frames 132 (the older Windows app declares 140), lighting version 1, screen direction 0.
- Battery 0 and charge status 2. The driver hides a zero battery level and treats only status 1 as charging, so the battery appears not to be reported over USB. The meaning of status 2 is unknown.
- Header byte 5 was `06`, and the last two bytes were `AA 55`. Their meaning is unknown.

## Other commands

| Purpose | Read | Write |
| --- | --- | --- |
| Settings (sleep, key delay, and so on) | `11` | `21` |
| Keys | `12` | `22` |
| Lighting effect | `13` | `23` |
| Per-key colors | `14` | `24` |
| Macros | `15` | `25` |
| Fn layer | `16` | `26` |
| Default Fn layer / default keys | `1C` / `1F` | |
| Screen animation | | `50` |

Lighting payload, 16 bytes: effect, R, G, B, `FF`, secondary R, G, B, color mode, brightness, speed, direction, effect type, 0, `AA`, `55`.

- Effects 1-19 are built in; names and options are in `src/lighting.rs`. Effect 0 is off. Effect 128 shows the per-key colors. The keyboard then reports it as 20; the driver treats 20, 21 and 128 alike as custom. Our tool always writes 128.
- Color mode: 0 is the single R, G, B color, 1 is rainbow. Picking a color sets it to 0.
- When color mode 1 is written, the keyboard stores white as R, G, B whatever was sent (observed with effect 11).
- Direction: 0 right, 1 left, 2 up, 3 down. Only effects 10 (up, down), 11, 12, 16 and 18 (left, right) use it. Selecting an effect resets it to 3 for effect 10 and 0 for the others. For effect 10 the keyboard stores 3 as 0 and 2 as 1, and reads back that way.

### Live lights (`32`)

The driver streams music lighting with `32` over USB. The data is position, R, G, B for each light, in the usual addressed 56-byte frames. Byte 5 of the last frame is a sound level used only by other models; ours sends 0. Tested at 30 pictures a second. The keyboard returns to its stored lighting by itself when the stream stops.

### Reading the lights (`33`, `3B`)

`33` returns the color each light has at that moment, over USB. It stores nothing. The request and the answer are 512 bytes in the usual addressed 56-byte frames: 128 entries of position, R, G, B, with zeros for the colors in the request. Tested: all ten frames take 21 ms, and the brightness setting is part of the colors: at brightness 1 to 6, white reads as 0, 37, 77, 157, 197 and 247, for static (also rainbow) and custom alike. So 1 is dark, and our tools show 1-6 as 0, 2, 4, 6, 8 and 10. Positions without a light return other values. Effects 2, 13, 14 and 15 (point-on, fire, two-birds, ripples) are dark until a key is pressed.

`3B` does the same through the receiver. Not tested yet; this comes from the driver. The request is a list of positions, two bytes each, low byte first. The answer has two bytes for each position, high byte first: five bits of red, six of green, five of blue. Byte 5 of the answer's header is the battery level.

### Clock (`34`)

Clock data, 24 bytes: `5A 01 5A`, year without the century, month, day, hour, minute, second, weekday (Sunday is 0), zeros. The driver sends it whenever a keyboard with a screen connects.

### Screen picture (`50`)

Sent on usage page `FF67` in reports of 4104 bytes. Header: `AA 50`, packet number (u16), packet count (u16), `50 06`. Then 4096 bytes of data, padded with zeros. The answer is `55 41`.

Data: a 256-byte header, then 128x128 little-endian RGB565 for each frame. Header byte 0 is the number of frames, then one duration per frame in units of 2 ms (255 at most, so our tool repeats slower frames). The driver always sets the last duration to 0 and fills the rest with `FF`. There is no command to read the picture back. Tested with 132 frames (1057 packets), which took 3 minutes; the keyboard takes about 170 ms per packet. Afterwards the screen stayed on the picture until the user pressed Fn+Delete.

### Read sizes and observed contents

| Region | Bytes | Layout and what our keyboard held |
| --- | --- | --- |
| Settings | 56 | See below |
| Keys, Fn layer | 512 each | 128 entries of 4 bytes, indexed by key position |
| Lighting | 16 | Bytes 4, 14 and 15 were originally 0. After our first write they hold the driver's constants `FF`, `AA`, `55`. Their effect is unknown; `restore` always writes the constants and ignores these bytes when comparing |
| Per-key colors | 512 | 128 entries: LED ID, R, G, B. All zero except a final `00 00 AA 55`, so no custom colors are stored |
| Macros | 400 + blocks | 100 little-endian u32 addresses; 0 = empty. All empty |

Replies repeat the request's command, length and address, which the tool checks on every frame.

Key entries, 4 bytes each (names and positions are in `src/keys.rs`):

| Action | Bytes |
| --- | --- |
| Default | `00 00 00 00` |
| Mouse button / wheel | `01 01 <button bit> 00` / `01 03 <01 or FF> 00` |
| Key | `02 00 <HID usage> 00` |
| Media | `03 <consumer usage, little-endian> 00` |
| Macro | `06 <slot> <mode> <times>`. Mode 0 runs once, 1 runs `times` times, 2 repeats until the key is pressed again |
| Combination | `07 <modifier usage> <second modifier or 0> <key usage>` |
| Tap and hold (`MT`) | `09 <held usage> <tapped usage> <hold time / 10 ms>`; 10-1000 ms, default 400 |
| Toggle (`TGL`) | `0A <usage> 00 00` |
| Pair (`SOCD`) | `0B <mode> <first usage> <second usage>`, the same on both keys. While both are held: 1 first wins, 2 second wins, 3 last pressed wins, 4 neither. Default 3. All four tested; in modes 1 and 2 the winner also takes over when it is pressed second |
| Built-in function | `0D <number, big-endian>`; function 1, on Fn+Space, is factory reset |
| Newer functions | first byte `80` or above |

- A layer is written whole, in ten frames. The driver writes zeros for keys it has not changed; our tool writes back what it read.
- The Fn key itself, and Fn with F1-F12, cannot be remapped.
- Macros (modes 0 and 1) and F14 work on the Fn layer: the user pressed Fn+J, Fn+K and Fn+L.
- The driver offers tap and hold, toggle and pairs on the base layer only. Its `CB` is the combination above.
- Our keyboard's base layer equals the standard layout, and its Fn layer equals the factory defaults (`1C`), except entry 127, which holds `00 00 AA 55` in the stored tables.
- Fn entry 25 (the 9 key) holds `FE FF D9 FF`, also in the factory defaults. Its meaning is unknown.
- The driver has no action that disables a key. `02 00 00 00` does not: the keyboard stores it but the key keeps its normal function (tested on Home). Our `none` action is `01 01 00 00`, a mouse press with no button, which does disable the key (tested on Home). It also turns off built-in Fn functions: with it on Fn+Down, the brightness no longer changed. Fn+Space (factory reset) accepts it too, but nobody has pressed it since, so whether the firmware also checks that combination elsewhere is unknown.
- Also tested on Home: media (`volume-down`), combination (`ctrl+a`), and mouse button (`mouse-right`).

Settings offsets: 1 Win-key/Alt-Tab/Alt-F4 lock bits, 2 Fn switch, 3 sleep time, 4 key delay, 5 report rate, 6 system mode, 7 screen time display, 8-9 dead zones, 11 stability, 14 auto calibration, 15 single-key wakeup, 16 push-button mode, 17 NKRO, 18-19 wireless report rate, 20 power mode, 21-22 gamepad, 23 office mode, 24 light position. Ours held sleep 5, key delay 2, report rate 6, all others 0.

- For our keyboard over USB the driver offers only key delay, levels 1-5. For any keyboard on the 2.4G receiver it also offers the sleep time: 0 is off, otherwise 1-30 minutes without typing before the lights turn off. Over USB our keyboard stored a sleep time of 1 minute, but the lights stayed on. Its effect on wireless is untested.
- All 56 bytes are written in one frame. The driver writes zero for bytes it does not know; our tool writes back what it read.

Macro block: u16 (events x 2), two zero bytes, then 4 bytes per event: u16 delay after the event in ms, code, flags. Flags are `B0` press and `30` release for a key (code is the HID usage), `90` and `10` for a mouse button (code is the button bit). Blocks start at address 400, one after another. The driver rewrites the index and all blocks on every change, and uses delays of 5 to 60000.

## Never send

- `0F`: factory reset.
- `80`-`88`: firmware update group.
- Any `04 ...` packet. That is the other firmware family's protocol. Third-party research reports that `04 72` erases the stored screen image on `FF67` boards.

## Differences from `wsclx/ak820pro-modder`

Framing, the query, and the lighting payload agree. Before reusing its code (commit `55a2ca2`):

- It does not list PID `880D` or `FEFA`.
- Its settings write (`21`) sends zero for bytes 16-24. The current driver stores NKRO, wireless report rate, power mode, and other settings there, so that code could reset them. Read all 56 bytes, change only the intended ones, and write the rest back.
- Its direction values are 0 left, 1 down, 2 up, 3 right. The driver uses the values given above.
- It documents brightness and speed as 0-5. The driver configures 1-6 for our keyboard, which currently reports brightness 6. Brightness 0 is stored and dark, like 1.
- It omits device-info offsets 32-38.
