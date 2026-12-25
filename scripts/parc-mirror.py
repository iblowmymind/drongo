#!/usr/bin/env python3
"""Fetch files of the Xerox PARC archive from the Computer History Museum, as
archives that Drongo's File Service restores.

Each archive is one volume (an IFS server, such as Cyan) or part of one. Its
files keep their types, dates, authors, versions and the case of their names.
Restore it on the Drongo Manager's Backup page or with Restore File System.

Examples:
    parc-mirror.py -o archives cyan                       a volume
    parc-mirror.py -o archives cyan/cedar6.1              a file drawer
    parc-mirror.py -o archives cyan/cedar6.1/top          a folder
    parc-mirror.py -o archives 'cyan/cedar6.1/top/DLion.germ!9'
    parc-mirror.py -o archives cyan/cedar6.1/top --match '*.germ!*'
    parc-mirror.py -o archives --everything               one archive a volume

Selections include their subdirectories; --shallow takes just one level.
A run that was interrupted goes on where it stopped when it is repeated.

--plain-dir writes folders instead, with the types, dates and authors in
MANIFEST.tsv and the case of the directories in dircase.tsv.
"""

from __future__ import annotations

import argparse
import base64
import fnmatch
import hashlib
import html
import io
import json
import os
import re
import shutil
import ssl
import sys
import tarfile
import tempfile
import threading
import time
import zlib
from collections import Counter
from concurrent.futures import ThreadPoolExecutor, as_completed
from contextlib import contextmanager
from datetime import datetime, timedelta, timezone
from functools import lru_cache
from http.client import HTTPException, HTTPSConnection
from pathlib import Path
from threading import Lock
from typing import NamedTuple
from urllib.error import HTTPError
from urllib.parse import quote, unquote, urlsplit
from urllib.request import getproxies, proxy_bypass

HOST = "xeroxparcarchive.computerhistory.org"
# The museum's earlier Alto archive. All but 83 of its 14,680 files are in
# the PARC archive too, so only those it alone has come from here.
ALTO_HOST = "xeroxalto.computerhistory.org"
ZONES = {"PST": -8, "PDT": -7, "GMT": 0, "UTC": 0}
MONTHS = "Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec".split()
CATALOG_ENTRY = re.compile(
    r'<a href="([^"]+)/.index.html">(.*?)</a>(.*?) (\d+) ([\da-fA-F]+) '
    r'(\d+-\w+-\d{4} \d+:\d+:\d+ \w+) (\S+) (.*?) \d+ (\d+) .*?</li>'
)


class Entry(NamedTuple):
    """A file as the museum lists it."""

    name: str
    kind: str
    size: int
    # When it was made, in Unix time.
    made: int
    author: str
    crc: int
    # Other records of the same address, perhaps in another case: the tapes
    # overlap, and only one of the files they list is there.
    others: tuple = ()

    def records(self):
        return (self, *self.others)

    def record_of(self, size, crc):
        """The record that describes contents of this size and CRC."""
        return next((r for r in self.records() if (r.size, r.crc) == (size, crc)), None)


class Damaged(OSError):
    """What arrived is not what the museum lists."""


kept = threading.local()


@contextmanager
def opened(url):
    """The answer to one request, over a connection this thread keeps: a
    volume has thousands of small files."""
    parts = urlsplit(url)
    connection = kept.__dict__.pop(parts.netloc, None)
    if connection is None:
        proxy = None if proxy_bypass(parts.netloc) else getproxies().get("https")
        context = ssl.create_default_context()
        if proxy:
            via = urlsplit(proxy if "//" in proxy else f"//{proxy}")
            connection = HTTPSConnection(via.hostname, via.port or 8080, timeout=60, context=context)
            login = f"{unquote(via.username)}:{unquote(via.password or '')}" if via.username else ""
            connection.set_tunnel(parts.netloc, headers={"Proxy-Authorization": "Basic " + base64.b64encode(login.encode()).decode()} if login else {})
        else:
            connection = HTTPSConnection(parts.netloc, timeout=60, context=context)
    whole = False
    try:
        connection.request("GET", parts.path, headers={"User-Agent": "parc-mirror"})
        response = connection.getresponse()
        if response.status != 200:
            raise HTTPError(url, response.status, response.reason, response.headers, None)
        yield response
        whole = response.isclosed() and not response.will_close
    finally:
        if whole:
            kept.__dict__[parts.netloc] = connection
        else:
            connection.close()


