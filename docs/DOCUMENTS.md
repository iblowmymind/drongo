# Documents: what Drongo opens, draws and prints

Drongo is to open every kind of Star, ViewPoint and GlobalView document, read only, draw it pixel for pixel as the workstation does and make the Interpress the workstation would. This ledger shows what that covers, version by version, and what is left. A commit that adds or checks a cell updates it.

**Today: documents of every version from Star 5 on, books, spreadsheets, record files, canvases and ViewCards open, are drawn and are printed; what was compared with the real software, and what still differs, is counted below.** The renderer is a crate of its own, `documents/`. The web client and the Manager show what it draws, and the web client prints what it writes.

## How to read a cell

| Mark | Meaning |
|---|---|
| S | the software survives and we know where it is |
| (S) | not on that version's own disc, taken from the version before |
| M | a manual for it survives |
| R | Drongo reads and draws a part of it, listed below |
| D | Drongo draws it, compared pixel by pixel with that version's screen |
| P | Drongo prints it, compared with the Interpress that version makes |
| - | not in that version's product lists |
| n | named by that version, but no copy of the software is known |

S and M come from the product lists and the titles of the manuals below, not from running every module. A missing R, D or P means it is not done.

## Coverage

| | Star 5.2 | VP 1.0 | VP 2.0 | XWS 3.2 | GVWin 1.x | GVWin 2.1 | GVWin 2.2 | GVWin 2.3 | GVX 1.0 | GVX 2.x |
|---|---|---|---|---|---|---|---|---|---|---|
| **Kinds of file** | | | | | | | | | | |
| Document: text, styles, page layout | S R D P | M | S M R D P | S M R D P | S M R D P | S M | S M R D P | S R D | S M | S M R D P |
| Record file (Records, List Manager, List) | S | - | S M | S R D | S | S | (S) | - | S | S |
| Spreadsheet, Calc | S | M | S M | S R D P | S | S | (S) | S | S | S |
| Canvas (Free-Hand Drawing, Paint, Color Freehand) | - | - | S M | S | S M | S M | (S M) R D P | S | S M | S M |
| Book and Shared Book | - | - | S M | S | S | S | S R P | S | S | S |
| ViewCards, with Graphics and TableCard options | - | - | - | - | S | S | (S) R D P | - | S | S |
| DocuTeam project and organization charts | - | - | - | S D | - | - | - | - | - | - |
| Office Accessories calendar, Clock | - | - | S M | S | - | - | - | S | - | - |
| Mail note, cover sheet | S | - | S M | S | S | S | S | S | S | S |
| Interpress master | S | M | S M | S | S | S | S | S | S | S |
| **What a document can hold** | | | | | | | | | | |
| Tables, frames, fields and fill-in rules | S | M | S M | S M | S M R | S M | S M R | S | S M | S M |
| Basic graphics (Draw) | S | M | S M | S | S M R | S M | (S M) R | S | S M | S M |
| Charts (Data-Driven Graphics, Chart) | S | M | S M | S | S M R | S M | (S M) R | S | S M | S M |
| Advanced Business Graph and its extension | - | - | - | - | - | - | - | S | - | - |
| Equations | S | M | S M | S | S | S | (S) | S | S | S |
| Pro Illustrator | - | - | S M | S M | S R | S | (S) R | S | n | S |
| Chemical Illustrator | - | - | - | S | S | S | (S) R | - | - | S |
| Data Capture tables | S | M | S M | S | S | S | (S) | - | S | S |
| CUSP Buttons | S | - | S M | S | S | S | (S) R D P | S | S | S |
| Footnotes, table of contents, index (Long Document Options) | - | - | S M | S | S | S | (S) R | S | S | S |
| Integrated Financial Management exhibits | - | - | S M | - | - | - | - | - | - | - |
| Raster and CGM pictures brought in | - | - | - | S | S | S | (S) R D P | S | S | S |
| Database Access tables | - | - | - | - | - | S | S | - | - | S |
| Highlight and full color | - | - | - | S | S | S | S R | S | S | S |
| **Languages** | | | | | | | | | | |
| Japanese | n | - | S | - | S | S | (S) R D P | S R D | - | S |
| Chinese | n | - | S | - | S | S | (S) R D P | - | - | S |
| Vertical writing | - | - | - | - | S | S | (S) R D P | S R | S | S |
| Gaiji (characters made by the user) | - | - | - | - | - | - | - | S | - | - |
| Arabic, Hebrew | - | - | S | - | S | S | (S) R D P | - | S | S |
| European, Extended Latin and Cyrillic text | n | - | S | - | S | S | (S) | - | S | S |
| Hyphenation of each language | S | - | S M | S | S | S | (S) R D P | S | S | S |

