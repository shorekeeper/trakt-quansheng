<h1 align="center">Trakt</h1>

<p align="center">
  <img alt="Firmware version" src="https://img.shields.io/badge/version-0.6-3676AB">
  <img alt="Application Flash" src="https://img.shields.io/badge/Flash-118_KiB-7057A3">
  <img alt="SRAM" src="https://img.shields.io/badge/SRAM-16_KiB-7057A3">
  <img alt="External Flash" src="https://img.shields.io/badge/SPI_Flash-2_MiB-7057A3">
</p>

<p align="center">
  <img alt="Radio" src="https://img.shields.io/badge/radio-UV--K5_V3-555555">
  <img alt="MCU" src="https://img.shields.io/badge/MCU-PY32F071-555555">
  <img alt="Rust no_std" src="https://img.shields.io/badge/Rust-no__std-555555?logo=rust">
  <img alt="Third-party dependencies" src="https://img.shields.io/badge/dependencies-0-555555">
</p>

Rust firmware for the Quansheng UV-K5 V3 with a PY32F071 MCU and BK4829 RF chip.

Trakt implements board-specific drivers, radio control, persistent settings, and a PowerShell development shell. The firmware has no third-party dependencies. Reference material from `armel/uv-k1-k5v3-firmware-custom` and the NR7Y CW firmware informs the register programming, wiring, and radio sequences.

<p align="center">
  <a href="https://github.com/shorekeeper/trakt-quansheng/releases">Releases</a> |
  <a href="#installation">Installation</a> |
  <a href="#building-from-source">Build from source</a> |
  <a href="#firmware-variants">Variants</a> |
  <a href="#main-controls">Controls</a> |
  <a href="#cw">CW</a> |
  <a href="#development-shell">Development shell</a>
</p>

![home](assets/home.png)

## Installation

> [!IMPORTANT]
> Trakt targets the **Quansheng UV-K5 V3 with the PY32F071 MCU**. Do not install these images on UV-K5 V1, V2, or other hardware revisions. A similar enclosure or model name does not establish hardware compatibility.

### 1. Choose an image

Trakt supports two installation layouts. The difference is where the executable channel and configuration editors are stored.

| Image | Files to flash | External editor bank | UART |
|---|---|---|---|
| `cw-local` | `trakt.bin` | Not required | No |
| `cw` | `trakt.bin` | Not required | Yes |
| `cw-spi-A` | `01-installer.bin`, then `02-trakt.bin` | A | No |
| `cw-spi-B` | `01-installer.bin`, then `02-trakt.bin` | B | No |
| Other ordinary variants | `trakt.bin` | Not required | Variant-dependent |

**For a first installation with CW, choose `cw-local`.** It contains all editors in internal Flash and requires a single firmware transfer.

Choose `cw` if you also need UART screenshots and channel exchange. Choose an SPI edition to move the five editor modules into external Flash and leave more internal Flash available for resident firmware.

The external editor installer is required only for `cw-spi-A` and `cw-spi-B`. Ordinary images still use external Flash for factory calibration and persistent settings.

### 2. Download the firmware