def patiently(work):
    """Do `work`, again after a pause if the connection or the server fails."""
    for pause in (1, 5, 20, None):
        try:
            return work()
        except HTTPError as error:
            if pause is None or (error.code < 500 and error.code != 429):
                raise
        except (OSError, HTTPException) as error:
            if pause is None:
                raise error if isinstance(error, OSError) else ConnectionError(f"The connection failed: {error!r}") from error
        time.sleep(pause)


def read_page(url):
    def read():
        with opened(url) as response:
            return response.read().decode("utf-8")

    return patiently(read)


def component(name):
    if not name or name in {".", ".."} or re.search(r"[/\\:\x00-\x1f]", name):
        raise ValueError(f"Invalid name {name!r}")
    return name


def directory_url(selection):
    if selection.startswith("["):
        server, sep, body = selection[1:].partition("]<")
        if not sep:
            raise ValueError(f"Invalid IFS directory {selection}")
        selection = "/".join([server, *body.rstrip(">").split(">")])
    url = urlsplit(selection)
    if url.scheme or url.netloc:
        if url.scheme != "https" or url.netloc not in (HOST, ALTO_HOST):
            raise ValueError(f"Expected an address at https://{HOST}/ or https://{ALTO_HOST}/")
    path = url.path.lower().removesuffix(".index.html").strip("/")
    parts = [component(unquote(s)) for s in path.split("/")]
    return f"https://{HOST}/" + "/".join(quote(s, safe="!$+") for s in parts) + "/"


def timestamp(date):
    """Unix time of a date as it reads."""
    calendar, clock, zone = date.split()
    if zone not in ZONES:
        raise ValueError(f"Unknown time zone in {date}")
    day, month, year = calendar.split("-")
    if len(year) == 2:  # Cedar 6.1 distribution files use two-digit years.
        year = "19" + year
    offset = timezone(timedelta(hours=ZONES[zone]))
    return int(datetime(int(year), MONTHS.index(month) + 1, int(day), *map(int, clock.split(":")), tzinfo=offset).timestamp())


HOUR = 3600
# The first tape made under the daylight time law of 1987.
TAPE_1987 = 10_314


def made(date, path, tape):
    """When a file was made. The museum's dates are off in ways found by
    comparing them with the 4,400 files that 500 of PARC's DF files date, and
    the CDs' files with the same ones from tape:

    - From tape, a PST date is an hour early, but right on later tapes from
      the first Sunday of April, when daylight time started from 1987 on.
    - On most CDs, the zone's hours were taken off twice. What a dump file
      on them unpacked to (a directory such as X.dm!1_) is as from tape.
    """
    stamp = timestamp(date)
    zone = date.split()[2]
    if path.startswith("_cdmiwok_01_"):
        return stamp
    if path.startswith("_cd") and not re.search(r"!\d+_(/|$)", path):
        return stamp - ZONES[zone] * HOUR
    if zone != "PST":
        return stamp
    clock = datetime.fromtimestamp(stamp - 8 * HOUR, timezone.utc).replace(tzinfo=None)
    april = datetime(clock.year, 4, 1, 2)
    october = datetime(clock.year, 10, 31, 1)
    april += timedelta((6 - april.weekday()) % 7)
    october -= timedelta((october.weekday() + 1) % 7)
    return stamp if tape >= TAPE_1987 and april <= clock < october else stamp + HOUR


def df_date(stamp):
    """A time as PARC's DF files write it. MANIFEST.tsv has it so: a
    two-digit year tells it from the museum's uncorrected dates."""
    at = datetime.fromtimestamp(stamp - 8 * HOUR, timezone.utc)
    year = f"{at.year % 100:02}" if 1950 <= at.year < 2000 else at.year
    return f"{at.day:02}-{MONTHS[at.month - 1]}-{year} {at:%H:%M:%S} PST"


def path_of(base):
    return urlsplit(base).path.lower()


def catalogue(host, wanted):
    """The records of the files in the directories `wanted` takes, from the
    list the museum publishes of a whole archive: (address of the directory,
    server, directories, record)."""
    print(f"Reading the catalogue of {host}…", flush=True)
    for line in read_page(f"https://{host}/cross_reference.html").splitlines():
        start = re.match(r'\s*<li><a href="([^"]+/)\.index\.html">\[', line)
        if not start or not wanted("/" + html.unescape(start[1]).lower()):
            continue
        match = CATALOG_ENTRY.search(line)
        if not match:
            raise ValueError(f"Unrecognized catalogue entry: {line}")
        path, folder_name, name, size, crc, date, kind, author, tape = match.groups()
        server, sep, body = html.unescape(folder_name).removeprefix("[").partition("]<")
        # A few files are in no directory: they get one named as their server.
        parts = [component(p) for p in (body.rstrip(">") or server).split(">")]
        if not sep or len(parts) != max(path.count("/"), 1):
            raise ValueError(f"Invalid catalogue directory: {folder_name}")
        # CHM lowercases catalogue links, but directories unpacked from
        # versioned files retain the original case and a trailing "_".
        path = html.unescape(path)
        if re.search(r"!\d+_$", path):
            path = path.rsplit("/", 1)[0] + "/" + quote(parts[-1], safe="!$+")
        entry = Entry(component(html.unescape(name)), kind, int(size), made(date, path.lower(), int(tape)), html.unescape(author), int(crc, 16))
        yield f"https://{host}/{path}/", component(server), parts, entry


