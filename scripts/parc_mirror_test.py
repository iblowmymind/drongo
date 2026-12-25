#!/usr/bin/env python3
"""Tests of parc-mirror.py against a small museum of its own, without a
network. `--sample FILE` writes the archive that Drongo's own test restores
(src/volumes/backup/tests.rs)."""

import contextlib
import importlib.util
import io
import json
import os
import sys
import tarfile
import tempfile
import unittest
import zlib
from pathlib import Path
from unittest import mock
from urllib.error import HTTPError
from urllib.parse import unquote, urlsplit

spec = importlib.util.spec_from_file_location("parc_mirror", Path(__file__).with_name("parc-mirror.py"))
pm = importlib.util.module_from_spec(spec)
sys.modules["parc_mirror"] = pm
spec.loader.exec_module(pm)

GERM = ("Cyan", "Cedar6.1>Top", "DLion.germ!9", b"germ", "Binary", "14-Jun-1986 09:15:50 PDT", "Atkinson.pa")


class Museum:
    """The museum's two sites: files as (server, directory, name, contents,
    type, date, author)."""

    def __init__(self, parc, alto=()):
        self.pages, self.asked = {}, []
        for host, files in ((pm.HOST, parc), (pm.ALTO_HOST, alto)):
            rows, servers = [], {}
            for server, directory, name, data, kind, date, author in files:
                path = "/".join([server, *directory.split(">")]).lower()
                servers.setdefault(server.lower(), server)
                rows.append(f'<li><a href="{path}/.index.html">[{server}]&lt;{directory}&gt;</a>{name} {len(data)} '
                            f"{zlib.crc32(data):x} {date} {kind} {author} 86 10200 1</li>")
                # Only what a dump file unpacked to keeps its case there.
                if path.endswith("_"):
                    path = path.rpartition("/")[0] + "/" + directory.rpartition(">")[2]
                self.pages[host, f"/{path}/{name}"] = data
            self.pages[host, "/cross_reference.html"] = "\n".join(rows).encode()
            self.pages[host, "/"] = "".join(f'<li><a href="{s}/.index.html">[{name}]</a></li>' for s, name in servers.items()).encode()

    @contextlib.contextmanager
    def opened(self, url):
        parts = urlsplit(url)
        self.asked.append(unquote(parts.path))
        page = self.pages.get((parts.netloc, unquote(parts.path)))
        if page is None:
            raise HTTPError(url, 404, "Not found", {}, None)
        yield io.BytesIO(page)

    def files_asked(self):
        return [a for a in self.asked if a not in ("/", "/cross_reference.html")]

    def run(self, *args):
        """Run the script; what it said when it stopped, if it did."""
        pm.server_names.cache_clear()
        with mock.patch.object(pm, "opened", self.opened), mock.patch.object(sys, "argv", ["parc-mirror.py", *map(str, args)]), \
                mock.patch.object(pm.time, "sleep"), contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            try:
                pm.main()
            except (ValueError, SystemExit) as error:
                return str(error)
        return None


def held(archive):
    """An archive's files and their contents, in order."""
    with tarfile.open(archive) as tar:
        return {m.name: tar.extractfile(m).read() for m in tar if m.isreg()}


SAMPLE = [
    GERM,
    ("cyan", "Cedar6.1>Top", "Read.me!12", b"text\r", "Text", "28-Feb-1985 01:29:27 PST", "Murray.PA"),
    ("Cyan", "Cedar6.1", ".what?!2", b"odd", "Press", "31-Dec-1900 16:00:50 PST", "UNKNOWN"),
    ("Cyan", "Cedar6.1>Top>Old.dm!1_", "Bravo.State", b"state", "Bravo", "14-Jun-1986 09:15:50 PDT", "A=B"),
]


