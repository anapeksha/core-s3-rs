# Changelog

All notable changes to this project will be documented in this file.

## [Unreleased]

### 0.6.0

- Migrated the entire workspace to published `esp-hal 1.3.0`, upstream `xtensa-lx-rt 0.24.0`, `esp-rtos 0.5.0`, `esp-radio 1.0.0-rc.0`, `esp-radio-rtos-driver 0.5.0`, `esp-alloc 0.12.0`, and `esp-rom-sys 0.1.6` without local patches.
- Updated example boot support to `esp-bootloader-esp-idf 0.7.0`, which now owns the linker scripts/memory layout, plus `esp-backtrace 0.21.0` and `esp-println 0.19.0`.
- Raised workspace MSRV to Rust 1.100 and CI Xtensa toolchain to 1.100.0.0; CI now performs full release links of every firmware example, not only checks.
- Added `CoreS3Runtime::start_with_timer` and `start_worker_with_stack` for upstream-managed scheduler interrupts. Retained the existing interrupt-taking methods as forwarding wrappers; HAL 1.3 callers must switch to the token-free methods because `Peripherals` no longer exposes the reserved interrupt tokens. No peripheral stealing is introduced.
- Updated RTOS/radio/OpenThread examples and Rust 1.100 lint compatibility without changing board pin ownership or application policy.
- Recorded host tests and real Xtensa release link evidence in `docs/v0.6.0-migration-validation.md`. This is not hardware validation: reset/cold boot, camera, LCD/SD, dual-core, Wi-Fi/BLE/H2 traffic, load, and soak gates remain pending maintainer sign-off. No publication, tag, PR, or release is performed by this migration.

## [0.5.6] - prior RTOS/radio baseline

The following notes describe the pre-migration baseline and its pending hardware gates, not the v0.6.0 dependency contract.

- Staged opt-in `rtos` support with one BSP-owned `esp-rtos` startup, one primary Embassy executor, safe caller-static internal heap registration, and an optional synchronous CPU1 worker with a static bootstrap stack.
- Staged opt-in `radio-coexistence` ownership of unique Wi-Fi/BLE tokens, station/AP interface modes, controller initialization, and upstream coexistence while leaving credentials, IP, BLE host, and connection policy to applications.
- Added dual-core, radio, and radio-plus-Gateway-H2 validation examples, including SD-before-LCD composition and secret-safe build-time configuration.
- Staged v0.5.6 dependency matrix: `esp-hal 1.2.2`, `esp-rtos 0.4.0`, `esp-radio 1.0.0-beta.1` (latest published), `esp-radio-rtos-driver 0.4.2`, `esp-alloc 0.11.0`, `esp-rom-sys 0.1.5`, `embassy-executor 0.10`, `embassy-time 0.5.1`, `embassy-time-queue-utils 0.3.2`, `static_cell 2.1.1`, and `embedded-io-async 0.7`. The requested beta.2 docs URL is currently unpublished/404; no beta.2 use or validation is claimed.
- Retained default/host MSRV 1.88, tested stable 1.98; ESP dependencies require Rust >=1.95 and are tested with esp nightly 1.97. No `rtos-task` alias exists.
- Documented one primary CPU0 executor/time driver, optional synchronous CPU1 worker with permanently owned static stack, and private static heap registration through one audited unsafe boundary; no per-task stack/priority/high-water or second-executor promises.
- Recorded partial combined-harness limitations: BLE scans are not GATT/L2CAP peer exchanges, Spinel discovery is not Thread traffic, and SD reads are non-destructive with write/readback/restore NOT RUN. Blocking LCD/SD calls can delay async work.
- Added a fillable hardware record for power-removal/reset, dual-core, request load, real BLE peer exchanges, H2 framing/noise recovery, LCD/SD, memory ownership, and two-hour coexistence gates. All hardware gates are pending: do not publish, merge, or tag v0.5.6 until passing evidence and sign-off are complete. This remains Unreleased; no Matter validation is claimed.

## [0.5.5] - 2026-10-12