def catalogued(wanted):
    """The files in the directories `wanted` takes, by the directory's
    address: its server, its directories and its files."""
    found = {}
    # Every file by its whole name, to tell what only the Alto archive has.
    names = set()
    for host in (HOST, ALTO_HOST):
        seen = set()
        for base, server, parts, entry in catalogue(host, wanted):
            name = (server.lower(), *map(str.lower, parts), entry.name.lower())
            if name not in names:
                seen.add(name)
                found.setdefault(base, (server, parts, {}))[2].setdefault(entry.name.lower(), []).append(entry)
        names |= seen
    return {base: (server, parts, [merged(r) for r in entries.values()]) for base, (server, parts, entries) in found.items()}


def merged(records):
    """One entry of the records of one address, the latest first, as the
    museum's own directory pages have it."""
    first, *others = sorted(dict.fromkeys(records), key=lambda r: r.made, reverse=True)
    return first._replace(others=tuple(others))


def folder(parent, name):
    path = parent / name
    if path.is_symlink():
        raise ValueError(f"Refusing symlink {path}")
    path.mkdir(exist_ok=True)
    return path


def read_table(path):
    if path.is_symlink():
        raise ValueError(f"Refusing symlink {path}")
    if not path.exists():
        return {}
    return dict(line.split("\t", 1) for line in path.read_text(encoding="utf-8").splitlines() if line)


def write_table(path, rows):
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False, mode="w", encoding="utf-8", newline="\n") as tmp:
        for key, value in sorted(rows.items()):
            tmp.write(f"{key}\t{value}\n")
    try:
        os.replace(tmp.name, path)
    finally:
        Path(tmp.name).unlink(missing_ok=True)


def download(urls, folder, entry):
    """Fetch a file into a temporary one in `folder`, checked against the
    museum's records: it, the record it is and its SHA-256."""

    def fetch(url):
        with tempfile.NamedTemporaryFile(dir=folder, delete=False) as tmp:
            try:
                digest = hashlib.sha256()
                crc = 0
                with opened(url) as response:
                    while chunk := response.read(65536):
                        tmp.write(chunk)
                        digest.update(chunk)
                        crc = zlib.crc32(chunk, crc)
                record = entry.record_of(tmp.tell(), crc)
                if record is None:
                    raise Damaged(f"{url}: {tmp.tell()} bytes arrived that are not the file listed ({entry.size} bytes)")
                return Path(tmp.name), record, digest.hexdigest()
            except BaseException:
                tmp.close()
                Path(tmp.name).unlink(missing_ok=True)
                raise

    for url in urls[:-1]:
        try:
            return patiently(lambda url=url: fetch(url))
        except HTTPError as error:
            if error.code != 404:
                raise
    return patiently(lambda: fetch(urls[-1]))


def in_parallel(jobs, work, items):
    """The results of `work` on each of `items`, as they come."""
    pool = ThreadPoolExecutor(max_workers=jobs)
    try:
        for future in as_completed([pool.submit(work, item) for item in items]):
            yield future.result()
    finally:
        pool.shutdown(wait=True, cancel_futures=True)


@lru_cache
def server_names():
    """The servers' names by their addresses, as the museum's first pages
    write them: the file records mix Indigo, indigo and INDIGO."""
    names = {}
    for host in (ALTO_HOST, HOST):
        page = read_page(f"https://{host}/")
        names |= {unquote(a).lower(): component(html.unescape(n)) for a, n in re.findall(r'<a href="([^"/]+)/\.index\.html">\[([^\]]+)\]</a>', page)}
    return names


def server_name(server):
    return server_names().get(server.lower(), server)


class Folder(NamedTuple):
    """Files of one directory to be kept."""

    base: str
    server: str
    parts: list
    entries: list
    # Their names at the museum, if not their own.
    source_names: dict | None = None

    def urls(self, entry):
        """Where a file may be, by its records' names."""
        names = [self.source_names[entry.name]] if self.source_names else dict.fromkeys(r.name for r in entry.records())
        return [self.base + quote(name, safe="!$+") for name in names]