Read with the document rather than on their own: styles, headings, page numbers, revision marks and structure (Document Editor, Write), and object links (Object Linker, GVX 2.x; OLE, GVWin).

These modules never change what a stored document shows, so they have no row: spelling checkers, lexicons and thesauruses, keyboards, keyboard accelerators, terminal emulations, file transfer, printer drivers, PC emulation, office tools and remote administration. File conversions (860, WordStar, Wang, DCA, DIF, Lotus, VisiCalc, WordPerfect, RTF, Interleaf, ODA, MDI, XIF, CGM, IGES, HPGL) make ordinary documents, spreadsheets, record files and illustrations: what they make is covered by those rows.

## What was compared with the real screen

GVWin 2.2 without the document's structure, pixel by pixel and with colors; the 4 pixels along the paper's edge are left out.

| Page | What is on it | Pixels that differ |
|---|---|---|
| A report's outlook, page 1 | headings, justified text, a table with a heading row, aligned columns and rows, a caption | 0 of 484,704 |
| The same, page 2 | hyphenated and justified text, headings in color, a page number | 0 of 484,704 |
| A report's summary, pages 1 to 3 | a table with money, a line chart, a footnote and its number, a paragraph going on in a second block | 0 of 484,704 on each |
| Chapters 2 to 6 of the report, 17 pages | bar, line and pie charts, sketches, tables, footnotes, text that runs on from page to page, words divided between pages | 0 of 484,704 on 14 pages, among them the one with an equation, 1 to 3 on three |
| Text 1 | 35 mixes of raised, lowered, underlined, struck and slanted text | 0 of 484,704 |
| Small 1, Small 2 | raised and lowered text in every size | 0 of 484,704 |
| Align 1, Lines 9, Hyphens 1 | alignment, justifying, margins, spaces and line heights of paragraphs, hyphenation | 0 of 484,704 on each |
| Tabs 1 to 4 | left, centered, right and decimal tabs, and the default ones | 0 of 484,704 on each |
| Faces 2, Width 1 | typefaces, letter widths and weights | 0 of 484,704 on each |
| Colors 1, Colors 2, Palette 1 to 6 | 1,944 colors of text and highlights, shown as the nearest of the screen's 192 | 0 of 484,704 on each |
| Characters in codes | field marks, control codes | 98 of 484,704, one page mark |
| Accents 1 | every accent over every letter | 0 of 484,704 |
| Faces 1 | typefaces | 0 of 484,704 |
| Lines 1 | level and upright lines: every width, style and end | 0 of 484,704 |
| Rectangles | every width, style, gray, texture and color | 0 of 484,704 |
| Points | every size and style | 0 of 484,704 |
| Slices | pieces of pies, whole circles, hollow and filled | 0 of 484,704 |
| Line ends | arrows, rounds and squares on lines in every direction | 0 of 484,704 |
| Triangles | every width, style and gray | 0 of 484,704 |
| Curves | sharp and flat, every style and end | 0 of 484,704 |
| Ellipses | circles and ellipses, every width, style and gray | 0 of 484,704 |
| Fills | colored grays, and textures over them, in every shape | 0 of 484,704 |
| Lines 2 | 144 slanted solid lines | 0 of 484,704 |
| Lines 3 | slanted dashed, dotted, broken and double lines | 0 of 484,704 |
| Japanese, 2 pages | kana, kanji and English in Classic and Modern, every alignment and justified | 0 of 969,408 |
| Hebrew, 2 pages | words, numbers, brackets and English among each other, both directions | 0 of 969,408 |
| Arabic, 2 pages | joined letters, numbers and English among each other, both directions | 0 of 969,408 |
| Right to left, 3 pages | tabs, every alignment and justified, Arabic and Hebrew with English | 0 of 1,454,112 |
| Words divided, 13 pages | every language that divides words, justified and not, three widths | 0 of 6,301,152 |
| Words divided, 23 pages | letters with accents, capitals, digits, hyphens, apostrophes, words longer than a line | 0 of 11,148,192 |
| Chinese, 5 pages | the sets that only the Chinese fonts have, with Japanese and English, sizes from 8 to 24 points | 0 of 2,423,520 |
| Vertical writing, 11 pages | Japanese and English from the top down: sizes from 8 to 24 points, every alignment, tabs, accents, punctuation, lines and colors | 0 of 5,331,744 |
| Arabic with vowel signs | signs over and under letters, in Classic and Modern | 0 of 484,704 |
| Borders, 27 pages | every style and width around text, graphics, tables and buttons, captions on every side | 0 of 12,632,638 |
| Paper sizes, 19 pages | ten sizes of paper from 2 by 3 to 22 by 22 inches, upright and on their side | 0 |
| Lines of tables, 8 pages | every style and width of the lines between rows, columns and headings, divided columns, a table's own border | 0 of 3,162,816 |

