# xBloom Home

Can Apple Home show a named recipe selector on **one tile**? This macOS prototype publishes an On/Off Plug-in Unit with a Mode Select cluster over IP. It has no Bluetooth client, brew commands, cloud account or Home Assistant dependency. Independent experiment, unaffiliated with xBloom or Apple.

## Run locally

Install Apple's command line tools and Rust (e.g. `brew install rust`). Use a trusted test LAN with IPv6 and multicast enabled. Keep the iPhone and Mac on the same network.

```sh
cargo test --locked
cargo run --locked
```

Keep Terminal open. Allow local network access if macOS asks. In Apple Home on iPhone choose **+ → Add Accessory**. Scan the Terminal QR or choose More Options and enter the displayed numeric code. Only pair your own test accessory. This uses rs-matter development attestation, not production credentials. A controller may warn or refuse it. Never publish pairing output or raw logs.

## What to verify

Endpoint 0 is the Matter root. Endpoint 1 declares only On/Off Plug-in Unit (0x010A) with Descriptor, Identify, Groups, On/Off and Mode Select (0x0050). The virtual switch is independent of the recipe. ML Standard (0), BOLD (1) and Peach (2) are simulated labels. Choosing a mode only changes the selection.

1. Record macOS and iOS versions. Check discovery and commissioning separately.
2. Count the tiles for this device. Test power, then open the accessory details and check for all three labels.
3. Choose BOLD. Check that Terminal reports BOLD. Reopen the tile and confirm it still shows BOLD. Repeat with Peach.
4. Record the last successful step and exact symptom in [the test record](VALIDATION.md). Multiple tiles, missing controls or incorrect readback fail the UI requirement. A discovery error alone does not establish a UI limitation.

Apple documents a [Mode Select API](https://developer.apple.com/documentation/matter/mtrclustermodeselect). That does not guarantee a picker in the Home app. The previous standalone experiment showed an unsupported tile. Pair **xBloom Plug** separately on UDP 5541. The previous device and its pairing data are untouched. A working power switch alone does not count as a successful picker.

## Local data and reset

Control-C stops the process. The stack persists pairing state under
`~/Library/Application Support/xbloom-home/plug-v1`. An unpaired restart generates a fresh setup code. If the commissioning window closes, restart. To reset after pairing, remove this accessory in Apple Home first, stop the process and move that directory to a private backup. Do not run multiple instances.

## License

Original code is available under [MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE).
The Matter implementation and reference examples are from [Project CHIP rs-matter](https://github.com/project-chip/rs-matter/tree/a6785099f09055d57bb6185b69c4f67f34b3daf3), copyright Project CHIP Authors, Apache-2.0. Dependencies retain their own licenses.