class PlainDir:
    """Folders of files as the museum has them, each volume directory with a
    MANIFEST.tsv and a dircase.tsv."""

    def __init__(self, args):
        self.output, self.jobs = args.output, args.jobs

    def read(self, server, parts, name):
        return self.output.joinpath(server, *parts, name).read_text(encoding="latin-1")

    def put(self, files):
        server, parts = server_name(files.server), files.parts
        self.output.mkdir(parents=True, exist_ok=True)
        root = folder(folder(self.output, server), parts[0])
        manifest = read_table(root / "MANIFEST.tsv")
        cases = read_table(root / "dircase.tsv")
        target = root
        for depth in range(len(parts)):
            if depth:
                target = folder(target, parts[depth])
            rel = "/".join(parts[1:depth + 1])
            cases[rel] = f"[{server}]<" + ">".join(parts[:depth + 1]) + ">"
        write_table(root / "dircase.tsv", cases)
        manifest_lock = Lock()

        def keep(rel, record, digest):
            line = f"{record.kind}\t{record.size}\t{df_date(record.made)}\t{record.author}\t{record.size}\tok\t{digest}"
            with manifest_lock:
                if manifest.get(rel) != line:
                    manifest[rel] = line
                    write_table(root / "MANIFEST.tsv", manifest)

        def copy_entry(entry):
            path = target / entry.name
            rel = path.relative_to(root).as_posix()
            if path.is_symlink():
                raise ValueError(f"Refusing symlink {path}")
            if path.exists():
                with manifest_lock:
                    line = manifest.get(rel)
                data = path.read_bytes()
                record = entry.record_of(len(data), zlib.crc32(data))
                if line is None or record is None:
                    raise ValueError(f"Existing file outside this mirror or changed: {path}")
                digest = hashlib.sha256(data).hexdigest()
                if line.rpartition("\t")[2] != digest:
                    raise ValueError(f"Local contents changed: {path}")
                keep(rel, record, digest)
                os.utime(path, (record.made, record.made))
                path.chmod(0o444)
                return False
            temp, record, digest = download(files.urls(entry), target, entry)
            try:
                os.utime(temp, (record.made, record.made))
                temp.chmod(0o444)
                # An interrupted or concurrent run must never replace a user's file.
                os.link(temp, path)
            finally:
                temp.unlink(missing_ok=True)
            # Each worker records its completed file even if another transfer
            # fails or the main thread is interrupted.
            keep(rel, record, digest)
            return True

        copied = sum(in_parallel(self.jobs, copy_entry, files.entries))
        print(f"{target}: {copied} copied, {len(files.entries) - copied} verified", flush=True)
        return len(files.entries)

    def finish(self):
        """Every file is in its place already."""

    def close(self):
        pass


# --- archives ---

# The Star file types of the museum's labels (StarFileTypes.mesa).
FILE_TYPES = {"Text": 2, "Binary": 4101, "Tioga": 4101, "Press": 4102, "Bravo": 4226}
# 1901, where Xerox dates start, in Unix time.
XEROX_EPOCH = 2_177_452_800
ENDINGS = (".tar.gz", ".tgz")
SIDECAR = ".xns-attributes"
CLUTTER = {"thumbs.db", "ehthumbs.db", "ehthumbs_vista.db", "desktop.ini", "$recycle.bin", "system volume information",
           "icon\r", "network trash folder", "temporary items", "lost+found"}


def host_name(name):
    """The name Drongo gives a file on its disk (tree.rs, host_name)."""
    escaped = "".join(f"%{c:02X}" if not 0x20 <= c < 0x7F or chr(c) in '/\\:*?"<>|%' else chr(c) for c in name.encode())
    escaped = escaped.rstrip(". ")
    if not escaped or escaped.startswith("."):
        escaped = "%2E" + escaped.lstrip(".")
    if escaped.lower() in CLUTTER:
        escaped = f"%{ord(escaped[0]):02X}{escaped[1:]}"
    if len(escaped) > 240:
        raise ValueError(f"The name is too long: {name}")
    return escaped


def field(text):
    """A field of an attributes file (tree.rs, escape)."""
    return "".join(chr(c) if 0x21 <= c < 0x7F and chr(c) not in "%=:" else f"%{c:02X}" for c in text.encode())


def split_version(name):
    match = re.fullmatch(r"(.+)!([1-9]\d{0,4})", name)
    return (match[1], int(match[2])) if match and int(match[2]) <= 0xFFFF else (name, 1)