The pages from Text 1 on are test documents made for this check. `documents/src/tests/shapes.txt` keeps the workstation's own pixels of 15 of these shapes, and a test compares ours with them.

US English and Finnish words are divided as their lexicons say. Danish, Dutch, French, German, Italian, Norwegian, Portuguese, Spanish, Swedish and UK English have a program each instead, and `documents/src/hyphenation/` runs it as it is on the disc. Canadian English is divided as US English, and Canadian French, Japanese and the others are not divided at all, as in GVWin. Both kinds are found on the discs with the fonts and belong to the owner of the disc: none is part of Drongo. Compared with GVWin 2.2 alone.

Where the lines of a table cross, the one drawn last is on top, and a dotted line of one point clears what is below it, but not in ViewPoint. The 19 pages on other papers than US Letter print the same as in GVWin 2.2 in every operator and number too: a page at least as wide as it is high lies on its side.

The pages of borders and of tables' lines were made from Xerox's samples with other numbers for the lines, and were compared with GVWin 2.2 alone, as far as its window shows them.

Documents of GVWin 2.3 cannot be passed on, but 28 of a private disk were opened in GVWin 2.2 and compared with it on the screen and on paper, most of them in Japanese. On the screen 25 are the same in every pixel. In one a font is missing on the workstation we compared with, and the boxes in its place are a few pixels off inside drawings. One differs in 2 pixels. In the third GVWin spoils a color picture that is not shown in its own size: it takes every two neighboring columns in the wrong order, and we show them as they are. On paper the masters of 26 are the same in every operator and number; the other two set the width of a line, which changes nothing that is printed. Seven of them were printed in color too, and all seven masters are the same. Of 2,585 pages photographed in GVWin 2.3 itself 1,143 are the same in every pixel; most of the others show the document's structure or typefaces that only that workstation has, and not every one of them was looked into. There 16 of the display's colors are a little different from those of 2.2; we show those of 2.2.

What came out of it: color pictures in a frame are shown in the colors nearest to theirs, and printed in their own colors, or without colors black where they are less than half as light as white. Frames print white on paper without colors. A button that is out of use has dots all over it. What a revision took out is struck through in red and what it put in has two red lines under it, and both lines are black on paper. The dots of a grid, and of such a button, take the color beside the one they stand on in the display's table, and black where that table lacks it.

The documents of GVWin 1 were compared in GVWin 1.1 itself as well: all 510 pages are the same in every pixel, and all 217 masters in black and white and in color are the same in every operator and number. It differs from GVWin 2.2 in two things, and a document that GVWin 1 stored is shown and printed its way: the white between the dots of a gray lets what is below it through, which shows on ten of those pages, and a full line does not say how wide its spaces are but leaves that to the printer.

The documents of GVX 1 were compared in GVX 1.0.5 too, on SunOS 4.1.4 in QEMU. Of its 398 pages all but three are the same in every pixel. Two hold a typeface that GVX 1 lacks and shows as boxes, and on the third one line of a paragraph stands 9 pixels further left than the same line elsewhere, which is not followed. GVX 1 draws the white of a gray as GVWin 1 does.

The documents of XWS 3 were compared in XWS 3.2 on a 6085 too, all 865 pages of them, and 817 are the same in every pixel. Forty-five of the others need a typeface, US hyphenation, DocuTeam or equations, which that 6085 lacked; the diagrams of DocuTeam were compared on a second one that had it, as told below. On two pages a few slanted lines are bent where the window was painted in two parts after it was scrolled; other pages with the same bends lost them when they were painted at once. The last one was stored by GlobalView for X and is drawn its way: it differs in 25 pixels, in GVWin too, and is the one page of XWS in the table below that is not identical.