- Corrected the hardware-validated Module Gateway H2 v0.4 UART route to CoreS3 TX GPIO17 and RX GPIO10, retaining GPIO7 EN/reset and GPIO18 GPIO9/BOOT ownership.
- Changed the OpenThread RCP default to 460800 baud for the ESP-IDF v5.5.2 `examples/openthread/ot_rcp` image and documented the all-eight-switches-OFF UART configuration.
- Recorded successful S3-hosted H2 flashing/verification, UART exchange, Spinel startup, and RCP capability discovery without claiming Thread dataset attachment or Matter-over-Thread validation.
- Kept Gateway H2 SPI explicitly unsupported pending authoritative routing/DIP documentation, a concrete SPI-capable H2 firmware/protocol, shared-SPI arbitration, and real hardware validation.

## [0.5.4] - 2026-10-11

- Changed the tag-triggered release workflow to publish only the `core-s3` crate through crates.io trusted publishing.
- Removed release firmware builds, workflow artifacts, and automatic firmware-bearing GitHub releases; hardware examples remain source-only validation tools.
- Recorded a short CoreS3 rev1 + Gateway H2 v0.4 hardware smoke test of the corrected UART/EN/BOOT initialization path. Spinel exchange remains unvalidated.

## [0.5.3] - 2026-10-11

- Corrected the officially stacked Module Gateway H2 UART from erroneous PORT.A GPIO1/GPIO2 to CoreS3 TX GPIO10 and RX GPIO17.
- Added BSP-owned GPIO7 EN/reset and GPIO18 GPIO9/BOOT control with bounded normal-reset, enter-bootloader, and leave-bootloader sequences.
- Added requested control mode plus RX/TX/enqueued/flushed/error/overflow diagnostics without claiming Spinel or Thread readiness.
- Added official stacked-module metadata and explicit expected optional-routing metadata; UART-only is the safe OpenThread default.
- Documented schematic-verified S1 routing, required UART-only switch positions, LCD/SD/audio conflicts, and unsupported unmanaged H2 SPI.
- Updated all Gateway H2 examples, including the real `openthread 0.4.0` `UartSpinelTransport` compile integration, to own GPIO10/GPIO17/GPIO7/GPIO18.

## [0.5.2] - 2026-10-09

- Upgraded the ESP32-S3 dependency baseline to `esp-hal = "=1.2.2"` and migrated camera/I2S examples to its DMA APIs.
- Replaced the defective blocking OpenThread UART helper with a statically allocated buffered async UART stream implementing `embedded_io_async 0.7::Read + Write`.
- Added an independently polled full-duplex UART pump so Gateway H2 RX remains drained between application command exchanges.
- Added bounded Spinel buffer sizing constants, capacity validation, typed UART errors, physical-flush tracking, and byte/error/overflow counters.
- Preserved the lower-level blocking Gateway H2 UART API for diagnostics and custom protocols.
- Added a no-heap `openthread 0.4.0` example that spawns the BSP UART pump and constructs the real `UartSpinelTransport`; real Gateway H2 RCP and post-upgrade LCD/SD hardware validation remain pending.

## [0.5.1] - 2026-10-07

- Added scoped batched LCD transactions for the CoreS3 shared SPI bus, preserving LCD/TF-card CS and GPIO35 handoff invariants with one acquisition/restoration cycle per logical update.
- Added validated zero-copy big-endian RGB565 blits for fully in-bounds landscape regions, with bounded SPI writes and reusable transfer statistics.
- Fixed dirty-region overflow so pending updates collapse to a conservative bounding rectangle instead of losing changed pixels; added clipped invalidation helpers and retry-safe flush semantics.
- Expanded host tests for merge determinism, overflow coverage, clipping, failed-flush retry, byte-length validation, byte order, chunking, and logical-session counts.
- Updated `dirty_regions` and `display_sd_coexist` to exercise overflow-safe dirty tracking and batched zero-copy LCD updates; validated both on real CoreS3 hardware, including 250 LCD/SD cycles, repeated reset, cold boot, and card remove/reinsert/reset.