def attributes(host, name, version, record):
    """A file's line in its folder's attributes file."""
    on = min(max(record.made + XEROX_EPOCH, 0), 0xFFFF_FFFF)
    line = [field(host), f"name={field(name)}", f"version={version}"]
    if record.kind in FILE_TYPES:
        line.append(f"type={FILE_TYPES[record.kind]}")
    line += [f"createdOn={on}", f"modifiedOn={on}"]
    # A Grapevine registry (Murray.PA) is no Clearinghouse domain, so the
    # author stays whole.
    if record.author not in ("", "UNKNOWN"):
        line.append(f"createdBy=::{field(record.author)}")
    return "\t".join(line) + "\n"


class Source(NamedTuple):
    """A file of an archive, and where it comes from."""

    urls: list
    entry: Entry

    @property
    def held_as(self):
        """Its name while it waits for its archive. Files with the same
        contents are fetched once."""
        e = self.entry
        return f"{e.size}-{e.crc:08x}" if not e.others else hashlib.sha256(self.urls[0].encode()).hexdigest()


class Directory:
    def __init__(self):
        # How its name is spelt: some records have it in another case.
        self.spelt = Counter()
        # The files as (name, source), by lower-case name and version.
        self.files = {}


class Archives:
    """An archive for each volume, in the form of Drongo's File Service
    backups (src/volumes/backup/store.rs)."""

    def __init__(self, args):
        self.jobs, self.allow_missing, self.scopes = args.jobs, args.allow_missing, args.scopes
        self.partial = bool(args.match or args.shallow or args.preset or args.cedar_fonts)
        self.named = args.output if args.output.name.endswith(ENDINGS) else None
        self.output = args.output.parent if self.named else args.output
        self.waiting = self.output / ".parc-mirror"
        self.volumes = {}
        self.failed = []

    def read(self, server, parts, name):
        found = self.volumes[server.lower()][1][tuple(map(str.lower, parts))].files
        base, version = split_version(name)
        return self.fetch(found[base.lower(), version][1])[0].read_text(encoding="latin-1")

    def put(self, files):
        server = server_name(files.server)
        _, directories = self.volumes.setdefault(server.lower(), (server, {}))
        path = files.parts
        for depth in range(1, len(path) + 1):
            directory = directories.setdefault(tuple(map(str.lower, path[:depth])), Directory())
            directory.spelt[path[depth - 1]] += len(files.entries)
        count = 0
        for entry in files.entries:
            name, version = split_version(entry.name)
            if (name.lower(), version) not in directory.files:
                directory.files[name.lower(), version] = name, Source(files.urls(entry), entry)
                count += 1
        return count

    def finish(self):
        """Write the archives of what was put."""
        if self.named and len(self.volumes) > 1:
            raise ValueError("Each volume gets its own archive: give a folder with -o.")
        self.output.mkdir(parents=True, exist_ok=True)
        for volume, directories in self.volumes.values():
            self.archive(volume, directories)
        self.volumes = {}

    def close(self):
        if self.failed:
            raise ValueError("\n".join(self.failed))
        if self.waiting.is_dir():
            shutil.rmtree(self.waiting)

    def archive(self, volume, directories):
        layout = [(self.spelling(directories, key), self.files(directories[key])) for key in sorted(directories)]
        held = {"/".join([*map(host_name, path), host]): source for path, files in layout for host, _, _, source in files}
        path, container = self.place(volume, directories)
        if path.exists():
            return self.already_there(path, set(held))
        lost = self.download(volume, list(held.values()))
        if lost and not self.allow_missing:
            self.failed.append(f"{volume}: {sum(s.held_as in lost for s in held.values())} files could not be fetched, so it has no archive yet. "
                               "Repeat the command to try them again, or add --allow-missing to leave them out.")
            return None
        layout = [(path, [f for f in files if f[3].held_as not in lost]) for path, files in layout]
        self.pack(path, volume, container, layout)
        for source in held.values():
            (self.waiting / source.held_as).unlink(missing_ok=True)
        return None

    @staticmethod
    def spelling(directories, key):
        return [directories[key[:n]].spelt.most_common(1)[0][0] for n in range(1, len(key) + 1)]

    @staticmethod
    def files(directory):
        """A directory's files as (host name, name, version, source)."""
        return [(f"{host_name(name)}!{version}", name, version, source) for (_, version), (name, source) in sorted(directory.files.items(), key=lambda f: f[0])]

    def place(self, volume, directories):
        """The archive of a volume's selection, and the container it is."""
        scopes = self.scopes.get(volume.lower(), [()])
        common = os.path.commonprefix(scopes)
        whole = not self.partial and len(scopes) == 1
        known = [n for n in range(1, len(common) + 1) if common[:n] in directories]
        container = self.spelling(directories, common[:len(known)])
        if whole:
            container += common[len(known):]  # A single file.
        name = "-".join([volume, *map(host_name, container), *([] if whole else ["selection"])])
        return self.named or self.output / f"{name}.tar.gz", "/".join(container)

    def already_there(self, path, wanted):
        with tarfile.open(path, "r|gz") as tar:
            held = {m.name for m in tar if m.isreg() and "/" in m.name and not m.name.endswith("/" + SIDECAR)}
        lost = wanted - held
        if held - wanted or (lost and not self.allow_missing):
            raise ValueError(f"{path} is there already and holds other files ({len(held)}, not {len(wanted)}). "
                             "Move it away, or name another archive with -o NAME.tar.gz.")
        print(f"{path}: there already, {len(held):,} files" + (f", {len(lost)} missing" if lost else ""), flush=True)

    def fetch(self, source):
        """A file waiting for its archive, fetched if it is not there yet,
        and the record it is."""
        path = self.waiting / source.held_as
        if path.exists():
            data = path.read_bytes()
            record = source.entry.record_of(len(data), zlib.crc32(data))
            if record:
                return path, record
        self.waiting.mkdir(parents=True, exist_ok=True)
        temp, record, _ = download(source.urls, self.waiting, source.entry)
        os.replace(temp, path)
        return path, record

    def download(self, volume, sources):
        """Fetch a volume's files; those the museum does not have as it
        lists them, by what they are held as."""
        distinct = list({s.held_as: s for s in sources}.values())
        total = sum(s.entry.size for s in distinct)
        print(f"{volume}: {len(sources):,} files, {total / 1e6:,.1f} MB", flush=True)

        def fetch(source):
            try:
                self.fetch(source)
            except (HTTPError, Damaged) as error:
                if isinstance(error, HTTPError) and error.code not in (403, 404, 410):
                    raise
                print(f"Not fetched: {source.urls[0]}: {error}", file=sys.stderr, flush=True)
                return source, False
            return source, True

        lost = set()
        done = size = 0
        said = time.monotonic()
        for source, got in in_parallel(self.jobs, fetch, distinct):
            if not got:
                lost.add(source.held_as)
            done += 1
            size += source.entry.size
            if time.monotonic() - said >= 10:
                said = time.monotonic()
                print(f"  {done:,} of {len(distinct):,}, {size / 1e6:,.1f} MB", flush=True)
        return lost

    def pack(self, path, volume, container, layout):
        now = int(time.time())
        count = sum(len(files) for _, files in layout)
        manifest = {
            "format": 1, "volume": volume, "container": container, "started": now, "full": True, "files": count,
            # Everyone may read them; the archive names no owner.
            "drawers": [{"name": p[0], "owner": "", "pageLimit": 0, "access": [["*:*:*", 1]]} for p, _ in layout if len(p) == 1],
        }
        part = path.with_name(f".{path.name}.part")
        try:
            with tarfile.open(part, "w:gz", format=tarfile.GNU_FORMAT, compresslevel=6) as tar:

                def add(name, stamp, size=0, data=None):
                    info = tarfile.TarInfo(name)
                    info.mtime, info.size = max(stamp, 0), size
                    if data is None:
                        info.type, info.mode = tarfile.DIRTYPE, 0o755
                    tar.addfile(info, data)

                def text(name, lines):
                    add(name, now, len(lines), io.BytesIO(lines))

                text("Backup.json", json.dumps(manifest, indent=2).encode() + b"\n")
                for parts, files in layout:
                    here = "/".join(map(host_name, parts))
                    ready = [(host, name, version, *self.fetch(source)) for host, name, version, source in files]
                    add(here, now)
                    if files:
                        text(f"{here}/{SIDECAR}", "".join(attributes(h, n, v, r) for h, n, v, _, r in ready).encode())
                    for host, _, _, waiting, record in ready:
                        with waiting.open("rb") as data:
                            add(f"{here}/{host}", record.made, record.size, data)
            os.replace(part, path)
        finally:
            part.unlink(missing_ok=True)
        print(f"{path}: {count:,} files, {path.stat().st_size / 1e6:,.1f} MB", flush=True)


