#!/usr/bin/env python3
"""List the message texts SDS 12's GVDS programs carry inside them, as `mesatools unmsg` lists a file.
SDS 14 has a .messages file for each service; in SDS 12 the texts are string bodies in the program
(length, room, bytes) that follow each other in the order of their keys.
Usage: messages12.py PROGRAM FIRST_TEXT KEY   (KEY is the key of FIRST_TEXT, the first of the row)"""
import struct, sys

data, first, key = open(sys.argv[1], 'rb').read(), sys.argv[2].encode('latin1'), int(sys.argv[3])
at = data.index(struct.pack('>H', len(first)) + struct.pack('>H', len(first) + len(first) % 2) + first)
while True:
    length, room = struct.unpack_from('>HH', data, at)
    if not 0 <= room - length <= 1 or room > 4000: break
    print(f'{key:4} "{data[at + 4:at + 4 + length].decode("latin1")}"')
    at += 4 + room; key += 1
