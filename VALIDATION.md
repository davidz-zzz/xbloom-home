# Standalone Mode Select validation

Local observations on Apple Silicon, macOS 15.7.7, Rust 1.100.1.

| Check | Result | Evidence or next check |
| --- | --- | --- |
| Application endpoint | Pass | Unit test verifies one application type 0x0027 and only Descriptor + Mode Select on endpoint 1. |
| Local mode handling | Pass | rs-matter handler readback for BOLD, repeated BOLD, Peach, ML Standard. Invalid mode 99 rejected with selection unchanged. |
| Startup | Pass | Initial ML Standard, setup code and QR rendered locally. |
| Discovery on the same Mac | Pass | One new Bonjour instance. DNS-SD TXT included DT=39 and CM=1. |
| Apple Home accessory entry | Observed | After adding the prototype, Apple Home showed xBloom Home. OS version and any pairing warnings were not recorded. |
| Single usable tile | Fail | The visible tile displayed “不支持” (Unsupported) with a generic home icon. No recipe selector was visible. |
| Controller selection and readback | Blocked | No BOLD or Peach selection from Apple Home was demonstrated. |

## Conclusion for prototype e82d7bf

Run the standalone device, add it to Apple Home and inspect the accessory tile.
The simulator was still listening on UDP 5540 when checked. A local listener and a visible tile do not prove end-to-end connectivity.
The observed UI fails the single usable entry requirement for this configuration.
This does not establish the cause or imply that all controllers or OS versions behave the same way.
No alternate device type was tested.

## Experiment 2 — xBloom Plug (0.2.0)

The same three modes are now an extra server cluster on one On/Off Plug-in Unit endpoint. The old standalone entry is not reused. No physical device is connected.

- Local tests passed for endpoint metadata, mode readback, invalid values and isolated virtual switch state.
- A local Bonjour browse found one new commissionable instance with DT=266 (0x010A), CM=1. Startup rendered a setup code and QR.
- Apple Home displayed one visible xBloom Plug tile with an outlet icon and an Off state. This confirms outlet recognition. The overview does not show a recipe picker.
- With power off, the accessory control screen showed only the outlet toggle and settings. No recipe names or mode picker were visible.
- With power on, the control screen still showed only the outlet toggle and settings. The visible settings showed the outlet category and an uncertified accessory warning, with no recipe controls.

**Result: single-tile recipe selection failed in this test.** Apple Home displayed both power states but offered no visible picker in either. Selection and readback through Apple Home could not be tested. The warning alone does not establish why the picker was absent. The screenshots do not establish whether the controller read SupportedModes.

## Experiment 3 — xBloom Oven (0.3.0)

A separate Oven device with a single child cabinet uses Oven Mode instead of generic Mode Select. See the [recipe/tag matrix](README.md#what-to-verify).

- Four local tests passed: endpoint and cluster metadata, recipe/tag mapping, selection readback including invalid input, and invalid temperature rejection.
- Local Bonjour check: one fresh commissionable advertisement with DT=123 and CM=1. The setup code and QR were generated.
- Pending on iPhone: discovery, pairing, tile count, custom labels vs localized standard names, and round-trip selection. No Apple Home compatibility claim yet.