class ParcMirror(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.out = Path(folder.name)

    def test_an_archive_carries_each_files_properties_and_neither_table(self):
        self.assertIsNone(Museum(SAMPLE).run("-o", self.out, "cyan"))
        files = held(self.out / "Cyan.tar.gz")
        self.assertEqual(list(files)[0], "Backup.json")
        self.assertFalse([n for n in files if n.endswith(".tsv")])
        manifest = json.loads(files["Backup.json"])
        self.assertEqual((manifest["volume"], manifest["container"], manifest["files"]), ("Cyan", "", 4))
        self.assertEqual(files["Cedar6.1/Top/DLion.germ!9"], b"germ")
        self.assertEqual(files["Cedar6.1/Top/Old.dm!1_/Bravo.State!1"], b"state")
        line = files["Cedar6.1/Top/.xns-attributes"].decode().splitlines()[0]
        stamp = pm.timestamp("14-Jun-1986 09:15:50 PDT") + pm.XEROX_EPOCH
        self.assertEqual(line, f"DLion.germ!9\tname=DLion.germ\tversion=9\ttype=4101\tcreatedOn={stamp}\tmodifiedOn={stamp}\tcreatedBy=::Atkinson.pa")
        self.assertFalse((self.out / ".parc-mirror").exists())

    def test_a_volume_a_drawer_a_folder_a_file_or_a_pattern_can_be_chosen(self):
        for selection, name, count in (
            (["cyan"], "Cyan", 4),
            (["[Cyan]<Cedar6.1>"], "Cyan-Cedar6.1", 4),
            (["cyan/cedar6.1/top"], "Cyan-Cedar6.1-Top", 3),
            (["cyan/cedar6.1/top", "--shallow"], "Cyan-Cedar6.1-Top-selection", 2),
            (["cyan/cedar6.1/top/dlion.germ"], "Cyan-Cedar6.1-Top-dlion.germ", 1),
            (["[Cyan]<Cedar6.1>Top>DLion.germ!9"], "Cyan-Cedar6.1-Top-dlion.germ!9", 1),
            (["cyan", "--match", "*.germ!*"], "Cyan-selection", 1),
        ):
            with self.subTest(selection):
                self.assertIsNone(Museum(SAMPLE).run("-o", self.out, *selection))
                self.assertEqual(json.loads(held(self.out / f"{name}.tar.gz")["Backup.json"])["files"], count)
        self.assertIn("does not have /cyan/cedar6.1/nothing", Museum(SAMPLE).run("-o", self.out, "cyan/cedar6.1/nothing"))

    def test_everything_is_an_archive_a_volume_with_what_only_the_alto_archive_has(self):
        only = ("Filene", "Smalltalk-76", "user.cm!1", b"cm", "Text", "14-Jun-1980 09:15:50 PDT", "Weyer")
        museum = Museum([GERM], [GERM, only])
        self.assertIsNone(museum.run("-o", self.out, "--everything"))
        self.assertEqual(sorted(os.listdir(self.out)), ["Cyan.tar.gz", "Filene.tar.gz"])
        self.assertEqual(len(museum.files_asked()), 2, "what both have is fetched once")

    def test_an_interrupted_run_goes_on_where_it_stopped(self):
        museum = Museum(SAMPLE)
        lost = museum.pages.pop((pm.HOST, "/cyan/cedar6.1/top/Read.me!12"))
        self.assertIn("1 files could not be fetched", museum.run("-o", self.out, "cyan"))
        self.assertFalse((self.out / "Cyan.tar.gz").exists())
        museum.pages[pm.HOST, "/cyan/cedar6.1/top/Read.me!12"] = lost
        museum.asked.clear()
        self.assertIsNone(museum.run("-o", self.out, "cyan"))
        self.assertEqual(museum.files_asked(), ["/cyan/cedar6.1/top/Read.me!12"])
        museum.asked.clear()
        self.assertIsNone(museum.run("-o", self.out, "cyan"))
        self.assertEqual(museum.files_asked(), [], "a finished archive is not fetched again")

    def test_a_file_that_is_not_as_listed_is_left_out_only_when_asked(self):
        museum = Museum(SAMPLE)
        museum.pages[pm.HOST, "/cyan/cedar6.1/top/DLion.germ!9"] = b"gern"
        self.assertIn("--allow-missing", museum.run("-o", self.out, "cyan"))
        self.assertIsNone(museum.run("-o", self.out, "cyan", "--allow-missing"))
        files = held(self.out / "Cyan.tar.gz")
        self.assertNotIn("Cedar6.1/Top/DLion.germ!9", files)
        self.assertEqual(json.loads(files["Backup.json"])["files"], 3)

    def test_an_archive_that_holds_other_files_is_not_replaced(self):
        self.assertIsNone(Museum([GERM]).run("-o", self.out / "mine.tar.gz", "cyan"))
        before = (self.out / "mine.tar.gz").read_bytes()
        self.assertIn("holds other files", Museum(SAMPLE).run("-o", self.out / "mine.tar.gz", "cyan"))
        self.assertEqual((self.out / "mine.tar.gz").read_bytes(), before)

    def test_of_the_records_of_one_address_the_one_that_fits_the_file_counts(self):
        older = GERM[:3] + (b"older germ", "Text", "14-Jun-1984 09:15:50 PDT", "Other.pa")
        for records in ([GERM, older], [older, GERM]):
            with self.subTest(records):
                museum = Museum(records)
                museum.pages[pm.HOST, "/cyan/cedar6.1/top/DLion.germ!9"] = older[3]
                name = f"{len(os.listdir(self.out))}.tar.gz"
                self.assertIsNone(museum.run("-o", self.out / name, "cyan"))
                self.assertIn(b"createdBy=::Other.pa", held(self.out / name)["Cedar6.1/Top/.xns-attributes"])

    def test_plain_dir_writes_folders_with_both_tables(self):
        for _ in range(2):  # The second time everything is there.
            self.assertIsNone(Museum(SAMPLE).run("-o", self.out, "--plain-dir", "cyan"))
        root = self.out / "Cyan" / "Cedar6.1"
        self.assertEqual((root / "Top" / "DLion.germ!9").read_bytes(), b"germ")
        self.assertIn("Top/Read.me!12\tText\t5\t28-Feb-85 02:29:27 PST\tMurray.PA\t5\tok\t", (root / "MANIFEST.tsv").read_text())
        self.assertIn("Top\t[Cyan]<Cedar6.1>Top>\n", (root / "dircase.tsv").read_text())
        self.assertEqual((root / "Top" / "Read.me!12").stat().st_mtime, pm.timestamp("28-Feb-85 02:29:27 PST"))

    def test_the_museums_dates_are_put_right(self):
        tape, disc, unpacked = "indigo/voice", "_cd8_/ifs", "_cd8_/ifs/x.dm!1_"
        for date, path, number, true in (
            ("28-Feb-1985 01:29:27 PST", tape, 10110, "28-Feb-85 02:29:27 PST"),
            ("26-Aug-1986 15:07:17 PDT", tape, 10230, "26-Aug-86 15:07:17 PDT"),
            # WrapDragoman.df!3 and Imager.df!1 have these.
            ("12-Apr-1985 13:32:36 PST", tape, 10110, "12-Apr-85 14:32:36 PST"),
            ("15-Apr-1985 13:55:09 PST", tape, 10322, "15-Apr-85 13:55:09 PST"),
            ("24-Aug-1982 09:36:50 PDT", disc, 0, "24-Aug-82 16:36:50 PDT"),
            ("23-Mar-1982 00:33:08 PST", disc, 0, "23-Mar-82 08:33:08 PST"),
            ("23-Mar-1982 07:33:08 PST", unpacked, 0, "23-Mar-82 08:33:08 PST"),
            ("25-Apr-1986 16:44:00 PST", "_cdmiwok_01_/cedarcommon2.0", 0, "25-Apr-86 16:44:00 PST"),
        ):
            with self.subTest(date):
                self.assertEqual(pm.made(date, path, number), pm.timestamp(true))


if __name__ == "__main__":
    if sys.argv[1:2] == ["--sample"]:
        sys.exit(Museum(SAMPLE).run("-o", sys.argv[2], "cyan"))
    unittest.main()
