# The audit against the real Services code

Drongo is checked against the code of Xerox's own servers: Services 11.0 and 11.2, SDS 12 and SDS 14. SDS wins where they
disagree, then Services 11, then the PARC archive and the manuals. What was found is in these places:

| File | What it holds |
|---|---|
| [../COVERAGE.md](../COVERAGE.md) | every service, program and command: what the original does and what Drongo does |
| [functions](functions/README.md) | every function of the four releases, XDE 5.0's Adobe Service and GVX's own printing, one line each, with a verdict |
| [workstation-clock.md](workstation-clock.md) | every time that goes to or comes from a workstation, and how its Clock Offset moves it |
| [GAPS.md](GAPS.md) | what Drongo does not have |
| [services11-boot-files.md](services11-boot-files.md) | the microcode and I/O processor code on the Services 11 disks, against Dunnock's 8010 |
| [filing.md](filing.md) | the SDS file servers, procedure by procedure |
| [mail-interserver.md](mail-interserver.md) | how Mail Services pass mail to each other |
| [gv23-sources.md](gv23-sources.md) | the GlobalView 2.3 sources, module by module |
| [gvds.md](gvds.md) | how to decompile and read the SDS GVDS applications |
| [its.md](its.md) | the Interactive Terminal Service against ITS 10.0 |
| [services5.md](services5.md) | the protocols of Services 5.0 against those of Services 11 and Drongo |
| [rbs.md](rbs.md) | the Remote Batch Service, from the manuals |

## Rules

- A difference from the original is fixed with a test that fails without the fix, or recorded with its reason.
- Older clients and servers keep working: Filing 2 to 4, older Clearinghouse property numbers, Authentication 1, what
  Services 5.0 speaks. Where old and new cannot both be served, the new stays.
- Software options and their licensing keys are out of scope.
- Organization passwords are never implemented. SDS 14's Add Domain asks for one derived from the organization's name;
  Drongo does not ask for, derive, set or check any.

Not copied from SDS on purpose:

- the file server's master key: a simple verifier of the one word 0x0F0F makes anyone a local administrator;
- a filter of type `none` that is TRUE for every file;
- List going past its count when the depth is more than 1;
- ChangeControls setting the timeout although the lock it was given is invalid;
- waiting three seconds between tries for a lock.

## What cannot be checked

No code survives for 850/860 Memorywriter documents, formatting in the Formatting Print Service, the X.25 driver and
packet layer, or the Remote Batch Service. Those follow the manuals, as do the Internetwork
Routing Service's X.25 commands; its router has code (`INRImpl`).

SNA has code in Services 11.2 (`SNA*Impl` in RS232CCommon) that was read, but no counterpart in Drongo, where a TN3270
server answers instead. No Xerox X.400 gateway could be run: Drongo's was tested with ISODE and PP.

## Sources

- Services 11.2: bitsavers `bits/Xerox/Services/Services_11.2_imd.zip`, disassembled with mesatools (`mesatools info`,
  `mesatools dis`).
- SDS 14 and GVX: bitsavers `bits/Xerox/XSoft/GVX/`. The UNIX file server is `p10.v5` and `p10.v4`, with `fsadm5`; for
  Ghidra its SPARC `unimp` words are patched to `nop` first. The GVDS applications: [gvds.md](gvds.md).
- SDS 12: the UNIX programs are SunOS a.out, which `tools/aout2elf.py` turns into ELF. Two are stripped;
  `tools/fsadmin5-sds12.names` and `tools/p3.v3-sds12.names` give their procedures' names.
- PARC archive Courier definitions (`.cr`): Inbasket2, MailTransport5, MailFormat3, Filing5, Printing3, CHOps3, CHACLOps1,
  Authentication2, Time2, Adobe2.
- GlobalView 2.3 Mesa sources: private. Describe behaviour, quote nothing.

## Reading tips

- Services 11.2 has no symbols: a procedure is `Module.N`, an imported item is a slot. Find the module in SDS 14, which
  has names, then confirm in the 11.2 code. `tools/mesa-pseudo.py` makes the listing readable.
- GVX describes Courier types with a record of procedures, by byte offset: +8 site, +0x10 CARDINAL, +0x18 enumeration,
  +0x1c LONG CARDINAL, +0x24 BOOLEAN, +0x28 record, +0x2c choice tag, +0x38 bytes, +0x3c sequence, +0x44 disjoint data.
- Interface item k is at offset 4k + 16 of an interface record.
- The Clearinghouse's internal result codes are Courier problems by range: 1-5 and 70 CallError, 10-16 ArgumentError,
  20-21 PropertyError, 30-33 UpdateError, 50 WrongServer, 60-65 AuthenticationError.
- A Mesa GMT is a Xerox time in seconds; 0x7E059280 is 1968-01-01.