A document of XWS is shown its way. The line under text is right below the letters, and where it is longer than its block it goes on in the row below. The gray of an ellipse lets what is below it through, a square end of a curve is white, and a white line is black. In drawings of Pro Illustrator a small point keeps its color. The outline of an ellipse one pixel wide or high is shown.

What is kept beside a document has a number for the software that stored it: 1 for ViewPoint 1, 2 for ViewPoint 2, 4 and 5 for XWS 3, 6 for GVWin 1, 7 for GVX 1, 8 for GVWin 2.1 and 2.2, 9 for GVX 2. The Japanese GVWin 2.3 writes 6 and 7 again, but counts a point as 35 micas, as Star did.

## The sample documents that ship with the software

Every document on every floppy and disc that survives, 3,045 of them; many are on several discs, and 1,385 differ from each other. "Opened" means that every page draws without an error. "Compared" are those seen beside the real software: ViewPoint 2.0 on a 6085 for the documents of ViewPoint, GVX 2.3.3 for the documents of GVX, with nearly all of the page in view, and GVWin 2.2 for the others (1.1 too for those of GVWin 1), of whose pages it shows the upper left 688 by 950 pixels. "Identical" means that no pixel of what it shows differs, on any page. Those with pages wider than that were photographed again with the window over the whole screen: every page that GVWin draws is the same over its whole width.

| Came with | Different documents | Opened | Compared | Identical | Pages compared | Pages identical |
|---|---|---|---|---|---|---|
| VP 1.0.2 (training floppies) and other documents in ViewPoint 1's form | 194 | 194 | 194 | 194 | 571 | 571 |
| VP 2.0, with Pro Illustrator 2.0 | 184 | 184 | 184 | 180 | 937 | 932 |
| XWS 3.x | 333 | 333 | 332 | 331 | 864 | 863 |
| GVWin 1.x | 217 | 217 | 217 | 217 | 510 | 510 |
| GVWin 2.x | 172 | 172 | 172 | 172 | 417 | 417 |
| GVX 1.x | 197 | 197 | 197 | 197 | 398 | 398 |
| GVX 2.x | 88 | 88 | 88 | 88 | 238 | 238 |

ViewPoint's documents were photographed in ViewPoint 2.0 on a 6085 with its own fonts: all 1,508 pages, and all that its largest window shows of each. Those stored by ViewPoint 1 are all the same in every pixel. Of the others, five pages differ. Four are drawings of Pro Illustrator 2.0 with 2, 2, 10 and 42 single pixels where a slanted line runs exactly between two pixels. On the fifth, 9 pixels of the last row of a picture show under a dotted border. ViewPoint draws in ways of its own that are followed here: letters that begin left of their line's area show in the row above, underlines stand right below the letters, all lines of drawings are areas, small points keep their color, and gray ellipses let through what is below them. A document that names a typeface the workstation lacks is shown with another, so the fonts compared were those of the workstation that took the photograph.

Equations of ViewPoint 1's form take their largest signs from a font of ViewPoint that GVWin and GVX lack. With the fonts of those alone they are shown in the next smaller size.

GVWin has no DocuTeam and leaves its diagrams out. The 16 shipped documents that hold one were compared with a 6085-2 running XWS 3.2, on which the DocuTeam of the XGV-PC set was installed, and with all of the page in view: 15 are identical. The other one has a word in a typeface that this 6085 lacked; the rest of its page is identical. An organization chart made there for this comparison is identical in its main drawing area, its bar chart and its pie chart. Its line chart had axes but no line, and those are identical too. Not compared yet: a Gantt chart, and a line chart with a line.

GVX draws the drawings of Pro Illustrator in its own way, and a document that GVX stored is shown so: lines are drawn with a nib that makes them equally wide in every direction, colors are the nearest of 201 where GVWin shows grays, and patterns begin at the frame's corner. Every page that GVX showed, of all its samples, is the same in every pixel. GVX measures dashes by the size that the X server gives for its screen. We take 99 to an inch, which is what a screen of 1400 pixels and 356 millimeters gives.

### The same documents printed

Of our own 38 test documents 36 print the same in color, among them all with lines, fills, curves, slices, points, tabs, leaders, faces, colors and highlights. The other two hold accents without a letter behind them.