FONT_TOP = directory_url("indigo/fonts/top")
# The latest Indigo DFs give the IFS filenames, versions and creation
# times expected by BringOver. The PCedar CD uses lowercase, unversioned names.
FONT_EXPORTS = {
    "TiogaFonts.df!5": ("Fonts>TiogaFonts", directory_url("_cdcsl_93-16_/1/cedar/imagerfonts/xerox/tiogafonts")),
    "PressFonts.df!1": ("PressFonts", directory_url("indigo/pressfonts")),
    "FontMetrics.df!2": ("Fonts>FontMetrics", directory_url("cyan/cedarfonts/fontmetrics")),
}


def cedar_fonts(output, catalogue):
    """Cedar 6.1's font DFs and what they export, as the file drawers
    CedarFonts, Fonts and PressFonts of Cyan."""
    def sources(base):
        if base not in catalogue:
            raise ValueError(f"No font files in catalogue for {base}")
        return {entry.name.lower(): entry for entry in catalogue[base][2]}

    top = sources(FONT_TOP)
    definitions = []
    for name in (*FONT_EXPORTS, "FontMetrics.df!1"):
        if name.lower() not in top:
            raise ValueError(f"Missing {FONT_TOP}{name}")
        definitions.append(top[name.lower()])
    # The installer starts under <CedarFonts>. The DFs name themselves
    # under <Fonts>, so both directories must be visible over Pup FTP.
    for drawer in ("CedarFonts", "Fonts"):
        yield Folder(FONT_TOP, "Cyan", [drawer, "Top"], definitions)
    for df, (directory, base) in FONT_EXPORTS.items():
        text = output.read("Cyan", ["CedarFonts", "Top"], df)
        _, marker, body = text.partition(f"Exports [Fonts]<{directory}>")
        if not marker:
            raise ValueError(f"{df}: missing export {directory}")
        files = sources(base)
        entries = []
        names = {}
        for line in body.splitlines():
            if not line.strip() or line.startswith("--"):
                continue
            match = re.fullmatch(r"\s+(\S+!\d+)\s+(\d+-\w+-\d\d \d+:\d+:\d+ \w+)\s*", line)
            if not match:
                raise ValueError(f"{df}: unexpected export {line!r}")
            name, date = match.groups()
            source = files.get(name.lower()) or files.get(name.split("!")[0].lower())
            if source is None:
                raise ValueError(f"{df}: missing {name} in {base}")
            names[component(name)] = source.name
            stamp = timestamp(date)
            entries.append(source._replace(name=name, made=stamp, others=tuple(o._replace(made=stamp) for o in source.others)))
        if not entries:
            raise ValueError(f"{df}: empty export {directory}")
        yield Folder(base, "Cyan", directory.split(">"), entries, source_names=names)
    print("The fonts are in the file drawers CedarFonts, Fonts and PressFonts. XC1-2-2-Fonts.df is absent from PARC.")


