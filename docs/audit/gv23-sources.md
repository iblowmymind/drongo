# GlobalView 2.3 sources, module by module

Compared with Drongo on 2026-12-23. The sources are the workstation's side of the services, and the Interpress
interpreter of Xerox's print software, later than the one in SDS 14. They are private: describe behaviour, quote nothing.

"Compared" here means that a module was read from end to end with Drongo's code for it open. It is not the bar of the
function ledgers in [functions](functions), which judge each function under a note of its own, so none of this is
counted there. Procedures are counted by a script that finds named procedures in the source. The set has about 8,300 in
the folders that have to do with services, networks or printing.

Where sources disagree SDS wins. Apart from the tests named below, "the same" is by reading.

## Compared

| Modules | Procedures | Drongo | Result |
|---|---|---|---|
| BountyPRINTFX/IPInterpreter: `IPImageImpl`, `IPVectorImpl`, `IPExecImpl`, `IPMasterImpl`, `IPBaseImpl`, `IPTypefaceImpl`, `IPXeroxCompressedImpl`, `IPStackImpl`, `IPInstructionsOpsImpl`, `IPImagerImpl`, `IPInstructionsImpl`, `IPTypesImpl`, `IPSkeletonImpl`, `IPRealImpl`, `IPXeroxPackedImpl`, `IPInstructionsPrivateImpl`, `IPFindOperatorImpl`, `IPApplyImpl` | 554 of the folder's 568 | `src/print/interpress` | 13 differences fixed, below |
| BountyPRINTFX/Imager: `ImagerImpl`, `ImagerColorImpl`, `ImagerStateImpl`, `ImagerStrokeAImpl`, `ImagerStrokeBImpl`, `ImagerPathImpl` | 317 of 1,751 | `path.rs`, `raster.rs`, `color.rs` | 1 fixed, below |
| AServices, the Filing, printing and authentication clients | 403 | `src/xns`: `filing`, `courier.rs`, `printing.rs`, `authentication.rs` | 1 fixed: attributes given back in their own length |
| RemotePrinting | 65 | `src/xns/printing.rs` and `src/print` | the same |
| WSTool and AMesa `WSInfoClientImpl` | 13 | `src/xns/wsinfo.rs` | the same |
| Temp `SetTimeImpl` | 2 | the Time Service | the same |

## Read in part

- Imager: `ImagerPixelArrayImpl`, `ImagerTransformationImpl`, `ImagerPenImpl`, `ImagerRasterShowImpl`, `ImagerTypefaceImpl`
  and the two typeface formats' modules, for what the interpreter asks of them.
- DecomposerUpperLevel and DecomposerClient: `DecomposeIPImpl`, `LPDecomposerImpl`, `LPMediumImpl`, `IPErrorImpl`,
  `MediumUtilitiesImpl`, `RenderingCodeImpl`, most of `EnvironmentFINDOPERATORsImpl`, the start of `IPErrorPageImpl`.
- APilot: the Courier, Packet Exchange, socket and bulk data modules. Constants and exchange types are the same.
- DFFiles' Librarian client, NSFileList and the desktop's file windows: the calls they make and the errors they count on.
  Drongo has them all.
- `FileOpsAImpl`, `FileOpsBImpl` and `FileOpsCImpl`: the source of modules already compared by number in
  [services11-server](functions/services11-server.tsv).

## Left out

- The rest of the Imager (samplers, scan converters, bitmaps, file packages), FontController, FontLoader and
  DecomposerUtilities: how one printer's hardware is fed. CES (color) was not read; `color.rs` follows Cedar 10 and GVX.
- PS, the PostScript interpreter.
- DFetch (its own Courier program, 70, inside Xerox), GDIPrint, GDIPrintClient, PCPSPrint, UXPrint, BasicPrintingFX,
  FileAccess, HTTP, FTPServer, AArpa, the Sources file server, CvPDF, CvComSoft, CvJIS, AMDI and MSLink: searched for
  service calls. Apart from DFetch they make none beyond NSFile's.
- The Mail Service, Clearinghouse server and Gateway protocols: not in the set.

## What was fixed

Tests are in `src/print/interpress/tests.rs`, `job/tests.rs` and `src/xns/filing/tests.rs`.

1. MASKTRAPEZOIDX and MASKTRAPEZOIDY drew the wrong figure.
2. A misspelled identifier ended the page; it is a warning.
3. So did a rational of an odd length.
4. A comment's continuation was added to the token before the comment.
5. A preamble may leave its frame on the stack.
6. A pixel array with the wrong number of samples is a warning.
7. MASKFILLPARITY, SHOWBACKWARD and ALTERNATEMETRICS were unknown.
8. A font's referenceX and referenceY were ignored.
9. A character no font has is a box half an em wide, after the printer fonts' substitute.
10. A negative image shift is refused.
11. An outer content's medium and onSimplex hold over an inner one's.
12. A content instruction of the wrong kind is its default.
13. Compressed pictures whose first line is a change, or with an unusual header, are expanded.
14. A conic whose shape is not from 0 to 1 was drawn as if it were 0 or 1; it is a master error.
15. The File Service gave childrenUniquelyNamed, subtreeSizeLimit and ordering back with the words too many a client had sent.
16. A character printed as its font's own mark for a missing one is told in a warning, as one printed as a box is.
17. The Japanese fonts installed for Classic and Modern are joined to them: [COVERAGE](../COVERAGE.md), Printer fonts.

## Left different

- Three points in line: ARCTO draws the two lines the standard asks for; the source goes round a very large circle if the
  middle point is not between the others.
- Conics are drawn exactly, where the source uses cubics close to them.
- A file to insert that is missing in a page's body, and a division by zero, stay master errors.
- FINDCOLOR of an unknown name is black, not half gray.
- FINDOPERATOR's currentTime, the research names for rendering hints and CMY color, and the letter-spreading Fuji Xerox
  added to CORRECT in 1995 are not taken.
- Compressed pictures whose lines are not a multiple of 8 long are refused, and so is a preamble's frame that does not
  start at 0. An unusual Compressed header is put right without a warning.
- Fonts of Interpress 2.1: a missing character leaves nothing, and SHOWBACKWARD goes forward.
- Adaptive pictures are decoded by neither.
- Outline fonts in Xerox's ICF form are not read, so GVWin 2.3's TypeBank fonts can't be installed.
- A font named as one identifier with dots prints with the substitution font.
- Known paper sizes: GVWin 2.3 has no A10, so it numbers those after it one lower. Drongo keeps Printing 3's numbers.