GVWin 2.2 prints each document to Drongo, in black and white and again with its Color Processing set to Color, and its masters are compared with ours: every operator and every number has to be the same. A page made higher than its paper by a long table comes out on several sheets, as there. Every accent over letters, in six fonts and ten sizes, two and three on one letter, raised, lowered, underlined and before what is no letter, was compared on four pages of our own: GVWin shows the same pixels and prints the same operators and numbers. Where an accent goes is in tables of the workstation's software, which are taken from its discs with the fonts. What still differs is DocuTeam's diagrams, which GVWin leaves empty and we print, and two masters that make the same page as ours: one leaves out a space at the end of a line, one gives a color and a place in the other order. GVX 2.3.3 printed 282 of its samples to Drongo. It has a way of its own to write a master: nothing is said of the document first, fonts are made in whole micas for every size and kept in 50 places, lines are not corrected, curves of a drawing become straight lines, and everything is cut at the drawing's frame in single precision. A document that GVX stored is printed so, and 281 of the masters are the same as ours in every operator and every number; the last is a document that GVWin stored, which prints as GVWin prints it, and is the same too when it is printed the other way. On paper 640 of the 641 pages are the same dot for dot, and that last one has no dot farther than 4 dots of 300 to an inch from ours. In color it writes drawings in another way again: curves stay curves, the printer cuts them at the frame, and each color is made once and kept among the fonts. 285 documents were printed so. The one that GVWin stored aside, 279 of 284 masters are the same in every operator and every number, and the other five differ in the last digits of a number in an arrow or an arc; every page of all 284 is the same dot for dot. Of XWS's samples 7 were stored by GVX and print as its own do.

Of the twelve pages in Japanese, Hebrew and Arabic eight masters are the same as GVWin 2.2's in every operator and number. In two, six pieces of a justified line are one hundredth of a millimeter wider there. Two differ only in rows of codes without a letter. The masters of the 36 pages of divided words are all the same. The masters of the five pages in Chinese are all the same, and so are those of three pages of characters that no font has. The masters of twelve pages of vertical writing are all the same, and so are the color masters of two of them. Of the 35 pages of borders and tables' lines 34 masters are the same; the last fills a table with a color that its document does not have, which we print black as the screen shows it. A picture that names a file on the printer prints as that name, as GVWin does, and three such masters are the same. A picture that is shown from a file on the desktop is left out: that file is not a part of the document. GVWin leaves Arabic out of vertical text, and so do we. Text from right to left and vertical text were compared with GVWin 2.2 alone; documents of ViewPoint, XWS and GVX are taken to do the same.

XWS 3.2 printed its own samples to Drongo, the DocuTeam diagrams among them, and a document of XWS is printed here in its way: without a preamble, with the curves of a drawing as polygons and each dash as a line of its own, with a gray below each pattern, and without what does not reach into its drawing's frame. It parts its strings in other places, so the prints are compared: of the 865 pages of 331 documents 787 are the same dot for dot, and 69 more have no dot farther than 4 from one of ours. On the other 9 XWS shifts a line, drops its last letters or leaves out a word, mostly where a text goes on in the next part of the file; that is not followed. It printed the samples of ViewPoint 2.0 too: of 937 pages 931 are the same dot for dot and 4 near; on two in terminal fonts its lines are spaced in another way than those of ViewPoint.

### Spreadsheets

The sample floppies of XWS 3.2 hold 17 spreadsheets. All open, their formulas are worked out, and they are compared in the VP Spreadsheet of XWS 3.2: its window shows the same in every pixel, all cells of all sheets but the selected one, and what it prints to Drongo is the same as ours byte for byte. Eleven sheets of our own hold every function and operator, every way to show a number, every kind and width of line, every character, 760 texts cut at the edge of their cell, and every accent over letters, alone, two or three together. All eleven are the same on the screen in every pixel and on paper byte for byte.

Some of what the program does looks odd and is kept, because it is what Xerox's users saw: the window works the formulas out three times when it opens and printing does so once, so a sheet whose cells look ahead of themselves prints other numbers than it shows; a number with commas and three digits before its point shows a comma behind its minus sign; and a text too long for its cell loses one letter more when the next character is one that never begins a line. The calculator of GlobalView has its own version of the program, which has not been compared.

### Record files