Open [GitHub Releases](https://github.com/shorekeeper/trakt-quansheng/releases) and select the desired release and variant.

For an ordinary edition, obtain its firmware BIN. For an SPI edition, obtain the matching installer and runtime from the same release and bank.

| File | Purpose |
|---|---|
| `trakt.bin` | Complete ordinary application image |
| `01-installer.bin` | Temporary application that installs the editor package into external SPI Flash |
| `02-trakt.bin` | Resident radio firmware that loads the installed editors |
| `editors.tkov` | Packed editor bodies and their directory, already embedded in the installer |
| `pair.json` | Build identity, bank allocation, sizes and SHA256 hashes |
| `*.elf` | Executable and symbol information for development tools |

Only the application BIN files are uploaded through the radio bootloader. Do not flash `editors.tkov`, an ELF, a JSON report, or an external Flash dump as firmware.

If a matching installer is not published, build the complete pair from source. Do not combine a locally built installer with a downloaded runtime.

### 3. Prepare the radio

- Charge the battery before flashing.
- Back up the radio's own calibration and channel configuration using tools compatible with its currently installed firmware.
- Keep a known working firmware image available for recovery.
- Disconnect passive CW paddles and other accessories.
- Use a USB-C data cable or a compatible programming interface supported by the V3 bootloader.

Factory calibration belongs to the individual radio. Never substitute another radio's calibration dump.

### 4. Flash a BIN through the stock bootloader

The following procedure applies to ordinary firmware, the SPI installer and the SPI runtime. Repeat it separately for each required image.

1. Switch the radio off.
2. Hold **PTT** and switch the radio on.
3. Release PTT after entering bootloader mode. The flashlight should illuminate and the normal radio interface should remain inactive.
4. Connect or reconnect the programming cable.
5. Open [Multi-UVTools](https://spm81.github.io/Multi-UVTools/) in a desktop browser with Web Serial support, such as Chrome or Edge.
6. Open **Flash Firmware (UV-K5 V3 & UV-K1)**. Do not use the separate original UV-K5/K6/5R flashing page.
7. Select the local firmware BIN, start flashing and choose the radio's serial port when prompted.
8. Wait for successful completion before disconnecting the cable or interrupting power.
9. Restart the radio normally without holding PTT.

If the bootloader is not detected or the flashing tool reports a hardware mismatch, stop and check the radio revision, cable and selected flashing mode.

The stock bootloader and the running Trakt application have separate communication paths. Bootloader flashing over USB-C does not require a UART-enabled Trakt image. Normal Trakt UART commands use the separate programming interface.

### 5. Single-image installation

For `cw-local`, `cw`, `full`, `standalone`, and other ordinary variants:

1. Flash the selected `trakt.bin` using the procedure above.
2. Restart normally.
3. Open **System > About** and check the firmware version and variant.
4. Check reception, frequency entry and the channel editor before configuring transmission.

No editor installer, additional resource transfer or external bank selection is required.

### 6. SPI installation

An SPI release contains two applications. The installer temporarily replaces the radio firmware in internal Flash. It runs locally on the radio and writes the embedded editor package into the selected external bank. The runtime then replaces the installer in internal Flash.

```text
01-installer.bin
        |
        v
External SPI Flash
        |
        +-- Editor directory
        +-- Channel editor
        +-- Channel browser
        +-- TX route editor
        +-- RX/TX signaling editor
        +-- Scan range editor
        |
        v
02-trakt.bin
        |
        v
Shared executable SRAM window
```

Each runtime is linked against one specific bank.

| Bank | First address | Last address | Capacity |
|---|---:|---:|---:|
| A | `0x012000` | `0x014FFF` | 12 KiB |
| B | `0x015000` | `0x017FFF` | 12 KiB |

These addresses refer to the external SPI device, not the MCU application Flash.

> [!WARNING]
> The installer requires an erased bank and does not erase occupied sectors. Erased contents alone do not establish that a region is unreserved by another firmware. Use the SPI edition only when the selected allocation is available for Trakt.

#### Stage 1: Install the editors

1. Flash `01-installer.bin`.
2. Restart normally and wait for **TRAKT INSTALL**.
3. Check the displayed build identity, bank letter and physical address.
4. Wait for **BANK ERASED**.
5. Release all keys, then hold **MENU** to confirm installation. **EXIT** cancels before programming.
6. Keep the radio powered while **INSTALLING** is displayed.
7. Wait for **VERIFIED**.

The installer requires external Flash identification `0x684015`, validated factory calibration, an acceptable battery reading and two complete erased-bank scans. It programs and verifies the body pages before publishing the directory page. Final verification compares the complete bank and checks the factory calibration CRC.

No UART connection is required during this stage after the installer has been flashed.

#### Stage 2: Install the runtime

1. Proceed only after the installer displays **VERIFIED**.
2. Switch the radio off.
3. Enter bootloader mode again.
4. Flash the matching `02-trakt.bin`.
5. Restart normally.
6. Check **System > About** for `CW OVERLAY`.
7. Open **Channels > List**, enter a populated channel's editor, open and close TX route and RX signal, then open **Scan > Range**.

These operations exercise all five external editor modules and their transitions. If an editor reports an error, record its hexadecimal code and check that the installed bank belongs to the exact runtime build.

#### Installer messages

| Message | Meaning and action |
|---|---|
| `CHECKING` | Inspecting the embedded package and external memory |
| `BANK ERASED` | Initial inspection passed; hold MENU to authorize installation |
| `INSTALLING` | Programming and readback are in progress; keep power connected |
| `VERIFIED` | Installation completed; flash the matching runtime |
| `CANCELLED` | Installation was cancelled before programming |
| `BANK OCCUPIED` | The selected bank contains data; do not install its new runtime |
| `BATTERY LIMIT` | Supply admission failed; check battery charge and condition |
| `DEVICE REFUSED` | External memory or calibration admission failed |
| `INSTALL ERROR` | Record the hexadecimal error; do not proceed to Stage 2 |

If programming is interrupted, a partially written bank may remain occupied. The installer cannot resume or erase it. Restore a self-contained firmware image if necessary.

### Updating and rolling back

**Ordinary images:** flash the replacement `trakt.bin`. No external editor installation is involved.

**SPI images:** the resident firmware and editor bodies are linked together. Changes to resident functions can invalidate previously installed editors even when the editor source itself is unchanged.

- Keep the installer, runtime and manifest from each successful paired build together.
- To install a different SPI build while preserving bank A, build or download a matching pair for an available bank B.
- To return to a previously installed SPI build, flash its original runtime if its matching external bank remains intact.
- To operate without either editor bank, flash `cw-local`.
- If both banks are occupied, use a self-contained image. The current installer has no bank replacement or reclamation operation.

Bank selection is fixed at build time. The runtime does not automatically switch to the other bank.

Firmware rollback and settings compatibility are independent. An older firmware may reject a newer saved settings format.

## Building from source

### Requirements

| Component | Requirement |
|---|---|
| Operating system | Windows |
| Shell | PowerShell 7.3 or newer |
| Compiler | Rust with Cargo and rustc |
| Target | `thumbv6m-none-eabi` |
| Linker | `rust-lld` supplied by Rust |
| Git | Optional |

The firmware uses `no_std` and has no third-party Cargo dependencies. No CMake, ARM GCC installation, external HAL or additional PowerShell modules are required.

If the Rust installation is managed through rustup, install the target once from PowerShell:

```powershell
rustup target add thumbv6m-none-eabi
```

Open PowerShell in the project root and start the Trakt shell:

```powershell
.\shell.ps1
```

Run the following commands **inside the Trakt shell**:

```text
doctor
audit
test tools
```

`doctor` checks the host toolchain and target libraries. `audit` checks source encoding and dependency policy. `test tools` runs host tests without building or flashing a radio image.

### Build an ordinary firmware

Choose the required composition explicitly:

```text
build release --variant=cw-local
```

The resulting self-contained CW firmware is:

```text
target/artifacts/cw-local/release/trakt.bin
```

Other examples:

| Trakt shell command | Output BIN |
|---|---|
| `build release` | `target/artifacts/release/trakt.bin` |
| `build release --variant=cw` | `target/artifacts/cw/release/trakt.bin` |
| `build release --variant=full-fam` | `target/artifacts/full-fam/release/trakt.bin` |
| `build release --variant=fsk` | `target/artifacts/fsk/release/trakt.bin` |
| `build release --variant=standalone` | `target/artifacts/standalone/release/trakt.bin` |
| `build release --variant=compact` | `target/artifacts/compact/release/trakt.bin` |

Use the BIN from a successful release build. The shell validates the linked memory layout, vectors, mandatory records and exported image. A failed build does not produce a newly validated firmware image.

### Build the SPI installer and runtime

The installer is generated together with its runtime. It is not a generic installer shared by different firmware builds.

For bank A:

```text
build overlay-local A
```

For bank B:

```text
build overlay-local B
```

Choose one command according to the intended physical bank. Each invocation reserves one firmware identity for the complete pair.

The build jointly links the five editors, verifies identical resident images across the placement links, extracts the executable bodies, binds their descriptors to the runtime, and compiles the corresponding installer with the package embedded.

The output for bank A is:

```text
target/artifacts/cw-spi-A/release/
    01-installer.bin
    02-trakt.bin
    02-trakt.elf
    editors.tkov
    pair.json
```

Bank B uses `target/artifacts/cw-spi-B/release/`.

Follow [SPI installation](#6-spi-installation) using the two BIN files from this directory. A separate ordinary `build release` command does not produce the matching runtime.

For a corrective rebuild without reserving another patch number:

```text
build overlay-local A --ignore-increment
```

Reusing a version number does not make independently generated binaries interchangeable. The exact paired artifacts determine compatibility.

### Build the SRAM execution test

```text
build overlay-test
```

This produces:

```text
target/artifacts/cw-sram/release/trakt.bin
```

The test composition includes CW and omits UART. Editor bodies are embedded in internal Flash and copied into the same executable SRAM window used by the SPI edition. It exercises editor loading and dispatch without programming the external editor banks.

This is a development image, not the SPI installer.

### Validate a selected composition

```text
ci --variant=cw-local
```

This runs source and dependency checks, host tests, a development target check and a validated release build under one firmware identity.

For a correction using the current identity:

```text
ci --ignore-increment --variant=cw-local
```

The ordinary CI matrix does not generate SPI installation pairs. Use `build overlay-local A` or `build overlay-local B` explicitly.

## Features

- **Radio:** FM/NFM and AM/NAM reception, two independent VFOs, sixteen named channels, simplex/offset/split TX routes, and independent RX/TX CTCSS or DCS.
- **Tuning:** direct ten-hertz keypad entry, 24 selectable increments from 10 Hz to 500 kHz, independent voice/CW steps, and drift-free 8.33 kHz carrier spacing.
- **Channel identification:** automatic PMR446, LPD433 and selected amateur VHF/UHF channel designators, independent of saved memory names.
- **Reception:** carrier squelch, Monitor, VFO/channel scanning, Dual Watch, an optional sequential Spectrum display, and an estimated S-meter.
- **Transmission:** factory PA-code profiles, battery and carrier admission, PTT release qualification, fixed attempt timeout, microphone AGC/compression, permit audio, and Roger tails.
- **CW:** carrier keying, shifted baseband reception, straight keys, Iambic A/B, passive USB-C paddles, 5-35 WPM, local practice, decoded RX/TX text, and configurable full break-in.
- **FSK link:** status packets, addressed text messages, a bounded inbox, and optional acknowledgements.
- **Audio:** eighteen local Permit profiles, twenty Roger profiles, local sound audition, configurable UI feedback, and independent CW sidetone controls.
- **Storage:** checked Save/Load, RAM reset, dirty-state tracking, selectable autosave policy, and alternating committed records.
- **External editors:** optional SPI-backed executable modules with a shared SRAM window, checked image loading and a dedicated local installer.
- **Inspection:** standalone external Flash occupancy mapping on the radio display and read-only UART dump support in `compact`.
- **Interface:** selectable Home layouts and rows, frequency/name presentation, battery and signal displays, UI feedback, and microphone-level visualization.
- **Host tools:** versioned builds, paired installer generation, ELF/BIN validation, Flash and SRAM accounting, editor placement analysis, UART screenshots, channel-bank exchange, external Flash inspection, and production-code host tests.

SlopeCast adds shifted FM transmission from an AM receive profile. VOX provides automatic voice transmission in non-CW compositions. CW compositions retain manual FM/NFM operation and omit operational VOX.

## Firmware variants

Variants select firmware composition independently of the Cargo `dev` and `release` optimization profiles.

| Variant | Tools | Spectrum | UART | SlopeCast | FSK | CW | VOX |
|---|---|---|---|---|---|---|---|
| `full` | Basic | Yes | Yes | No | No | No | Yes |
| `full-fam` | Basic | Yes | Yes | Yes | No | No | Yes |
| `radio` | Hidden | Yes | Yes | No | No | No | Yes |
| `compact` | Hidden | No | Yes | No | No | No | Yes |
| `standalone` | Hidden | No | No | No | No | No | Yes |
| `debug` | Extended | No | Yes | No | No | No | Yes |
| `fsk` | Hidden | No | Yes | No | Yes | No | Yes |
| `fsk-debug` | Extended | No | Yes | No | Yes | No | Yes |
| `cw-local` | Hidden | No | No | No | No | Yes | No |
| `cw` | Hidden | No | Yes | No | No | Yes | No |
| `cw-debug` | Basic + CW inputs | No | Yes | No | No | Yes | No |
| `cw-id` | Hidden | No | No | No | No | Yes | No |

### Special build compositions

| Composition | Build command | Editor storage |
|---|---|---|
| `cw-spi-A` | `build overlay-local A` | External SPI Flash, bank A |
| `cw-spi-B` | `build overlay-local B` | External SPI Flash, bank B |
| `cw-sram` | `build overlay-test` | Internal Flash, copied to SRAM |
| Editor installer | Generated by `build overlay-local A` or `B` | Embedded installation package |

The special compositions use dedicated build commands rather than `--variant` selections. They are not members of the ordinary CI matrix.

`cw-local` retains the CW radio functionality without the UART endpoint or its DMA, screenshot and channel-transfer buffers. The SPI editions also omit UART.

`compact` includes the read-only external Flash inspection feature in addition to its ordinary UART endpoint.

`cw-id` is an experimental identification composition. Its PTT ID implementation is separate from the FSK messaging application. It is not a standard release target.

The default CI matrix checks `cw-id`, `cw-debug` and `fsk-debug` without requiring their release images to fit. Explicit selection still requires successful linking and normal image validation.

Basic Tools contains **Stack, Power, Last fault, and UART**. Extended Tools adds input, calibration, receiver, timing, memory-layout diagnostics, and controlled recovery tests. `cw-debug` adds a dedicated CW input observation screen. `System > About` and `System > Controls` remain available in every variant.

The `debug` and `fsk-debug` variants include `debug-tools`. The `full-fam` variant includes `fam`; other named variants retain AM/NAM as receive-only profiles.

Saved preferences are preserved across variant changes, including choices for modules absent from the running image. Every variant retains RF control verification, watchdog service, stack guards, fault capture, and the TX cutoff.

## Frequencies and modulation

Receive tuning covers **50 MHz to below 630 MHz**, and **840 MHz through 1300 MHz inclusive**. The 630-840 MHz gap is excluded.

The LOW receiver path covers 50-279.99999 MHz. HIGH covers 280-629.99999 MHz and 840-1300 MHz. The two HIGH intervals have separate stepping and scan bounds despite sharing a hardware path. Sensitivity and image rejection across the extended coverage remain uncharacterized.

- **Representation:** integer hertz on a ten-hertz grid. Direct entry, stepping, channel storage and imported profiles retain the same frequency precision.
- **Voice tuning:** independent saved increments for each VFO and populated channel.
- **CW tuning:** independent saved increment for each VFO, default 100 Hz. Changing the CW step does not replace the voice increment.
- **Path recall:** each VFO retains another-path position. The Band setting recalls that position.
- **Modulation:** explicit FM, AM, or available CW selection. Voice width selects FM/NFM or AM/NAM presets.
- **TX coverage:** 136-174 MHz and 400-470 MHz, subject to route resolution, policy, calibration, and edge margins.

Manual stepping stops at the current interval boundary. Direct frequency entry can select another interval and preserves the selected modulation.

CW reception uses the baseband path described below. A general SSB operating mode is unavailable.

### Tuning steps

Select **Radio > VFO settings > Step**. The setting applies to the active modulation of the selected VFO.

| Range | Available increments |
|---|---|
| Fine | 10, 50, 100, 250, 500 Hz |
| Small | 1, 1.25, 2.5, 5, 6.25 kHz |
| Intermediate | 8.33, 9, 10, 12.5, 15 kHz |
| Wide | 20, 25, 30, 50, 100 kHz |
| Coarse | 125, 200, 250, 500 kHz |

All 24 choices are available to VFO tuning and channel editing. Spectrum has an independent spacing selection using the same catalog.

Changing the step does not round or otherwise change the current frequency. Ordinary stepping preserves its relative offset.

The `8.33K` choice uses thirds of 25 kHz, rounded independently to the nearest ten-hertz synthesizer position:

```text
118.00000
118.00833
118.01667
118.02500
118.03333
118.04167
118.05000
```

Every three steps span exactly 25 kHz. These are carrier frequencies, not aviation channel designators.

### Automatic channel identification

The display identifies exact nominal frequency centers independently of the selected tuning increment, memory slot and modulation.

| Grid | Centers | Spacing | Display |
|---|---|---:|---|
| PMR446 analog | 446.00625-446.19375 MHz | 12.5 kHz | `PMR01` to `PMR16` |
| LPD433 | 433.07500-434.77500 MHz | 25 kHz | `LPD01` to `LPD69` |
| Amateur VHF | Selected 145 MHz channels | 12.5 kHz | `Vxx`, `RVxx` |
| Amateur UHF | Selected 430-440 MHz segments | 12.5 kHz | `Uxxx`, `RUxxx` |

Examples:

| Frequency | Identification |
|---:|---|
| 145.00000 MHz | `V00` |
| 145.50000 MHz | `V40` |
| 145.60000 MHz | `RV48` |
| 145.70000 MHz | `RV56` |
| 433.07500 MHz | `LPD01` |
| 433.50000 MHz | `LPD18` and `U280` |
| 434.77500 MHz | `LPD69` |
| 446.00625 MHz | `PMR01` |
| 446.08125 MHz | `PMR07` |
| 446.19375 MHz | `PMR16` |

The R prefix identifies a repeater-output segment. It does not detect an operating repeater or automatically configure a transmit offset.

LPD takes precedence in the primary grid field where frequencies overlap amateur channels. Ordinary VFO Home can display both designators. Saved memory names remain independent.

Identification is available on Home, CW Home, Dual Watch, the channel editor and the selected channel in the browser. CW uses its nominal frequency rather than the internally shifted receive frequency.

A frequency even 10 Hz away from a center does not match. The grid label describes a tuning position, not the identity or authorization of a received station.

### Frequency entry

Direct input uses MHz with five fractional digits. Enter the digits without a decimal separator.

A normal field contains eight digits (`XXX.XXXXX`). A wide field contains nine (`XXXX.XXXXX`). The current frequency selects the initial field width. Complete admitted values apply automatically on their final digit.

**Menu** accepts a shorter entry once the integer-kHz position is complete. Missing fractional digits are filled with zeroes. The selected tuning increment does not affect conversion.

| Keypad input | Confirmation | Frequency |
|---|---|---:|
| `05000000` | Automatic | 50.00000 MHz |
| `11800833` | Automatic | 118.00833 MHz |
| `145500` | Menu | 145.50000 MHz |
| `43350000` | Automatic | 433.50000 MHz |
| `44600625` | Automatic | 446.00625 MHz |
| `446081` | Menu | 446.08100 MHz |
| `4460812` | Menu | 446.08120 MHz |
| `44608125` | Automatic | 446.08125 MHz |
| `84000000` | Automatic | 840.00000 MHz |
| `1000000` | Menu, wide field | 1000.00000 MHz |
| `130000000` | Automatic, wide field | 1300.00000 MHz |

- **F with an empty field:** switch between three and four MHz digits. Open the Frequency editor from the menu to start with an empty field.
- **F with digits present:** delete the final digit.
- **Menu:** accept 6-8 digits in a normal field or 7-9 digits in a wide field.
- **Rejected complete input:** retain the candidate for correction. Another digit starts a new candidate of the same width.
- **Exit:** discard the candidate.

VFO reception is suspended during direct entry. The live frequency changes only after successful acceptance.

Channel, scan-range, offset and split editors use the same ten-hertz precision. Offset and split fields use three MHz digits. Accepting a numeric field does not apply the complete detached draft.

### PMR446 tuning

To select analog PMR channel 7:

1. Select FM modulation and Narrow width.
2. Enter `44608125`.
3. Confirm that Home displays `446.08125` and `PMR07`.
4. Select `12.5K` as the tuning step.

The adjacent positions are:

```text
DOWN    446.06875    PMR06
        446.08125    PMR07
UP      446.09375    PMR08
```

The first PMR center is offset by 6.25 kHz from 446 MHz. Consecutive analog PMR channels are 12.5 kHz apart. Selecting a 6.25 kHz increment also visits the intermediate positions, which are not analog PMR channel centers.

For LPD433, enter `43307500` and select `25K` to traverse consecutive LPD centers.

![freq](assets/freq.png)

## Main controls

- **Menu / Exit:** open settings / disable requested RX on Home. Within editors, Exit cancels the current field or draft.
- **Up / Down:** tune the selected VFO or change the channel slot.
- **Digits:** start frequency input. Within menu lists, 1-9 select the corresponding displayed row; Zero selects row 10 where available.
- **F:** a short press and release selects A/B; holding it toggles Monitor during ordinary voice operation. Frequency editors assign F to deletion and input-length selection.
- **Star / Side2 / Side1:** select VFO or channel mode / toggle requested RX / toggle backlight.
- **PTT:** request manual voice transmission through the transmitter's admission checks.

CW Home assigns the selected local contacts to keying and opens the native CW menu directly. Its configurable Seven shortcuts provide access to the envelope, receive controls, settings, and text clearing.

Menu edits retain a candidate until accepted. A repeated Menu event cannot confirm storage or destructive actions. During an engaged transmission, a fresh Exit press requests cancellation.

## VFOs and channels

VFO A and B independently retain frequency, modulation, voice width, voice step, CW step, TX route, directional signaling, and another-path position. Channel recall leaves both VFOs unchanged. An empty channel slot disables reception and supplies no transmit destination.

Changing between FM/AM and CW restores the corresponding tuning increment without quantizing the current frequency. The active CW increment is displayed in the CW Home header.

The bank contains sixteen fixed twenty-byte slots. Each populated slot stores a complete FM/NFM/AM/NAM profile and eight printable ASCII name bytes. CW is a VFO modulation choice; storing a CW VFO into the current channel format is refused.

- **Use and Edit:** Use recalls the selected profile; Edit opens a detached draft. Exiting its list discards the draft.
- **Copy and Move:** Copy preserves the source and replaces the destination after confirmation. Move transfers into an empty slot or exchanges two occupied slots.
- **Delete and Store VFO:** Delete clears a RAM slot. Store VFO replaces its profile while preserving an existing name; an empty destination receives a space-padded name.

Channel editing and bank mutation disable requested RX. Cancelling a channel draft leaves RX disabled until the operator enables it again. Bank operations affect RAM; persistent writes follow the selected saving policy.

In the name editor, Up/Down selects a character, F advances, Star moves back, and digits insert directly. Imported printable punctuation remains intact until its cell is edited.

![chan](assets/chan.png)

### Transmit routing

Simplex follows RX. Plus and Minus retain a positive offset up to 70 MHz; Split stores an explicit frequency in the TX envelope; RX-only disables transmission.

Offsets and split frequencies accept ten-hertz precision directly from the keypad. For example, `00060000` represents a 600 kHz offset, while `43350625` represents a split frequency of 433.50625 MHz.

Offsets survive later RX tuning. An invalid effective destination produces a refusal while preserving the stored route for subsequent tuning. Selecting an offset or split does not independently authorize transmission.

Ordinary AM/NAM profiles are receive-only regardless of their saved route. SlopeCast requires an enabled AM simplex profile. CW transmission also requires Simplex.

### Signaling

Each direction independently selects Off, CTCSS, DCS normal, or DCS inverted. The catalogs contain fifty CTCSS frequencies from 67.0 to 254.1 Hz and 104 DCS codes.

CTCSS uses catalog selection. DCS also accepts three octal digits; partial input, uncatalogued codes, and digits 8/9 are refused.

FM carrier detection remains independent of signaling-controlled audio. A mismatched code can mute the speaker while carrier admission reports a busy channel. Monitor bypasses both audio conditions; SQL zero bypasses carrier squelch while retaining an enabled signaling filter.

AM/NAM and CW suspend signaling for their operational receive paths. The saved directional choices remain available when the VFO returns to FM.

## Receive squelch

FM uses the complete factory RSSI/noise/glitch threshold row. AM uses an independent RSSI scale: level 1 opens at 160 raw counts, each subsequent level adds sixteen, and the closing threshold is eight counts below opening. Thus SQL 3 uses 192/184 and SQL 9 uses 288/280.

Opening requires sixty observed ticks of accepted samples; closing requires failure for 120 ticks. A sample gap above 100 ticks discards detector history. Mode changes reconfigure reception with fresh histories.

The AM scale applies to both widths and all admitted intervals. Signals below its selected threshold remain muted. Noise and glitch remain available as raw observations.

Monitor and SQL zero clear carrier history. Their bypass audio state is kept separate from the detected-carrier state used by TX admission.

CW uses the same independent RSSI scale for carrier admission, together with its separate decoder and speaker envelope.

## Scanning and Dual Watch

### Scanning

VFO scanning uses checked bounds in one contiguous RX interval. If the saved range belongs to another interval, scanning uses the current interval's limits. Channel scanning requires at least two populated slots outside the skip mask.

- **Timing:** dwell selections are 200/300/500/1000 ticks; hold selections are 300/500/1000/2000 ticks.
- **Traversal:** ascending or descending, with a saved per-channel skip mask.
- **Resume:** carrier-controlled, timed, or stop-on-carrier.
- **Cancellation:** PTT, manual tuning, frequency entry, Monitor, SQL zero, RX failure, or disabled reception stops the scan.

Dwell begins after the requested profile settles. Carrier observations control hold independently of CTCSS/DCS speaker admission. CW VFO scanning is unavailable.

### Dual Watch

Dual Watch alternates A/B through one physical receiver while keeping the selected VFO as the TX selection. A silent settled profile dwells for 300 ticks; carrier activity holds that destination until 500 ticks after the last open observation.

PTT pins reception to the selected VFO. A DW transmission attempt collects fresh selected-profile carrier observations for at least 120 ticks, with a fixed 1000-tick acquisition deadline.

The enabled preference is saved. Temporary listening position and timers are runtime state. Channel mode, editing, scanning, and other ineligible modes pause watching while preserving the preference.

When the selected VFO uses FM or AM, the other VFO may use CW. That CW destination receives with AUTO gain and an RSSI-gated speaker. Selecting the CW VFO pauses DW on its frequency so keying, decoding, and break-in share one stable receive destination.

Full break-in listens to the selected CW frequency between marks. It keeps the second VFO outside those short receive windows.

### Spectrum

Spectrum takes up to sixty-four sequential RSSI observations around the selected frequency. Every point waits for settled reception and a new sample. The receiver remains muted during sweeps and paused inspection.

- **Menu and arrows:** pause/resume, or pause and select a point.
- **F and Side2:** select the strongest measured point, or apply the selected frequency to the active VFO.
- **Exit:** return without applying a sampled frequency.
- **Settings:** independent point spacing selected from all 24 tuning increments, plus RSSI and noise marker thresholds.
- **8.33 kHz:** each observation uses its independently rounded absolute carrier position to prevent cumulative frequency displacement.

AM marker selection uses RSSI. Plot height follows the observed RSSI range. Each point has a 1000-tick deadline; failure stops the sweep. Saved tuning changes only when the operator applies a selected frequency.

![scope](assets/scope.png)

## Transmission

A fresh debounced voice PTT press requires at least 100 observed ticks of preceding release. Holding PTT at startup, through a refusal, or after a timeout keeps transmission locked until release.

Admission checks the selected profile, receiver settling, carrier status, UI scope, route, frequency policy, calibration, battery freshness, and storage ownership. Monitor, scanning, SQL zero, disabled RX, and unsuitable screens exclude transmission.

CW contacts and automatic voice requests use their own input state machines while retaining the transmitter's RF admission and complete-attempt limits.

### Frequency policy and power

The default HAM filter admits frequency margins inside 144-146 MHz and 433-440 MHz. Wide and narrow TX use edge margins of 12.5 and 6.25 kHz respectively.

A separate exception accepts exact analog PMR446 centers while HAM remains enabled. All of the following conditions are required:

| Setting | Required value |
|---|---|
| Frequency | Exact `PMR01` through `PMR16` center |
| Modulation | FM |
| Width | Narrow |
| Power | LOW1 |
| RX/TX relationship | Equal frequencies |
| Transmission source | Manual voice PTT |

CW, automatic voice requests, FSK packets and SlopeCast cannot use this exception. The PMR exception suppresses transmitted Roger tails. Battery, calibration, channel occupancy, release qualification and timeout checks remain active.

LPD433 centers overlap the configured amateur range. The LPD label does not select a separate low-power operating profile.

Disabling HAM requires two local confirmations. It removes the allocation filter while retaining the hardware envelope and other admission checks. The selection can be saved and restored. Reset RAM enables the filter.

> [!NOTE]
> Frequency recognition and firmware admission do not establish regulatory compliance. LOW1 is a PA-code selection, not a measured ERP limit. Equipment, antenna, power and operator requirements depend on the applicable radio service and jurisdiction.

Power selections are Low1-Low5, Medium1-Medium5, High1-High3, and MAX. They select subdivisions of factory PA-code rows. MAX uses the factory High row directly. Actual output power depends on the radio, frequency, supply, and load.

### Deadlines and refusals

Timeout choices are 15/30/60/90/120/180 seconds, with thirty seconds as default. One fixed budget covers acquisition, preparation, local audio, transmission, and eligible tails. CW receive windows remain inside that same session budget.

The SysTick backstop follows the same attempt start with an additional 1000 observed ticks. PA drive and RF links are removed before audio cleanup. RF-off verification precedes clearing the backstop.

TX errors appear for 2000 ticks, then their message and flashing indication expire. Extended diagnostics retain the last error. A held input keeps its release lock independently of notification expiry.

### Microphone processing and audio

- **MIC AGC:** hardware microphone automatic gain, enabled by default.
- **TX compression:** optional hardware 2:1 compressor profile, disabled by default.
- **UI feedback:** Off, keys, actions, or all. Enabled modes retain a distinct double refusal cue.
- **Permit:** eighteen selectable local cues plus Off, played before ordinary manual voice PA admission.
- **Roger:** twenty selectable transmitted tails plus Off, including conventional tone sequences, melodic profiles, Morse patterns and a fixed hardware-FSK MDC pattern.

#### Sound selection and preview

Open **Audio > Permit** or **Audio > Roger**.

| Key | Operation |
|---|---|
| Up / Down | Select a candidate |
| F | Play the candidate locally without applying it |
| Menu | Apply the selection |
| Exit | Discard the candidate |

Local audition works independently of the UI beep preference. It does not enable PA or start a transmission. Active reception, Monitor, scanning, Dual Watch and other conflicting radio operations can prevent playback. Disable requested RX with Side2 before entering the menu if necessary.

Off has no sound. The hardware-clocked MDC pattern has no local synthetic preview.

#### Permit profiles

| Menu selection | Character |
|---|---|
| `TICK` | Short single confirmation |
| `RISE` | Rising two-tone sequence |
| `PAIR` | Two equal-pitch attacks |
| `MOTO TRI` | Three short high chirps |
| `READY` | Compact rising sequence |
| `LOW PAIR` | Lower-register pair |
| `SOFT RDY` | Repeated low attack and higher answer |
| `PRO PAIR` | Two high attacks with a longer confirmation |
| `SOFT TRI` | Rising low-register triad |
| `K5 TICK` | 1000 Hz, 60 ms |
| `SNAP` | Short rising double attack, 58 ms |
| `SONAR` | Separated musical accents, 330 ms |
| `FANFARE` | Five-note rising phrase, 410 ms |
| `TRBO` | Four contiguous pitches, 160 ms |
| `TPT 910` | Three 910 Hz attacks, 150 ms |
| `QUIN IN` | 2525 Hz, 250 ms |
| `GATE` | Rising fourth, 250 ms |
| `UPLINK` | Ascending whole-tone octave, 230 ms |

#### Roger profiles

| Menu selection | Character |
|---|---|
| `SINGLE` | Single closing tone |
| `PAIR` | Descending pair |
| `TRIPLE` | Three-note closing pattern |
| `MDC` | Fixed hardware-FSK pattern |
| `CLEAN END` | Short falling interval |
| `CODE K` | Morse K |
| `SHORT END` | Fast descending pair |
| `LOW END` | Three descending pitches |
| `DOUBLE END` | Two equal-pitch attacks |
| `CHIME END` | Descending octave outline |
| `K5 PAIR` | 1540/1310 Hz, 160 ms |
| `ZIP` | Fast stepped whistle, 82 ms |
| `ORBIT` | Rising arpeggio and descending answer, 420 ms |
| `MORSE SK` | Joined Morse SK, 450 ms |
| `QUIN OUT` | 2475 Hz, 250 ms |
| `K5 STOCK` | 500/700 Hz, 160 ms |
| `HEAVY` | Falling fourth with sustained ending, 300 ms |
| `SLIDE` | Descending whole-tone octave, 270 ms |
| `TRILL` | Alternating pitches with a lower resolution, 290 ms |
| `MORSE R` | Morse R, 280 ms |

Durations describe nominal note timelines, including internal rests. Local audio preparation, RF switching and shutdown time are separate. Permit duration consumes part of the original transmission timeout.

Morse Roger profiles use fixed audio timelines independently of the CW keyer and its selected speed. The fixed MDC Roger pattern does not contain a user-selected station number.

Microphone processing applies to manual voice and automatic voice transmission. CW and automatic FSK acknowledgements use their own muted modulation paths. Synthetic voice tails release microphone compression before tone or packet generation.

Local UI cues use exclusive audio/RF ownership and expire after 250 ticks if playback remains ineligible. Roger follows normal release when sufficient attempt time remains. Cancellation, timeout, battery failure, and other errors end the attempt without Roger.

### Experimental PTT identification

The `cw-id` composition contains experimental station identification independently of the ordinary Roger catalog and FSK messaging application.

| Radio setting | Values |
|---|---|
| `My ID` | Decimal 1-65535; zero clears the assignment |
| `PTT ID` | Off, MDC1200, TID16 |
| `ID Receive` | Off or On |

MDC1200 selects an outgoing ANI packet. TID16 is a Trakt-specific short format with a sixteen-bit station number and a software CRC16. Its receive path displays a valid recent identifier for four seconds.

Identification replaces the ordinary Roger tail on eligible manual voice releases. CW, shifted AM operation, PMR centers, automatic attempts and active TX signaling are excluded from identification transmission. RX signaling takes precedence over the identification receiver.

The packet codecs have host-side integrity and roundtrip tests. Hardware interoperability and modem behavior remain experimental. The default CI matrix does not require a linked `cw-id` release image.

### VOX

VOX is available in non-CW firmware compositions for ordinary FM/NFM Home operation. Its settings are Enable, raw comparator threshold, and Hold.

- **Threshold:** 1-2047; lower values increase sensitivity. Default 128.
- **Hold:** 1-10 seconds after the last voice observation. Default three seconds.
- **Enable:** Off by default.
- **Graph:** detached threshold editing with decimal input and 1/16/256-count arrow steps.

The BK4829 comparator supplies voice/quiet events. Ten ticks of advancing voice observations qualify an initial request. Unknown detector state waits for an event. A cancelled active request requires a fresh quiet observation before another voice request.

Automatic voice starts without permit audio and can use the selected Roger after normal hold completion. Physical PTT cancels the automatic attempt. Carrier admission, calibration, battery, storage, and the original TOT remain active.

CW images omit the VOX menu, graph, comparator owner, and automatic voice path, including when their active VFO uses FM. Saved VOX choices remain preserved for use in another composition.

## CW

CW is available in `cw-local`, `cw`, `cw-debug`, the SPI editions, the SRAM execution test and the experimental `cw-id` composition.

Select **Radio > VFO settings > Modulation > CW**. Each VFO independently retains its modulation, voice width, voice increment and CW increment.

The CW step defaults to 100 Hz and can be changed through **Radio > VFO settings > Step**. From the CW settings page, press Exit to return to Radio and open VFO settings. All 24 increments are available. The selected step appears in the CW Home header.

The transmitter keys the carrier with microphone sampling and TX modulation muted. Reception uses a narrow baseband path tuned below nominal by the selected pitch, producing a local receive tone from an incoming carrier.

### Keying and settings

- **Key:** Straight contact 1, Straight contact 2, Iambic A, or Iambic B.
- **Paddles:** Normal or Reverse dot/dash assignment.
- **Speed:** 5-35 WPM, default 15. The keyer and RX/TX decoders share this selection.
- **Tone:** 400-1000 Hz in 100 Hz steps, default 700 Hz.
- **Tone volume:** local sidetone gain code 0-127, default 28; zero disables Tone1.
- **TX hang:** 50/100/200 ms or 300-1500 ms in 100 ms steps, default 700 ms.
- **QSK:** On for RF operation; Off for local practice.
- **Input:** Local or USB Key. `cw-debug` additionally exposes USB Test.

Local contact 1 is PTT; contact 2 is Side1. Straight modes use the selected contact. Iambic modes use both contacts and optionally reverse their dot/dash assignment.

A dot lasts round(1200 / WPM) observed milliseconds. Dashes last three units and automatic element gaps last one unit. Dot units are 48 ms at 25 WPM, 40 ms at 30 WPM, and 34 ms at 35 WPM.

Opposite-paddle taps are remembered during an element and its gap. Releasing a squeeze in Iambic A completes the current element; Iambic B retains an additional opposite element. Pending electronic marks keep their full duration and begin after checked TX readiness.

Contact assertions use a five-tick filter; release is immediate at the next sample. Entry and cancellation require both selected contacts released for 100 ticks. Input loss, RF errors, setting changes, or a foreground service gap above twenty ticks discard live keyer state.

Initial TX preparation retains one released straight-key attack for replay after readiness. Subsequent straight keying follows the live contact. Unexpected new closures still require any necessary RF turnaround.

### USB-C paddles

The passive adapter connects:

- **Tip:** USB D+, PA12.
- **Ring:** USB D-, PA11.
- **Sleeve:** USB GND.

Use these contacts exclusively for the passive paddle connection. USB host and charger connections must be disconnected during paddle operation; VBUS, CC, and shield stay outside the paddle circuit.

CW images reserve PA11/PA12 as GPIO inputs and disable the inherited USB peripheral clock. Selecting USB Key enables their pull-ups. UART-enabled CW images use PA9/PA10 for their separate serial endpoint.

The USB-C paddle connection is not a USB serial interface. Disconnect the paddle adapter before entering the stock bootloader or connecting a computer.

USB Test in `cw-debug` displays contacts while excluding transmission. Local and USB input selection remains explicit throughout a session.

### Receive controls and text

CW Home has separate committed RX/TX text lines and provisional Morse symbols. Each committed line contains eighteen fixed cells; the next character starts a new line after it fills.

The RX decoder consumes a qualified RSSI envelope sampled at a nominal five-tick cadence. Its threshold is adjustable from 1 to 511 raw counts, default 160, with four counts of closing hysteresis. The optional gated speaker follows this envelope; Open audio provides continuous CW reception.

RF gain selects AUTO or one of five fixed receiver table positions. TX acquisition uses fresh AUTO-gain carrier observations and the independent carrier threshold.

TX text follows the completed keying state. Decoder speed follows the selected WPM; timing gaps and interrupted observations discard partial symbols while preserving committed text. Full-break-in speaker windows keep RX text suspended during the engaged TX session.

Seven tap and hold can open the envelope display, native gain/volume/threshold editor, CW settings, or clear text. Defaults retain normal numeric entry on tap and the envelope display on hold. The envelope screen continues reception with transmission excluded.

### Break-in

The Break-in setting selects **SEMI** or a **FULL** receive-window mode. QSK remains the separate RF/practice selection.

- **SEMI:** TX stays prepared between elements. After keyer inactivity, the selected TX hang ends the session and restores ordinary RX.
- **FULL:** every completed mark starts a transition toward RX without an additional RF hang. The logical session, keyer memory, and original TOT remain active.
- **FULL RX wait:** 50/25/10/5/2/1/0 ms before checked receive AF admission. The setting controls one part of the transition; audio fades, register programming, and TX preparation also occupy time.

In FULL, a held paddle or remembered element requests TX preparation before its scheduled gap ends. The preparation lead follows the session's observed turnaround time. PA remains off until the separate mark request and completed TX checks.

The external amplifier stays powered through the session. DAC-gain fades surround AF changes, and the oscillator is released after the output reaches zero. Two local controls allow comparison:

- **Tail shape:** LINEAR, SOFT, or SMOOTH within the existing four-step falling fade.
- **Tone release:** 0-4 ms at zero output gain before clearing oscillator frequency.
- **Defaults:** LINEAR and 2 ms.

Higher release values consume more receive-window time. Shape changes preserve the existing fade-step cadence. Semi-break-in and practice retain their ordinary sidetone release behavior.

The radio receives another operator only during its available RX windows. At higher WPM, turnaround and audio preparation occupy a larger fraction of the gap. Listening stays on the selected CW frequency; DW remains paused.

Full break-in has been exercised on two UV-K5 V3 radios. Testing showed usable sidetone and received keying, with residual local switching crackle. Tail controls provide an operator-selectable compromise between that transient and the available receive interval.

## FSK link

The `fsk` and `fsk-debug` variants add a four-tab application: Compose, Inbox, Settings, and Status. F cycles tabs. The application selects narrow FM reception and keeps the saved voice profile intact.

### Messages and status

- **Local address:** 001-999, default 001.
- **Destination:** 001-999 or 000 for broadcast.
- **Text:** up to fifty-two printable ASCII bytes.
- **Inbox:** four messages in arrival order, with retained sender/sequence duplicate suppression.
- **Status:** CHECK, RECEIVED, COME HERE, WAIT, READY, or CANCEL.

Compose Menu selects the local address, destination, or text field. Addresses accept three decimal digits; arrows adjust the selected value. Text uses numeric multi-tap entry and arrow character selection.

Star release advances the text cursor; holding Star moves backward. Side2 release deletes the current character; holding it clears the draft. Inbox Menu prepares a reply to the selected sender; Zero clears the inbox.

Manual PTT starts an admitted voice attempt and sends one captured packet on normal release. Releasing PTT during preparation ends the attempt before packet transmission. Inbox and Settings reserve PTT for cancellation of any automatic response.

Packets carry a nonzero sequence, checked framing, and software CRC. The hardware FIFO uses a seventy-two-byte nominal 1200-bit/s profile.

### Acknowledgements

ACK On requests confirmation for addressed messages and allows automatic responses to requests addressed to the current local ID. Broadcasts remain outside the acknowledgement exchange.

A completed manual message starts a three-second confirmation wait. A matching sender, destination, and sequence produces CONFIRMED. Expiry produces NO REPLY. Manual messages have no automatic retransmission.

One automatic acknowledgement can wait for admission for up to 2500 ticks. It uses quiet-channel acquisition, policy, calibration, battery, and complete RF-off cleanup. Physical PTT cancels it.

SENT reports local packet completion. CONFIRMED reports a matching received acknowledgement; addresses are unauthenticated. Drafts, addresses, inbox entries, ACK selection, and sequences remain volatile.

## SlopeCast

SlopeCast is selected by the `fam` feature and exposed in `full-fam` at `Radio > SlopeCast`. Reception stays AM; an enabled AM simplex profile transmits FM at a configured offset from its nominal frequency.

- **Enable and Side:** Off by default; LOWER or UPPER selects the offset direction.
- **Delta:** 0.1-50.0 kHz, default 5.0 kHz. F switches the edit increment between 1.0 and 0.1 kHz.
- **TX width:** existing WIDE/NARROW FM presets, independent of AM receive width.
- **Routing:** Simplex is required. RX-only stays disabled; offset and split routes are refused.

For nominal 433.500 MHz, LOWER with Delta 4.0 kHz resolves to 433.496 MHz. The settings page shows this RF TX frequency. The main display retains nominal frequency and identifies the transmission as SC-FM.

SlopeCast relies on the receiving equipment's filter slope to convert frequency variation into amplitude variation. Suitable offset and audio quality depend on that receiver. Deviation uses the existing FM preset.

Both nominal and shifted frequencies pass TX policy; calibration uses the shifted frequency. Release and cancellation restore the original AM receiver through the ordinary shutdown and initialization paths.

SC-FM suspends transmitted CTCSS/DCS and Roger while retaining their saved choices. Local permit audio remains available. Carrier, battery, PTT release, storage, and timeout checks remain active.

SlopeCast settings survive variant changes and become operational again when `fam` is present.

![smit](assets/smit.png)

## Display

Presentation settings affect drawing independently of RF admission.

- **Ordinary Home:** Clean/Panel/Detail layout and frequency or channel-name primary field.
- **Rows A/B/C:** independent assignments for profile, TX route, signal, battery, other VFO, uptime, meter, automatic content, or hidden rows.
- **Indicators:** hidden, continuous raw RSSI, segmented raw RSSI or estimated S-meter; battery icon/voltage/hidden; TX amplitude level/history/off.
- **Navigation:** cursor/inverse/outline selection, optional hints, refresh period, and saved backlight choice.
- **CW Home:** dedicated frequency, key status, committed text, provisional symbols, and operating footer.
- **FSK:** fixed tabs with addresses, text, ACK status, and a receive indicator.

Normal refresh requests occur every 125/250/500 ticks. Input and notification changes request additional composition. Voice-TX visualization requests updates after fifty ticks; active CW, its envelope screen, and the VOX graph request updates after twenty-five ticks.

Rendering uses one 128x64 page-ordered framebuffer and an immutable glyph catalog. Full-frame transport sends 1048 bytes including page commands. A busy LCD drains its current frame before the next composition.

Microphone visualization reads `REG_64` during voice TX and retains a display level, peak, raw extrema, and sixty-four-point history. Battery voltage uses an integer conversion from acquired factory calibration.

### S-meter

Select **Display > Meter > S-METER** to replace the ordinary raw RSSI indicator with an estimated signal-strength scale.

| Selection | Presentation |
|---|---|
| `OFF` | Hide the assigned ordinary Home meter |
| `BAR` | Continuous raw RSSI bar |
| `SEG` | Segmented raw RSSI bar |
| `S-METER` | Estimated S-units, dBm and thirteen segments on ordinary Home |

On ordinary Home, assign a row to `METER` or retain the corresponding automatic row. Dual Watch and CW Home use a compact S-unit indication.

The conversion uses the cached nine-bit RSSI observation from `REG_67`, integer division by two and a frequency-dependent correction:

```text
Estimated dBm = floor(raw RSSI / 2) - 160 + band correction
```

| Frequency | Correction |
|---|---:|
| Below 108 MHz | -15 dB |
| 108 to below 137 MHz | -16 dB |
| 137 to below 174 MHz | -10 dB |
| 174 to below 350 MHz | -4 dB |
| 350 to below 400 MHz | -7 dB |
| 400 to below 470 MHz | -6 dB |
| 470 MHz and above | -1 dB |

The display uses a six-decibel interval per S-unit and an S9 reference of -93 dBm.

| Indication | Estimated input level |
|---|---:|
| S1 | -141 dBm |
| S3 | -129 dBm |
| S5 | -117 dBm |
| S7 | -105 dBm |
| S9 | -93 dBm |
| S9+10 | -83 dBm |
| S9+20 | -73 dBm |
| S9+30 | -63 dBm |
| S9+40 | -53 dBm |

The first nine segments represent S1 through S9. Four additional segments represent complete ten-decibel intervals above S9. The upper indication saturates at S9+40.

An unavailable or unsettled receiver displays dashes. Dual Watch supplies a live observation only for the currently listened-to VFO. CW with a manually selected gain table displays `FIX` instead of applying the automatic-gain conversion.

The correction table is a reference approximation, not an individual RF calibration. Meter selection does not change SQL, gain, carrier admission or Morse decoding thresholds.

![scope](assets/scope.png)

## Persistent settings

Save captures the complete settings snapshot and commits it through the journal. Load and boot inspection read validated records without migration writes.

- **Save / Load:** commit current settings and channels, or restore a validated record and request RX.
- **Reset RAM:** restore defaults and clear channels while retaining saved sectors.
- **Test torn:** verify an uncommitted body while preserving an existing valid record. Available outside ordinary `cw`, including `cw-debug`.
- **Saving policy:** No Auto, Warn, or Auto. Warn offers Save when leaving changed settings; Auto schedules the ordinary journal operation when eligible.

Saved global choices include HAM, Dual Watch, microphone processing, VOX, SlopeCast, CW keying/receive controls, break-in, and local tail options. Both VFOs and all populated channel profiles are included.

The dirty marker compares RAM with the accepted settings baseline. Successful committed Save and validated Load accept a new baseline. Runtime RX admission, Monitor, scan progress, temporary DW position, decoder text, and live keying state are excluded.

Auto waits at least 2000 ticks after a settings interaction and applies a thirty-second attempt cooldown. An automatic write failure blocks further automatic attempts until validated Load or successful Save.

### Journal layout

Records occupy external-Flash sectors `0x197000` and `0x198000`. Each sector begins with a 512-byte record containing a 448-byte payload, CRC32, and a separately programmed commit word.

The highest supported journal format is **33**. The current channel wire and JSON schema is **10**.

The writer selects the lowest applicable current record format according to the saved fields.

| Format | Additional persistent vocabulary |
|---|---|
| 27 | CW speed through 35 WPM |
| 28 | Extended Permit and Roger selections |
| 29 | Roger indices through 10 and Permit indices through 9 |
| 30 | Extended tuning increments, independent CW steps and Spectrum spacing |
| 31 | Additional sound profiles and S-meter selection |
| 32 | Complete Permit and Roger catalogs |
| 33 | Station number, PTT identification selection and TID16 receive preference |

The current writer emits formats 29 through 33 without increasing the record or payload size. The logical RAM snapshot contains 148 words (592 bytes).

Historical records retain their original restrictions independently of checksum validity. Loading an older record does not automatically rewrite it. Records preceding format 27 retain their original maximum saved CW speed of 25 WPM.

Channel schema 10 extends the tuning code across two packed profile words. The channel slot remains twenty bytes and the complete sixteen-slot bank remains 320 bytes.

The channel wire schema and settings journal format are separate contracts. Exporting channels does not export the complete global settings snapshot.

Save targets the inactive sector and verifies erase, body readback, commit, calibration comparison, and write-disable completion. Both complete sectors are inspected before reclamation. Unknown formats or occupied tails block writing.

Factory calibration at external-Flash address `0x010000` remains read-only. Acquisition compares two complete reads; journal completion compares the calibration CRC with the acquired block.

Load restores the saved backlight state, including Off. Side1 toggles it during ordinary operation; a local CW Side1 contact follows its keying assignment on CW Home. Persistence follows the selected saving policy.

## External editor architecture

The SPI editions use external Flash as backing storage for executable editor modules. The processor executes a verified copy in SRAM rather than fetching instructions directly from SPI.

### Memory layout

| Region | Address | Size |
|---|---:|---:|
| MCU application Flash | `0x08002800` | 118 KiB |
| Shared executable editor window | `0x20001580` | 2624 B |
| Fault stack reservation | `0x20001FC0` | 1024 B |
| Main stack reservation | `0x200023C0` | 7168 B |
| Retained fault record | `0x20003FC0` | 64 B |
| External factory calibration block | `0x010000` | 512 B |
| External editor bank A | `0x012000` | 12 KiB |
| External editor bank B | `0x015000` | 12 KiB |
| External settings sector A | `0x197000` | 4096 B |
| External settings sector B | `0x198000` | 4096 B |

The executable window ends at `0x20001FC0` exclusive. It occupies SRAM below the reserved stacks. Ordinary firmware compositions do not require this window.

### Editor loading

Five executable modules share the same physical window:

| ID | Module |
|---:|---|
| 1 | Channel editor |
| 2 | Channel browser |
| 3 | TX route editor |
| 4 | RX/TX signaling editor |
| 5 | Scan range editor |

The resident application owns the framebuffer, channel bank, drafts, menu navigation, radio state and storage arbitration. Opening a nested editor returns to resident dispatch before the previous module is replaced.

The loader reads through the existing SPI2 transport in chunks of at most 512 bytes. Each service pass performs at most 128 transport polls. The complete transfer has a fixed 2000-tick deadline.

The external descriptor directory is checked against the resident directory before the first executable transfer. Each editor body must match its resident CRC32 before instruction synchronization and publication. No editor entry is dispatched while its window is being replaced.

The packed `TKOV` file contains a 128-byte header followed by aligned executable bodies. Its header includes the resident image SHA256 and five descriptors containing the body offset, length, CRC32 and Thumb entry offsets.

The build tools verify package and resident-image agreement. Runtime CRC checks detect corruption and mismatched content; they do not authenticate an external image.

RF drivers, CW timing, Morse decoding, watchdogs, stack protection, failure handling and the settings journal remain resident.

## Development shell

Start `.\shell.ps1` from the project root on Windows. Requirements are PowerShell 7.3+, Cargo/rustc, and the installed `thumbv6m-none-eabi` target libraries. Git is optional.

The manifest contains an empty `[dependencies]` table and disables automatic build-script discovery. Cargo runs offline and locked. Target libraries and `rust-lld` come from the selected Rust toolchain. External compiler wrappers and profile overrides are rejected.

### Build and validation commands

```text
ci
ci --variant=cw-local
ci --variant=full-fam
ci --ignore-increment
ci --ignore-increment --variant=cw

build release --variant=cw-local
build release --variant=cw
check dev --variant=cw
inspect release --variant=cw
frames release --variant=cw

size release --variant=cw
size release --variant=cw-local
size --editors
size --overlay

build overlay-test
build overlay-local A
build overlay-local B
```

- **CI:** runs the source/dependency audit, host tests and selected firmware plan under one reserved identity.
- **Build:** links, validates and exports one ordinary image. Its default profile is `dev` and default variant is `full`. Specify `release` for a release artifact.
- **Check:** checks target sources without linking, exporting an image or incrementing the version.
- **Inspect:** verifies source/toolchain fingerprints, artifact hashes, ELF/BIN agreement, section layout and memory accounting for an ordinary exported image.
- **Frames:** emits separate diagnostic assembly and selected function prologues for stack-frame investigation.
- **Size:** performs an enlarged analysis link, reports section sizes, symbol attribution, linked ASCII resource coverage and physical memory headroom.
- **Size --editors:** links each editor independently at the shared SRAM address and reports its executable extent.
- **Size --overlay:** performs joint placement with the external SPI loader, checks resident identity across links and constructs an analysis package without exporting a runtime BIN.
- **Build overlay-test:** builds the self-contained SRAM execution test.
- **Build overlay-local:** builds the selected external editor package, installer and matching resident CW firmware.

### CI matrix

The development profile is checked without a mandatory link. Release images retain the physical 118 KiB Flash limit, SRAM checks, vector validation and binary export checks.

| Selection | Development check | Release image required |
|---|---|---|
| `full`, `full-fam`, `radio` | Yes | Yes |
| `compact`, `standalone`, `debug` | Yes | Yes |
| `fsk`, `cw`, `cw-local` | Yes | Yes |
| `fsk-debug`, `cw-debug`, `cw-id` | Yes | No, in the default matrix |
| Explicit `ci --variant=NAME` | Yes | Yes |

An explicitly requested experimental or diagnostic image must satisfy the same physical limits as any other release. A successful source check alone does not produce a firmware BIN.

The development profile remains available through an explicit `build dev --variant=NAME` command.

The `size` command uses a separate analysis linker region to measure oversized images. Its output is never an installation artifact. ASCII coverage describes matching bytes in linked read-only storage, not a guaranteed saving from removing individual strings.

Host tests execute production keyer, decoder, packet, memory-copy, and other pure code, together with register models for local-audio and comparator owners. Radio behavior is tested separately on the hardware.

After host functions or classes change, start a fresh PowerShell session. Firmware-only edits can use the existing shell session.

The shell supports `&&`, `||`, and `;`, persistent aliases, history, Ctrl+R search, and the Ctrl+P command palette.

### Version identity

`version.json` and `src/build_info.rs` define firmware identity. Cargo package version is independent.

- An ordinary build increments patch. CI reserves one number for the complete selected matrix.
- `build overlay-test` reserves one number for its joint placement links and exported test image.
- `build overlay-local A` or `build overlay-local B` reserves one number for the complete installer/runtime pair.
- `assign NAME` increments minor and resets patch without compiling.
- `ci --assign=NAME` reserves the named minor version and builds its `.0` identity.
- `--ignore-increment` repeats the current identity for corrective builds, including paired builds.
- Failed builds retain their reserved number.

To produce a paired SPI image under an identity already reserved by a successful release CI, use `build overlay-local A --ignore-increment` or the corresponding bank B command without changing the sources between builds.

Check, Inspect, Frames, and Size leave the version number unchanged.

### Artifacts and memory

Ordinary release images include `trakt.bin`, `trakt.elf` and `trakt.json` in their respective artifact directories.

| Output | Directory |
|---|---|
| Default full release | `target/artifacts/release/` |
| Other ordinary variants | `target/artifacts/<variant>/release/` |
| SRAM execution test | `target/artifacts/cw-sram/release/` |
| SPI installation pair A | `target/artifacts/cw-spi-A/release/` |
| SPI installation pair B | `target/artifacts/cw-spi-B/release/` |
| Flash size analysis | `target/size-probe/` |
| Independent editor analysis | `target/editor-probe/` |
| Joint editor analysis | `target/overlay-probe/` |
| Stack-frame assembly | `target/frame-probe/` |

The paired build reports resident Flash consumption separately from editor package size. Its RAM report subtracts the executable window from the ordinary headroom figure. External editor bytes are not added to resident MCU Flash usage.

A paired build writes `pair.json` with the selected bank, firmware identity, installer and runtime hashes, package hash, physical capacity and memory accounting.

The application starts at MCU Flash address `0x08002800` within a 118 KiB linker region. SRAM is 16 KiB. Stack reservation is 8192 bytes: 7168 for main execution and 1024 for the fault path. A separate sixty-four-byte retained record occupies the top of SRAM.

Reports distinguish ELF file size, BIN extent, Flash load, gaps, static RAM, and reserved stack. Diagnostic/Spectrum/UART figures are subsets of static RAM. Runtime watermarks show observed stack usage; function prologues show local stack allocations.

Build tools validate artifacts and export files. Radio flashing and RF/audio testing remain separate operations.

## UART tools

UART-enabled variants use 38400 baud, 8N1, with no hardware flow control. Host tools leave DTR/RTS disabled.

```text
shot COM7 --out .trakt_trace/screens/home.png --scale 4
shot capture.fb --out capture.png

channels export COM7 channels.json
channels validate channels.json
channels import COM7 channels.json

calib calibration.bin
calib dump.bin --offset 0x10000
```

- **Screenshots:** CRC-checked completed framebuffer capture, PNG conversion, and raw `.fb` output. Capture waits until TX ownership is released.
- **Channel export:** current bank as checked JSON, with overwrite protection for existing output files.
- **Channel import:** schema validation and staging, followed by Menu/Exit confirmation on the radio.
- **Calibration inspection:** read-only decoding of a 512-byte block or an explicitly selected dump range.

Current channel JSON uses schema 10, capacity sixteen, integer hertz fields, FM/NFM/AM/NAM modes, explicit TX routes, and directional signaling objects. Supported older schemas are checked against their original restrictions.

Schema 10 accepts all 24 tuning increments. `frequencyHz` must be an integer multiple of ten. `stepHz` contains the selected increment in hertz; `8330` selects the independently rounded third-channel raster.

Example channel document:

```json
{
  "schema": 10,
  "capacity": 16,
  "channels": [
    {
      "slot": 1,
      "frequencyHz": 446081250,
      "stepHz": 12500,
      "mode": "NFM",
      "name": "PMR07",
      "transmit": {
        "mode": "rx-only",
        "valueHz": 0
      },
      "txSignal": {
        "type": "off"
      },
      "rxSignal": {
        "type": "off"
      }
    }
  ]
}
```

The host checks the radio's exported schema before importing. A schema-nine endpoint can receive a compatible legacy payload only when all its tuning fields satisfy the older restrictions.

Import replaces all sixteen RAM slots; omitted slots become empty. Global settings remain unchanged, and channel scan exclusions are cleared. The radio acknowledges staging before local confirmation and committed saving. Imports require an explicit new attempt after failure.

Screenshots are unavailable throughout an engaged CW session, including its full-break-in receive windows.

## External Flash inspection

The `compact` image includes a dedicated read-only inspection mode for the 2 MiB serial Flash device.

Build it with:

```text
build release --variant=compact
```

Flash the ordinary `target/artifacts/compact/release/trakt.bin` image and open **System > About**.

| Key | Operation |
|---|---|
| `0` | Autonomous sector scan and LCD map |
| `1` | UART inspection endpoint |
| Exit | Leave About without starting inspection |

Inspection parks RF and takes exclusive ownership of the storage transport. Normal radio operation resumes after a power cycle. Neither inspection mode issues a program or erase command.

### Autonomous LCD map

Press **0** on About. No programming cable is required during scanning.

The radio examines all 512 physical sectors. Each sector contains eight 512-byte blocks. Every block is read twice and compared byte by byte before its occupancy is accepted.

The completed display contains eight rows of 64 sectors each.

- The left field is the physical byte address of the first sector in the row.
- Each hexadecimal digit represents four consecutive sectors.
- Within a digit, the most significant bit represents the lowest address.
- A set bit indicates at least one non-FF byte in that sector.
- A clear bit indicates two matching observations of erased contents.
- The footer shows the largest continuous erased extent outside the explicitly reserved calibration and settings sectors.

An incomplete scan displays the failing address and error code instead of publishing a partial map.

The map reports observed contents. It does not establish sector ownership or authorize erasure.

### UART map and dump

Press **1** on About and wait for `FLASH INSPECTION`. Connect the UART programming interface and run:

```text
flash map COM7
flash dump COM7 external.bin
flash map external.bin
```

| Command | Result |
|---|---|
| `flash map COM7` | Read sector occupancy without transferring the complete device |
| `flash dump COM7 external.bin` | Export all 2097152 bytes to a new file |
| `flash map external.bin` | Inspect a complete dump offline |

The UART protocol checks selector identity, response length and CRC32. The radio independently compares two physical reads of every requested block.

The dump command refuses to overwrite existing output files. It reports the completed file's SHA256 and factory calibration CRC32. The shell provides no arbitrary external Flash write or erase command.

## Diagnostics and recovery

Basic Tools provides the observations useful during normal operation:

- **Stack:** sampled main/fault usage, reservations, guards, and tick gaps.
- **Power:** averaged/raw battery estimates and calibration reference.
- **Last fault:** retained reason, exception, frame validity, PC/LR, and reset flags.
- **UART:** transport counters, errors, status, DMA remainder, and RX level.

Extended Tools adds detailed driver and timing screens plus fault, watchdog, and application-reentry tests. Tests require parked RF, idle storage, and released PTT. They terminate the running application, discarding unsaved RAM changes.

`cw-debug` provides CW inputs, cached RSSI and envelope thresholds, qualified mark/space durations, maximum sampling interval, and the observed initial request-to-ready interval.

The common failure path disables RF and stops watchdog service. Retained fault data is checksum-validated at startup. Its survival across the loader depends on the loader's SRAM handling.

SysTick supplies nominal millisecond ticks. Interrupt masking across multiple periods can lose increments. Foreground deadlines use this observed counter, while the independent watchdog covers stalled foreground service.

## Licence

This software is released under the Zero-Clause BSD (0BSD) licence. Refer to the LICENSE file for details.