## [0.5.0] - 2026-09-08

- Added opt-in `camera` feature for CoreS3 GC0308 camera support on ESP-HAL.
- Added `core_s3::camera` with typed frame-size/pixel-format/config/error metadata, buffer-size helpers, QR-friendly QQVGA grayscale config, and GC0308 SCCB probe/configuration helpers.
- Added `CoreS3CameraResources`, `CoreS3Camera`, and `CoreS3::init_camera(...)` for the M5Stack CoreS3 camera pin map, internal-I2C SCCB ownership, ESP-HAL `LCD_CAM`, DMA channel 0, and bounded DMA capture lifecycle.
- Corrected `pins::CameraPins::GC0308` to match M5Stack's CoreS3 UserDemo mapping.
- Added Espressif GC0308 default register initialization plus QQVGA RGB565/grayscale configuration support; larger base sizes and JPEG remain rejected until hardware-validated.
- Added `DigitalZoom::{X1,X2,X4}` for centered GC0308 sensor-crop digital zoom plus `CoreS3Camera::set_zoom(...)`.
- Added `examples/camera_capture` as a live LCD preview demo with left-side preview, right-side touch zoom controls, sensor-crop zoom, and repeated DMA frame capture.

## [0.4.4] - 2026-09-07

- Added a CoreS3-specific shared LCD `SpiDevice` so LCD transactions force TF-card CS high, switch GPIO35 to LCD D/C output only while LCD CS is active, and restore the SD/MISO-safe idle state afterward.
- Centralized TF-card CS ownership in `CoreS3SharedSpiParts` so LCD and SD access share one BSP-controlled SPI2/GPIO35 coordinator.
- Restored GPIO35's ESP32-S3 GPIO matrix role between LCD D/C output and SPI2 MISO using minimal documented ROM matrix calls, matching M5GFX's CoreS3 `cs_control()` behavior.
- Kept SD transactions SD/MISO-safe across LCD traffic while preserving the v0.4.2 SD-before-LCD acquisition sequence and CMD0 CS framing.
- Added pure host tests for CoreS3 shared-SPI invariants and SD command-framing state.
- Added `examples/display_sd_coexist` for real hardware validation of alternating LCD updates and raw SD read/write/readback while the LCD remains initialized.

## [0.4.3] - 2026-09-04

- Added `Axp2101::battery_level_percent()` using AXP2101 register `0xA4`, matching M5Unified's CoreS3 battery-level path.
- Updated `Axp2101::status()` to prefer the AXP2101 gauge SOC when valid and fall back to voltage-derived percentage only as an estimate.
- Added non-breaking `BatteryStatus` fields: `percentage_estimated`, `state_of_charge`, and `battery_present`.
- Added dedicated `Axp2101::charge_state()`, `external_power()`, and `battery_present()` helpers backed by AXP2101 status registers `0x01` and `0x00`.
- Added pure AXP2101 decode helpers and host tests for SOC, charge state, external power, and battery presence decoding.

## [0.4.2] - 2026-09-04

- Fixed CoreS3 TF-card acquisition for cards inserted before flashing, cold boot, or reset by keeping TF-card CS asserted across `embedded-sdmmc` CMD0 command writes and one-byte R1 response polls.
- Added `CoreS3SharedSdDevice::prepare_for_card_acquire()` to release GPIO35 as pulled-up MISO input, apply SPI mode 0 at 400 kHz, hold TF-card CS high, and send at least 80 idle clocks before SD acquisition.
- Added split shared-SPI bring-up helpers: `CoreS3InternalI2cResources`, `CoreS3::init_internal_i2c(...)`, `CoreS3::init_core_s3_power(...)`, `CoreS3DisplayOnPoweredSharedSpiResources`, and `CoreS3::init_display_on_powered_shared_spi(...)`.
- Added `CoreS3::power_cycle_tf_card_rail(...)` for AXP2101 ALDO4 read-modify-write power cycling with hardware-validated off/on delays.
- Updated `examples/sd_block_probe` and downstream validation to initialize/probe SD before LCD SPI traffic.