The discs and floppies hold 20 different record files with 45 views, from ViewPoint 1.0.2 to GlobalView for X. All open: a record file's folder is opened as any other, and its Base View and the views beside it are what is shown. Four of XWS 3.2's, with 14 views of every kind of field, were compared in its VP List Manager: every pixel is the same, of wide views also what comes into the window when it is moved to the side. Of the older ones, which XWS 3.2 says cannot be converted, ten with 13 views were compared in ViewPoint 2.0: every pixel is the same. A file whose fields have not been set up has nothing to show, as there. Not compared yet: three that did not open in ViewPoint 2.0, and GlobalView for X's two, because its List Manager asks for a license we do not have. Twenty-four small files of our own hold filters on texts, amounts and dates, joined in every way, and amounts shown by twelve kinds of picture. Their views were compared in the VP List Manager of XWS 3.2: every pixel is the same. The filters in files of ViewPoint 2.0 have another form that is not known, and nothing is left out of a view for them.

Printed from XWS 3.2, all views of these four files that have been compared are the same as ours byte for byte: on upright paper if they are narrow enough, on Letter or Legal paper on its side if not. So are thirteen views of our own small files, with their filters and amounts. Where a long view goes on to its next page is taken from the program's code; no sample is that long.

### Canvases

The discs and floppies hold 17 different canvases. All open. In GVWin 2.2 every dot of what its window shows, 680 by 925 of them, is the same. Printed from there, these 17 and 21 of our own, tall, wide, square, tiny and larger than one picture of a master can be, are the same as ours byte for byte. A canvas prints from the lower left corner of the paper, a wide one on its side, and always in black. Color canvases (type 6144) are on none of the discs as samples, so ten of our own were made, with 2 to 200 colors. GVWin 2.2 shows each color as the nearest of its 190, and what its window shows of them is the same dot for dot. Its color master names the colors that are shown, numbered as they come; without colors each dot is black or white, and what it is too light or too dark goes on to the next ones. Both masters are ours, dot for dot, but for two faults of GVWin's that we leave out: in its masters every two dots beside each other are exchanged, and the last column of an odd width is of any color.

### Equations

The six equations of Xerox's sample are the same in XWS 3.2 pixel for pixel. GVWin 2.2 prints them to Drongo, and its masters, in black and white and in color, are the same as ours in every operator and number; the one XWS prints has every text, symbol and line of them in the same font and place, but leaves out how much wider the spaces of a line are and parts its strings in other places, and on paper no dot is farther than 4 from one of ours. An equation made in GVWin 2.2 is the same on its screen. They hold fractions, raised and lowered parts, sums, integrals, parentheses and braces.

A document of our own made in XWS 3.2 holds roots with and without a degree, one in another's place, blocks of rows and columns, slanted fractions, high brackets, braces and parentheses, bars beside and above, products, unions and integrals with a ring and with a slash. Its page is the same on the screen of XWS 3.2 pixel for pixel, the gray squares of fields with nothing in them included, and the same as GVWin 2.2 prints it in black and white in every operator and number. Braces and brackets lying above or below, parts to the upper and lower left of what they stand at, and each integral with a slash were compared in GVWin 2.2, on three pages of our own: every pixel on the screen and every operator and number in black and white are the same. GVWin draws the slash through an integral a pixel further left from its first step up than XWS does. Not compared: equations in GVX.

ViewPoint 2.0 printed the 194 samples in ViewPoint 1's form from a 6085, which are all there are. It writes an older kind of master: places are counted from the corner of the frame, a border comes after the white below it, and the tables' lines reach over their frame by half their width. All 194 masters are the same as ours in every operator and every number, with ViewPoint's own fonts, and so are their 571 pages dot for dot. ViewPoint 2.0's own 184 samples share that form. 165 are on its own discs and 19 came with Pro Illustrator 2.0. It printed them too, and all are the same in every operator and every number, the drawings as well. ViewPoint keeps the sizes that it stored itself, and works out again only those of ViewPoint 1; GVWin works out all of them as it opens a document, so some pages of these samples do not match GVWin's screen.

| Came with | Black and white | Identical | Color | Identical |
|---|---|---|---|---|
| VP 2.0, with Pro Illustrator 2.0 | 184 | 184 |  |  |
| XWS 3.x | 333 | 305 | 333 | 306 |
| GVWin 1.x | 217 | 217 | 217 | 217 |
| GVWin 2.x | 172 | 172 | 172 | 172 |
| GVX 1.x | 194 | 193 | 197 | 196 |
| GVX 2.x | 88 | 88 | 88 | 83 |