def preset_files(preset):
    catalogue = (Path(__file__).resolve().parent.parent / "presets" / "boot-presets.txt").read_text(encoding="utf-8")
    blocks = {block.split()[0]: block.splitlines()[1:] for block in catalogue.strip().split("\n\n")}
    if preset not in blocks:
        raise ValueError("Choose a preset from " + ", ".join(blocks))
    files = [line.split(maxsplit=2)[2] for line in blocks[preset] if not line.startswith("from ")]
    if preset in ("1132-lisp", "1100-alto"):
        # NewOs.boot and NewUserDisk.cm fetch Alto OS and disk tools over Pup FTP.
        files.extend("[_CD8_]<alto>" + name for name in
                     ("EXECUTIVE.RUN", "FTP.RUN", "SYSFONT.AL",
                      "INSTALLSWAT.RUN", "SYS.ERRORS", "CreateFile.run"))
    if preset == "1100-klamath":
        # Othello installs the disk versions over FTP after the AlphaMesa boot.
        files.extend("[_CD8_]<portola>Klamath>" + name for name in
                     ("D0.germ", "InitialPilotD0.eb", "CoPilotD0.boot", "TajoD0.boot"))
    for path in files:
        if path.startswith("<"):
            print(f"Supply separately from your media: {path}", file=sys.stderr)
            continue
        directory, leaf = path.rsplit(">", 1)
        url = directory_url(directory)
        if ".dm!" in url:
            url = url.rstrip("/") + "_/"
        yield url, leaf


