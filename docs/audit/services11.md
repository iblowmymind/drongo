# Services 11.2: what the code says

The Services 11.2 configurations on the partial floppy set (`DistSvcConfig`, `ServicesBaseConfig` and others) carry no symbols: modules are named, but procedures are entry numbers and imported items are interface slots (`CH[27]`, `Courier[9]`). What can be read reliably without names is what each module's main body sets (constants, times, limits) and the arithmetic around them. Listings come from `mesatools dis`; `tools/raises.py` (outside the repo, in the container's tools) lists every SIGNAL/ERROR site with the link and literals before it.

## Authentication

- `AuthRecipientImpl` (ServicesBaseConfig), the side that checks strong credentials a server is given: its main body sets a global to 600. The check takes |now - verifier time|; within 600 s it passes. Beyond: more than 0x2A300 s (two days) either way, or ahead of the server, raises AuthInitiator's error with 1 (verifierInvalid); behind, with 2 (verifierExpired). Drongo follows this (`authentication::Freshness::Around`).
- `AuthServerOpsImpl` entry 10 (GetStrongCredentials) makes the expiration time now + AuthInternal's lifetime. `AuthInternalImpl`'s main body stores 0x15180 (86400 s, one day) in the global exported for it. Drongo's credentials last a day.

## Mail Service queue (`MSQueueReaderImpl`)

- Main body: globals of 14400 s (4 h), 86400 s (1 day), 129600 s (36 h), 172800 s (2 days) and 600 s (10 min).
- Entry 16 picks one of the first four by a two-bit field of a queued message (0: 4 h, 1: 1 day, 2: 36 h, 3: 2 days), adds it to the message's time, and compares with now: a message's time limit in the queue by its class. Which field this is (likely the kind of delivery) needs the interfaces.
- Entry 6, the queue reader's loop, wakes every 600 s.

## Clearinghouse

- `CHServerDispatcher` entry 5 dispatches the Clearinghouse program's procedures through a 44-way jump.
- Main-body constants worth following: `CHAntiEntropyImpl` 1800 s and 300 s, `CHLogImpl` 1800, `CHMailer` 300 and 480, `CHTimeImpl` 480 and 2400, `CHIsMemberClosureImpl` 150, 12 and 50 (likely cache and recursion limits), `CHPolicyImpl` 0x5160.
- The Clearinghouse's own errors are not raised at single SIGNAL sites with literals (none of `CHProtocol`'s slots shows up in `tools/raises.py`), so mapping each procedure's errors needs a pseudo-decompiler and the CH interfaces' item order. Not done yet.