### Star 5

Nine floppies of Help and Training that Xerox made for Star 5.0 hold 544 documents. Their form is an older one of ViewPoint 1's, with the text of headings and tables in the page tree, and is turned into ViewPoint's as it is read. All open. Five are forms of an older kind that stop Star 5.2's own printing, and were not compared.

Star 5.2 was run on an 8010 with its own fonts. It printed the other 539 to Drongo, and 538 of the masters are the same as ours in every operator and every number. In the other one Star leaves out a caption at the top of a page on its side; why is not known.

On the screen the first window of each was photographed, 606 by 704 pixels of its first page: 528 are the same in every pixel. The other 11 are documents whose window opens with their structure or their marks shown, which we never show. In three of them nothing else differs; in eight the marks also move the text, so those say nothing about it. Not compared: what is further down, further to the right or on later pages.

A document that was never paginated has another form of text, which is read too. It was not seen in Star.

### Books

A book is a folder that keeps the order of its documents, and each can be there in several versions. The newest of each is shown, one after another in the book's order, with the page numbers each document has stored; so does the workstation, whose window lists them.

GVWin 2.2 prints a book as one job unless told to print separate ones: a master whose pages are those of each document's own master in turn. A shared book of ten documents in 20 versions, with charts, tables, footnotes, a table of contents and an index, was printed there and is the same as ours byte for byte. The web client prints a book the same way, and counts the pages of a choice through the whole book. What prints nothing by itself, such as a plain text, is left out. Not compared: books of ViewPoint, XWS and GVX, and one that holds other things than documents.

### ViewCards

No sample of ViewCards came with the software, so seven stacks of our own were made in GVWin 2.1's ViewCards, run on 2.2, with cards of every kind: text with looks, tabs and fields, graphics cards with lines, curves, boxes, ellipses, pictures and links to other cards, browsers, searches, table cards, stars, and trees of cards open and closed. Reader, screen and paper follow the decompiled program.

| Compared | Result |
|---|---|
| Cards on the screen | the same in every pixel within the card, but for the border of a frame with a colored background or beside a colored picture |
| Cards on paper, 14 of every kind | the same in every operator and number, but for frames that hold a curve |

Three things are not done as there, because they look like faults of the program:

- On paper the border of a frame with a curve in it is drawn with the curve's width.
- On paper links that lie beside each other in a browser are not there at all if they have no arrowheads.
- On the screen a border is mixed with a colored background or a colored picture below it, so that it is hidden or changes its color. On paper it is there.

The program prints only the card that is open. Here a stack prints whole, one card after another. Pictures with 256 colors are drawn and printed from the program's code alone, as none could be made. Not compared: ViewCards of GVWin 1.x and of GVX.

## Where the versions come from

All paths are under `bits/Xerox` on bitsavers unless it says otherwise.

| Version | Software | Missing | Manuals (under `pdf/xerox`) |
|---|---|---|---|
| Star 5.2 | `8010/star_os_5.2.zip`; option floppies of 5.0 in `star_os_5.0.zip`; also 3.3 | Japanese, Chinese, 9750 and extended languages | none for 5.2; `star/` has the 1981 functional specification of Release 1 |
| VP 1.0 | `6085/Viewpoint_1.x` (1.0.2): workstation, common software, Star converter, four floppies of training documents | the Document Editor and every option | `viewpoint/VP_1.x`: one manual per option |
| VP 2.0 | `6085/Viewpoint_2.x_[VELA]` and `8010/8010_ViewPoint_2.0.6*` | | `viewpoint/`: reference volumes 1 to 11 |
| XWS 3.x | `6085/VP_3.x` (3.2, and Document Editor 3.2.38); `XSoft/XGV-PC` (3.2); 30 floppies of Xerox's sample documents | 3.0 and 3.1 themselves; 3.2 stands in | `globalView/`: 3.0 and 3.1 upgrade summaries, Pro Illustrator, samples guide |
| GVWin 1.x | `XSoft/GVWin`: 1.0 and 1.1 | | `globalView/`: what is new in 1.1, Write and Draw, Paint and Chart |
| GVWin 2.1 | `XSoft/GVWin/300E57640` | | `globalView/`: what is new in 2.1, workspace guide |
| GVWin 2.2 | `XSoft/GVWin/301E57641`: only the modules new in 2.2, the rest from 2.1 | | booklet beside the disc |
| GVWin 2.3 | Japanese installer (`MEDIA.taz`, github.com/yokwe/mesa-archive) and a private disk with part of the source | an English version, if there was one | none found |
| GVX 1.x | `XSoft/GVX`: 1.0, 1.0.2, 1.0.5 | | `globalView/`: Write and Draw, Paint and Chart |
| GVX 2.x | `XSoft/GVX`: 2.0, 2.1, 2.1.9, 2.2, 2.2.3, 2.3.2, 2.3.3 | | `globalView/`: what is new in 2.0 and 2.1, release notes |