def folders(args, output):
    """The directories selected, with the files wanted of each."""
    selected = {path_of(base) for base in args.selections}
    files = {path_of(base): {name.lower() for name in names} for base, names in args.files.items()}
    fonts = {path_of(FONT_TOP), *(path_of(base) for _, base in FONT_EXPORTS.values())} if args.cedar_fonts else set()
    # What a selection is in, should it be a file.
    parents = {path: path.rstrip("/").rpartition("/")[0] + "/" for path in selected}

    def whole(path):
        return path in selected if args.shallow else path.startswith(tuple(selected))

    found = catalogued(lambda path: whole(path) or path in files or path in parents.values() or path in fonts)
    for path, parent in parents.items():
        if not any(path_of(base).startswith(path) for base in found):
            files.setdefault(parent, set()).add(unquote(path[len(parent):-1]))
    for base, (server, parts, entries) in sorted(found.items()):
        path = path_of(base)
        # A file named without its version is wanted in all of them.
        named = [{e.name.lower(), split_version(e.name)[0].lower()} for e in entries]
        wanted = [e for e, names in zip(entries, named) if names & files.get(path, set())
                  or whole(path) and (not args.match or any(fnmatch.fnmatchcase(e.name, pattern) for pattern in args.match))]
        if path in files:
            files[path] = files[path].difference(*named)
        if wanted:
            yield Folder(base, server, parts, wanted)
    missing = [path + name for path, names in files.items() for name in sorted(names)]
    if missing:
        raise ValueError(f"The museum does not have {', '.join(missing)}")
    if args.cedar_fonts:
        yield from cedar_fonts(output, found)


def everything():
    """Every file of both archives, volume by volume."""
    volumes = {}
    for base, (server, parts, entries) in sorted(catalogued(lambda _: True).items()):
        volumes.setdefault(server.lower(), []).append(Folder(base, server, parts, entries))
    entries = [e for folders in volumes.values() for f in folders for e in f.entries]
    print(f"{len(volumes)} volumes, {len(entries):,} files, {sum(e.size for e in entries) / 1e9:.1f} GB", flush=True)
    return volumes.values()


def arguments():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("-o", "--output", type=Path, required=True,
                        help="folder for the archives, or the name of one (NAME.tar.gz)")
    parser.add_argument("--plain-dir", action="store_true",
                        help="write folders with MANIFEST.tsv and dircase.tsv, not archives")
    parser.add_argument("--everything", action="store_true",
                        help="fetch the entire PARC archive and what only the Alto archive has, one archive per volume")
    parser.add_argument("--allow-missing", action="store_true",
                        help="write an archive without the files that the museum lists but does not have")
    parser.add_argument("-j", "--jobs", type=int, default=4, metavar="N",
                        help="parallel file transfers, 1 to 16 (default: 4)")
    parser.add_argument("--shallow", action="store_true", help="exclude files in subdirectories")
    parser.add_argument("--cedar-fonts", action="store_true",
                        help="add the Cedar 6.1 installer font definitions and their exports to Cyan")
    parser.add_argument("--match", action="append", help="optional filename glob, including !version (repeatable)")
    parser.add_argument("--preset", action="append", default=[], help="fetch the named boot files and startup dependencies, e.g. 1132-cedar61")
    parser.add_argument("selections", nargs="*", metavar="selection",
                        help="server, server/directory/subdirectory, [Server]<Directory>Subdirectory> or the page's address; "
                             "a file by its name, with a !version or in every version")
    args = parser.parse_args()
    if not 1 <= args.jobs <= 16:
        parser.error("--jobs must be between 1 and 16")
    if args.everything and (args.selections or args.preset or args.cedar_fonts or args.match or args.shallow):
        parser.error("--everything takes no selection")
    if args.everything and args.output.name.endswith(ENDINGS):
        parser.error("--everything writes an archive per volume: give a folder with -o")
    # What is wanted of each volume, for the archives' names.
    args.files, args.scopes = {}, {}

    def scope(base, *leaf):
        server, *path = (unquote(p).lower() for p in urlsplit(base).path.strip("/").split("/"))
        args.scopes.setdefault(server, []).append((*path, *leaf))

    for preset in args.preset:
        for base, name in preset_files(preset):
            args.files.setdefault(base, set()).add(name)
            scope(base, name)
    args.selections = [directory_url(selection) for selection in args.selections]
    for base in args.selections:
        scope(base)
    if not (args.everything or args.files or args.selections or args.cedar_fonts):
        if args.preset:
            print("All selected boot files require your own media. Select each <Boot> row in Dunnock and click Choose file.")
            sys.exit()
        parser.error("Select what to fetch, or --everything.")
    return args


def main():
    args = arguments()
    output = (PlainDir if args.plain_dir else Archives)(args)
    count = 0
    for volume in everything() if args.everything else [folders(args, output)]:
        count += sum(output.put(files) for files in volume)
        output.finish()
    if not count:
        sys.exit("No files matched the selection.")
    output.close()
    print(f"{count:,} files")


if __name__ == "__main__":
    try:
        main()
    except HTTPError as error:
        sys.exit(f"{error.url}: {error}")
    except KeyboardInterrupt:
        sys.exit("Interrupted. Repeat the command to go on.")
    except (OSError, ValueError) as error:
        sys.exit(str(error))
