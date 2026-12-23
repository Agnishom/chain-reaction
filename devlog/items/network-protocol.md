+++
title = "Design the network protocol"
kind = "task"
status = "done"
depends_on = ["engine-rules"]
+++

# Design the network protocol

Messages carry the game's setup and history (with redundancy), and the receiver validates them
with the engine. See the preamble's networked play guidelines.

**Done (2026-12-23).** The owner decided the topology (the host is the hub) and the seats ("here"
or open). The protocol is in `crates/protocol` (pure, sans-IO, with property tests) and its iroh
transport in `crates/net` (tested locally, without relays); the design is in
[docs/design/online.md](../../docs/design/online.md).