## [0.4.1] - 2026-09-03

- Fixed CoreS3 shared LCD/TF-card SPI initialization to configure GPIO35 as SPI MISO for real SD reads.
- Added a CoreS3-specific shared SD `SpiDevice` that disables the GPIO35 LCD D/C output driver during TF-card transactions and restores it afterward, keeping downstream `embedded-sdmmc::SdCard::num_bytes()` usage safe and unchanged.
- Added `examples/sd_block_probe` to distinguish AW9523B card-detect from a real SD block-device capacity probe.
- Documented the M5Stack official PinMap source for GPIO35 LCD D/C and TF-card MISO sharing.

## [0.4.0] - 2026-09-03

- Pinned the ESP32-S3/CoreS3 path to the downstream-compatible `esp-hal = "=1.1.2"` dependency family.
- Added shared SPI resource APIs for composing display and TF-card users on the CoreS3 SPI2 signal group.
- Added SD-card parts compatible with `embedded-hal 1.0` `SpiDevice` and optional `embedded-sdmmc` conversion.
- Added Gateway H2 OpenThread/Spinel-facing transport traits and bounded Spinel HDLC-lite encode/decode helpers without adding Matter/Thread protocol stacks to the BSP.
- Added a minimal downstream-style validation crate for plain Cargo `xtensa-esp32s3-none-elf` builds.

## [0.3.0] - 2026-09-01

- Bumped the crate and workspace dependency to `0.3.0`.
- Added AXP2101 PMIC helpers, richer `BatteryStatus`, voltage-based percentage estimation, low-battery thresholds, and voltage smoothing.
- Added AW9523B I/O expander support for CoreS3 display/power control paths.
- Added FT6336U touch support with gestures, down/up/move events, hit testing, and rotation-aware coordinate mapping.
- Added BMI270 accelerometer/gyroscope helpers with configuration, calibration offsets, raw reads, and motion detection.
- Added BMM150 magnetometer helpers with hard-iron offset support and heading helper.
- Added BM8563 RTC helpers with `no_std` date/time types, alarm configuration, and timer metadata.
- Added ES7210 microphone ADC and AW88298 speaker amplifier configuration helpers while keeping I2S DMA in application/HAL code.
- Added lightweight `embedded-graphics` widgets: label, button, toggle, slider, progress bar, battery indicator, status bar, and menu.
- Added Gateway H2 request/response/event framing utilities without implementing Matter, Thread, Zigbee, OpenThread, or Spinel protocols.
- Added hardware smoke-test example crates for display widgets, touch, battery, IMU, compass, RTC, audio init, Gateway H2 transport, and full-board overview.
- Documented v0.3 migration notes and the BSP/application boundary.

## [0.2.0] - 2026-09-01

- Added crate-owned CoreS3 display bring-up using ESP-HAL resources.
- Added CoreS3 AXP2101/AW9523B display power, reset, and backlight initialization.
- Added an RGB565 ILI9342-compatible display driver and validation screens.
- Added smooth dirty-region sprite updates with region blitting and `flush_dirty_at`.
- Added example firmware that visibly validates display, dirty regions, dual-core execution, and Gateway H2 setup.
- Configured `cargo-embed` JTAG flashing/running through the ESP target runner.
- Added Gateway H2 metadata and crate-owned UART bring-up for the CoreS3-to-H2 host link.
- Added Matter-over-Thread configuration scaffolding for Gateway H2 consumer applications.
- Documented that concrete Matter servers, endpoints, persistence, Thread joining, and Home Assistant behavior belong in consumer firmware.

## [0.1.0] - 2026-09-01

- Initial CoreS3 BSP scaffold.
- Added board metadata and pin/device maps.
- Added display constants and initial dirty-region sprite support.
- Added power/battery status types ready for AXP2101 integration.
- Added Gateway H2 feature gate and metadata scaffold.
- Added example firmware crates and CI/release automation.
