# Boot files and microcode on the Services 11 disks

The Services 11.0 disks carry code that is not Mesa: microcode for the 8000's central processor and programs for its 8085
I/O processor. Drongo has no counterpart for any of it, because it runs on no Xerox hardware. The counterpart is Dunnock's
8010, so each file was disassembled and checked against what that machine implements.

## The files

A `.db` file is a list of blocks: microinstructions with their control store address, 8085 bytes with their memory address,
the tasks' first addresses and an end block with a checksum.

| File | What it is | Microinstructions | 8085 bytes |
|---|---|---|---|
| `SAx000Initial.db` | first microcode from an SA1000, SA4000 or Quantum disk: reads the germ and the Mesa microcode | 1127 | 0 |
| `TridentInitial.db` | the same from a Trident disk | 1286 | 0 |
| `RavenMesa.db` | Mesa microcode of a server with a laser printer | 3735 | 11096 |
| `TridentRavenMesa.db` | the same with Trident disks (Services 11.2) | 3915 | 11096, the same as in `RavenMesa.db` |
| `MultiportMesa.db` | Mesa microcode of a communication server with the multiport board | 3890 | 5831 |
| diagnostics, page 151 | first microcode from a floppy | 455 | 449 |
| diagnostics, page 800 | Mesa microcode of the diagnostics | 3964 | 11096, the same as in `RavenMesa.db` |
| diagnostics, page 752 | the same for the 7.0 disk | 3942 | 11182 |
| `MoonBoot.db` | the boot diagnostics, ten overlays of 8085 code | 0 | 10 overlays |

`MoonBoot.db` is the same file in 11.0 and 11.2. The 7.0 diagnostics disk has an older one, whose overlays 1 and 8 are
15 bytes shorter.

The diagnostics disk starts with an index (page 32: a mark, then page, length and type of each part), the germ on page 34
and the program on page 159. Page 121 is a header with a leftover piece of an older Mesa microcode. The germs and the boot
loaders are in the ledgers `services110-*` under [functions](functions/README.md).

## What they use, and what Dunnock has

Every function field of every microinstruction above was listed and looked up in Dunnock's central processor; every 8085
`IN` and `OUT` was looked up in its I/O processor.

| Hardware | Used by | In Dunnock |
|---|---|---|
| disk, display, Ethernet, laser printer and memory functions | all | yes |
| `<-TStatus`, `TAddr<-` (option board) | `TAddr<-` in `MultiportMesa.db`; one `<-TStatus` in each Mesa microcode, without effect when there is no board | no |
| I/O processor ports, except the two below | all | yes |
| ports 80 to 83 (debugging line to an Alto and its keyset) | read only when a flag is set that the code itself never sets | no, never reached |
| ports C0 to C3, CE, CF (multiport board) | `MultiportMesa.db` and the board's test in `MoonBoot.db` overlay 8 | no; reads as "no board" and the test passes |

So the only hardware these disks can drive that Dunnock lacks is the **multiport board**, the extra RS232C lines of an 8000
communication server.

## What was run

- `MoonBoot.db`'s diagnostics pass on an SA1004, an SA4008 and a Q2040.
- Rigid Disk Diagnostics 8.0 formats and checks 10, 29, 42 and 80 MB disks.
- Services 11.0's installer writes its three system disks on an empty 29 MB disk, and the 8010 starts from it: the boot PROM,
  `SAx000Initial.db`, the Mesa microcode, the germ and the boot file, up to "Normal startup?" at MP 8000. Its software
  options were not entered, so its services were not run.