The GVX discs also hold two toolkits that read and write documents from C (Open Document Interface, Xerox Interchange Format), Xerox's own sample documents for fields, tables, charts, CUSP and Data Capture, and the Document Downgraders. `globalView/` has the toolkits' reference and guide.

## Older and newer formats

Later versions convert an older document when they open it, and Downgraders turn it back: GV 2.0 to GVWin 1.x, GVX 1.x, XWS 3.x or VP 2.0; Star 5 files go through the Object Conversion Utility. Drongo reads each version's own format and does not convert first.

GVWin 2.2 converts a document that is opened from its desktop and saves it in its own form. 48 samples were converted so, 28 stored by ViewPoint 2.0, 15 by XWS 3 and 5 by GVWin 1, and taken back. What we draw of the converted files is the same as GVWin's window shows of the first page of each, in every pixel. 39 of them were printed too, every page, and all 39 masters are the same as ours in every operator and every number. Where GVWin lays out a table of ViewPoint anew, the converted file holds the new sizes: of those 39, 21 look different from the file they came from, and each of the two is shown as its own software shows it. Not compared: what the Downgraders and the other versions' converters write.

## Rules for the checks

- Drawn: the same document, page and window size in the real software; the ledger gives the number of pixels that differ.
- Printed: the real software sends the document to Drongo, and its master is compared with ours by structure and by the pages it makes.
- Only documents we wrote are kept in this repository. Xerox's samples are for local checks. Fonts are never kept here.

## Xerox 860

The 860 word processor files a document on a File Service (Ethernet Network Services) as type 5120: the bytes of its text as they are on its disc, 18 of 18 compared. The reader is `documents/src/x860`; the web client and the Manager open these files like the others.

A document begins with a format block, `90 30 60 40` up to `FD 90` (margins, tabs, line spacing, justifying, pitch, paper, page number, header, trailer), and a new block stands where the format changes. The text is ASCII. Codes begin at 80: 80 to 85 overstrike, bold and underline on and off, 88 page number, 89 column rule, 94 and 95 page ends, 96 and 97 line ends, 99 and 9A tabs, 9C and 9D index, 9E and 9F backspaces, A0 and A1 coded space and soft hyphen, `91 22 91` centered columns, `91 23 91` centered line, `91 25 91` flush right. None of it was in a manual; it was found by writing documents on the 860 (word processing 6.3 in Dunnock) and reading them back.

A page is drawn as it prints, 120 pixels to the inch: each character where the 860's own printer strikes it, in the shape the 860's screen shows, because the print wheels' shapes are not known. The places were compared strike by strike on 33 of Xerox's training documents and 11 from its generic programs disc, 82,000 characters, and on 11 pages made to try one rule each.

| Compared | Result |
|---|---|
| Fixed and proportional pitch, tabs, columns of numbers, centered and flush text, headings, headers and trailers, page numbers, index, backspaces | the same |
| Justified lines | the same, but the printer gives the odd 1/120 inch to the last spaces of a line it prints from right to left; here it always goes to the first |
| A format block within a justified line | up to 3/120 inch off |
| Codes that stop the printer for something to be typed in | nothing is left out, but the 860 goes on on a new sheet |
| Paper width | not in a document: the narrowest of 8½, 11 and 14 inches that holds the right margin |

A page's text can be found, selected and copied, in the order header, text, trailer. A tab begins a new piece of text. The characters typed with CODE that are known are ¢, ©, ¼ and ½; one that is not known is read as U+FFFD, as it is drawn as a gray box.

Kinds of 860 files, by the names in its software:

| Kind | File type | Shown |
|---|---|---|
| WP, documents | 5120, seen | yes |
| PM, programs | 5121, seen | no |
| RF, record files, and RR, BA, BE, SL | not known: none is on the discs we have | no |
