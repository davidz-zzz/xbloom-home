# xBloom Home

Can Apple Home show a named recipe selector on **one tile**? This macOS prototype publishes a virtual Matter oven with a single temperature-controlled cabinet over IP. It has no Bluetooth client, brew commands, cloud account or Home Assistant dependency. Independent experiment, unaffiliated with xBloom or Apple.

## Run locally

Install Apple's command line tools and Rust (e.g. `brew install rust`). Use a trusted test LAN with IPv6 and multicast enabled. Keep the iPhone and Mac on the same network.

```sh
cargo test --locked
cargo run --locked
```

Keep Terminal open. Allow local network access if macOS asks. In Apple Home on iPhone choose **+ → Add Accessory**. Scan the Terminal QR or choose More Options and enter the displayed numeric code. Only pair your own test accessory. This uses rs-matter development attestation, not production credentials. A controller may warn or refuse it. Never publish pairing output or raw logs.

## What to verify

Pair **xBloom Oven** (UDP 5542) separately. Endpoint 1 is an Oven (0x007B) whose PartsList includes endpoint 2, a Temperature Controlled Cabinet (0x0071). Its Oven Mode (0x0049) uses these deliberately different labels and tags:

| Mode | Recipe label | Standard tag |
| --- | --- | --- |
| 0 | ML Standard | Bake |
| 1 | BOLD | Convection |
| 2 | Peach | Grill |

The cavity also implements simulated Temperature Control (40–100 °C, initially 93 °C) and Oven Cavity Operational State (start/stop). Choosing a recipe never starts a cycle. All effects are local to the simulator.

1. Record the OS versions and whether the Home app discovers and pairs the accessory.
2. Count the tiles and open the controls. Distinguish custom recipe labels from localized standard cooking modes. An unsupported tile or a missing selector is a separate outcome.
3. If available, choose BOLD. Verify the selection in Terminal and reopen the card to check readback. Repeat with Peach.
4. Log the observed behavior in [the test record](VALIDATION.md). An [Oven Mode API](https://developer.apple.com/documentation/matter/mtrclusterovenmode) does not guarantee a picker in Apple Home.

## Local data and reset

Control-C stops the process. The stack persists pairing state under
`~/Library/Application Support/xbloom-home/oven-v1`. An unpaired restart generates a fresh setup code. If the commissioning window closes, restart. To reset after pairing, remove this accessory in Apple Home first, stop the process and move that directory to a private backup. Do not run multiple instances.

## License

Original code is available under [MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE).
The Matter implementation and reference examples are from [Project CHIP rs-matter](https://github.com/project-chip/rs-matter/tree/a6785099f09055d57bb6185b69c4f67f34b3daf3), copyright Project CHIP Authors, Apache-2.0. Dependencies retain their own licenses.
