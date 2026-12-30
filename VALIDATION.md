# Standalone Mode Select validation

Local observations on Apple Silicon, macOS 15.7.7, Rust 1.100.1.

| Check | Result | Evidence or next check |
| --- | --- | --- |
| Application endpoint | Pass | Unit test verifies one application type 0x0027 and only Descriptor + Mode Select on endpoint 1. |
| Local mode handling | Pass | rs-matter handler readback for BOLD, repeated BOLD, Peach, ML Standard. Invalid mode 99 rejected with selection unchanged. |
| Startup | Pass | Initial ML Standard, setup code and QR rendered locally. |
| Discovery on the same Mac | Pass | One new Bonjour instance. DNS-SD TXT included DT=39 and CM=1. |
| iPhone discovery and pairing | Pending | Record iOS version, warnings and result separately. |
| Home tile | Pending | Count tiles, check visible labels, select BOLD, reopen, compare with Terminal. |
| State synchronization | Pending | Repeat with Peach. Note discrepancies between controller and simulator. |

These tests do not establish Apple Home compatibility. A local handler test does not exercise an over-the-air Matter command. If blocked, distinguish discovery, commissioning, device classification and missing UI. Record only sanitized symptoms. Stop here before considering any alternate device type.
