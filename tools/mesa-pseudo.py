#!/usr/bin/env python3
"""Turn `mesatools dis` listings of symbol-less Mesa code into readable pseudo-code.

    mesa-pseudo.py ALL.dis MODULE [ENTRY...]

Mesa's evaluation stack is empty at each call but for the arguments, so the
whole stack is a call's arguments; what is popped after one is its results,
`r1` the last word.  L = local frame, G = global frame, `.n` = word n of a
record, `{p:s}` = s bits from bit p, `@` = address of, `&proc` = descriptor.
"""
import re
import sys

LINE = re.compile(r"^ +([0-9a-f]+): ((?:[0-9a-f]{2} )*[0-9a-f]{2})\s+(\S.*)$")
JUMP1 = {"JZ": "=", "JNZ": "#"}
JUMP2 = {"JEB": "=", "JNEB": "#", "JLB": "<", "JGEB": ">=", "JGB": ">", "JLEB": "<=",
         "JULB": "<u", "JUGEB": ">=u", "JUGB": ">u", "JULEB": "<=u"}
BINARY = {"ADD": "+", "SUB": "-", "AND": "AND", "IOR": "OR", "XOR": "XOR", "SDIV": "/",
          "UDIV": "/", "SHIFT": "SHIFT"}
DOUBLE = {"DADD": "+", "DSUB": "-", "DAND": "AND", "DIOR": "OR", "DXOR": "XOR", "DMUL": "*",
          "SDDIV": "/", "UDDIV": "/"}
SILENT = {"NOOP", "CATCH", "STC", "BRK"}


def module(path, name):
    """The listing of one module: links, entries and code bytes."""
    links, entries, code, starts, on = {}, [], {}, {}, False
    for line in open(path, errors="replace"):
        line = line.rstrip("\n")
        if line.startswith("-- ") and "  (" in line and not line.startswith("-- code"):
            on = line[3:].split("  (")[0] == name
        if not on:
            continue
        if m := re.match(r"--\s+(\d+): (.*)", line):
            links[int(m[1])] = re.sub(r" \((proc|var|signal|.*)\)$", "", m[2])
        elif m := re.match(r"entry (\d+):", line):
            entries.append((int(m[1]), []))
            if at := re.search(r"\(pc 0x([0-9a-f]+)\)", line):
                starts[int(at[1], 16)] = int(m[1])
        elif m := LINE.match(line):
            pc, raw = int(m[1], 16), bytes.fromhex(m[2].replace(" ", ""))
            for i, b in enumerate(raw):
                code[pc + i] = b
            if m[3][0] != "|" and entries:
                entries[-1][1].append((pc, raw, m[3].split(";")[0].split(), m[3]))
    return links, entries, code, starts


def paren(e):
    return e if re.fullmatch(r"[\w.@&^\[\]{}:$]+", e) or (e[0] == "(" and e[-1] == ")" and e.count("(") == 1) else f"({e})"


class Stack:
    def __init__(self, words=()):
        self.words, self.above, self.result = list(words), [], "r"

    def push(self, *words):
        for w in words:
            self.words.append(w)
            if self.above:
                self.above.pop()

    def pop(self):
        w = self.words.pop() if self.words else None
        if w is None:
            self.under = getattr(self, "under", 0) + 1
            w = f"{self.result}{self.under}"
        self.above.append(w)
        return w

    def recover(self):
        self.words.append(self.above.pop() if self.above else "?")

    def pushd(self, e):
        self.push(("lo", e), ("hi", e))

    def pop1(self):
        w = self.pop()
        return w if isinstance(w, str) else f"{w[0]}({w[1]})"

    def popd(self):
        return pair(None, None, self)


def text(w):
    return w if isinstance(w, str) else f"{w[0]}({w[1]})"


def join(lo, hi):
    if isinstance(lo, tuple) and isinstance(hi, tuple) and lo[1] == hi[1] and (lo[0], hi[0]) == ("lo", "hi"):
        return lo[1]
    if hi == "0":
        return text(lo)
    if re.fullmatch(r"\d+", text(lo)) and re.fullmatch(r"\d+", text(hi)):
        return str(int(lo) + (int(hi) << 16))
    if m := re.fullmatch(r"(.*)\*hi", text(hi)):
        return text(lo)
    a, b = (re.fullmatch(r"(r|arg)(\d+)", text(w)) for w in (lo, hi))
    if a and b:
        return f"{b[1]}{b[2]}.{a[2]}"
    return f"[{text(lo)},{text(hi)}]"


def pair(_a, _b, st):
    hi = st.pop()
    lo = st.pop()
    return join(lo, hi)


def folded(words):
    """Stack words as an argument list, doubles put together."""
    out, i = [], 0
    while i < len(words):
        if i + 1 < len(words) and isinstance(words[i], tuple) and isinstance(words[i + 1], tuple) \
                and words[i][1] == words[i + 1][1] and words[i][0] == "lo":
            out.append(words[i][1])
            i += 2
        else:
            out.append(text(words[i]))
            i += 1
    return ", ".join(out)


def field(at, spec):
    pos, size = spec >> 4, (spec & 15) + 1
    return f"{at}{{{pos}:{size}}}"


def offset(p, n):
    if p.startswith("@"):
        if m := re.fullmatch(r"@([LG])(\d+)", p):
            return f"{m[1]}{int(m[2]) + n}"
    if m := re.fullmatch(r"\(?(.*) \+ (\d+)\)?", p):
        if m[1].count("(") == m[1].count(")"):
            return f"{paren(m[1])}.{int(m[2]) + n}"
    return f"{paren(p)}.{n}"


def constant(code, word, count):
    try:
        raw = bytes(code[2 * word + i] for i in range(2 * int(count)))
    except (KeyError, ValueError):
        return f"code[{word}]"
    shown = "".join(chr(b) if 32 <= b < 127 else "." for b in raw)
    return f"code{{{raw.hex()} '{shown}'}}" if len(raw) <= 64 else f"code{{'{shown}'}}"


def plus(a, n):
    if n == 0:
        return a
    if re.fullmatch(r"-?\d+", a):
        return str(int(a) + n)
    if m := re.fullmatch(r"@([LG])(\d+)", a):
        return f"@{m[1]}{int(m[2]) + n}"
    return f"{paren(a)} {'+' if n > 0 else '-'} {abs(n)}"


def binary(a, op, b):
    if re.fullmatch(r"\d+", a) and re.fullmatch(r"\d+", b) and op in "+-":
        return str(int(a) + int(b) if op == "+" else int(a) - int(b))
    return f"{paren(a)} {op} {paren(b)}"


def entry(mod, number, lines, links, code, starts, known, show):
    """One procedure.  The first pass finds what the stack holds at the
    targets of jumps back (`known`), the second one prints."""
    out, joins, labels = [], {}, set()
    st = Stack()
    st.result = "arg"
    live = True

    def local(pc):
        return f"{mod}.{starts[pc]}" if pc in starts else f"local {pc:x}"

    def say(pc, s):
        out.append((pc, s))

    def branch(target, cond, pc):
        labels.add(target)
        joins.setdefault(target, []).append(list(st.words))
        known[target] = list(st.above)
        say(pc, (f"if {cond} " if cond else "") + f"goto {target:x}")

    for index, (pc, raw, op, whole) in enumerate(lines):
        if pc in joins:
            came = [w for w in joins[pc]]
            if live:
                came.append(list(st.words))
            depth = max(len(c) for c in came)
            full = [c for c in came if len(c) == depth]
            merged = []
            for i in range(depth):
                seen = []
                for c in full:
                    if c[i] not in seen:
                        seen.append(c[i])
                merged.append(seen[0] if len(seen) == 1 else "(" + " | ".join(map(text, seen)) + ")")
            under = getattr(st, "under", 0) if live else 0
            above = st.above if live else known.get(pc, [])
            result = st.result if live else "r"
            st = Stack(merged)
            st.under, st.above, st.result = under, list(above), result
        elif not live:
            st = Stack()
            st.above = list(known.get(pc, []))
        live = True
        name, args = op[0], [int(a) for a in op[1:] if re.fullmatch(r"-?\d+", a)]
        a = args[0] if args else 0
        target = re.search(r"-> 0x([0-9a-f]+)", whole)
        target = int(target[1], 16) if target else None
        base = re.sub(r"(B|\d+)$", "", name)
        num = re.search(r"(\d+)$", name)
        n = int(num[1]) if num else a
        link = lambda k: links.get(k, f"link{k}")

        def call(what):
            nonlocal st
            say(pc, f"{what}[{folded(st.words)}]")
            st = Stack()

        if name in SILENT:
            pass
        elif name in JUMP1 or base in JUMP1 or name in ("JZ3", "JZ4", "JNZ3", "JNZ4"):
            u = st.pop1()
            branch(target, f"{u} {JUMP1[base]} 0", pc)
        elif name in ("JEBB", "JNEBB", "JEP", "JNEP"):
            u = st.pop1()
            v = raw[1] if name.endswith("BB") else raw[1] >> 4
            branch(target, f"{u} {'#' if 'N' in name else '='} {v}", pc)
        elif name in JUMP2:
            v, u = st.pop1(), st.pop1()
            branch(target, f"{u} {JUMP2[name]} {v}", pc)
        elif name in ("JDEB", "JDNEB"):
            v, u = st.popd(), st.popd()
            branch(target, f"{u} {'#' if 'N' in name else '='} {v}", pc)
        elif re.fullmatch(r"J(\d|B|W)", name):
            branch(target, None, pc)
            live = False
        elif name in ("JIB", "JIW"):
            limit, u = st.pop1(), st.pop1()
            table = 2 * ((raw[1] << 8) + raw[2])
            cases = []
            for i in range(int(limit) if limit.isdigit() else 0):
                try:
                    d = code[table + i] if name == "JIB" else (code[table + 2 * i] << 8) + code[table + 2 * i + 1]
                except KeyError:
                    break
                cases.append(f"{i}:{pc + d:x}")
                labels.add(pc + d)
                joins.setdefault(pc + d, []).append(list(st.words))
            say(pc, f"case {u} of {' '.join(cases)}")
        elif base in ("LL", "LG") :
            st.push(f"{base[1]}{n}")
        elif base in ("LLD", "LGD"):
            st.pushd(f"{base[1]}{n}")
        elif base in ("SL", "PL", "SG"):
            v = st.pop1()
            kept = f"{'G' if base == 'SG' else 'L'}{n}"
            say(pc, f"{kept} = {v}")
            st.above[-1] = kept
            if base == "PL":
                st.recover()
        elif base in ("SLD", "PLD", "SGD"):
            v = st.popd()
            kept = f"{'G' if base == 'SGD' else 'L'}{n}"
            say(pc, f"{kept}d = {v}")
            st.above[-2:] = [("hi", kept), ("lo", kept)]
            if base == "PLD":
                st.recover()
                st.recover()
        elif name in ("R0", "R1", "RB", "RL0", "RLB"):
            p = st.popd() if name.startswith("RL") else st.pop1()
            st.push(offset(p, n))
        elif name in ("RD0", "RDB", "RDL0", "RDLB"):
            p = st.popd() if name.startswith("RDL") else st.pop1()
            st.pushd(offset(p, n))
        elif name in ("W0", "WB", "WLB"):
            p = st.popd() if name == "WLB" else st.pop1()
            say(pc, f"{offset(p, n)} = {st.pop1()}")
        elif name in ("WDB", "WDLB"):
            p = st.popd() if name == "WDLB" else st.pop1()
            say(pc, f"{offset(p, n)}d = {st.popd()}")
        elif name in ("PSB", "PSLB", "PSD0", "PSDB", "PSDLB"):
            v = st.popd() if "D" in name else st.pop1()
            long = "L" in name
            p = st.popd() if long else st.pop1()
            say(pc, f"{offset(p, n)}{'d' if 'D' in name else ''} = {v}")
            st.recover()
            if long:
                st.recover()
        elif name.startswith("RLI0"):
            st.push(f"L0.{n % 10}")
        elif name == "RLDI00":
            st.pushd("L0.0")
        elif name in ("RLIP", "RLILP", "RGIP", "RGILP"):
            st.push(f"{name[1]}{raw[1] >> 4}.{raw[1] & 15}")
        elif name in ("RLDIP", "RLDILP"):
            st.pushd(f"L{raw[1] >> 4}.{raw[1] & 15}")
        elif name in ("WLIP", "WLILP"):
            say(pc, f"L{raw[1] >> 4}.{raw[1] & 15} = {st.pop1()}")
        elif name == "WLDILP":
            say(pc, f"L{raw[1] >> 4}.{raw[1] & 15}d = {st.popd()}")
        elif name in ("RS", "RLS"):
            i = st.pop1()
            p = st.popd() if name == "RLS" else st.pop1()
            st.push(f"{paren(p)}.byte[{i}{f' + {a}' if a else ''}]")
        elif name in ("WS", "WLS"):
            i = st.pop1()
            p = st.popd() if name == "WLS" else st.pop1()
            say(pc, f"{paren(p)}.byte[{i}{f' + {a}' if a else ''}] = {st.pop1()}")
        elif name in ("R0F", "RL0F", "RF", "RLF"):
            p = st.popd() if "L" in name else st.pop1()
            st.push(field(offset(p, 0 if "0" in name else raw[1]), raw[-1]))
        elif name in ("RLIPF", "RLILPF"):
            st.push(field(f"L{raw[1] >> 4}.{raw[1] & 15}", raw[2]))
        elif name == "RLFS":
            s = st.pop1()
            p = st.popd()
            st.push(field(offset(p, int(s) >> 8), int(s) & 255) if s.isdigit() else f"{paren(p)}.field[{s}]")
        elif name in ("W0F", "WL0F", "WF", "WLF"):
            p = st.popd() if "L" in name else st.pop1()
            say(pc, f"{field(offset(p, 0 if '0' in name else raw[1]), raw[-1])} = {st.pop1()}")
        elif name == "WLFS":
            s = st.pop1()
            p = st.popd()
            f = field(offset(p, int(s) >> 8), int(s) & 255) if s.isdigit() else f"{paren(p)}.field[{s}]"
            say(pc, f"{f} = {st.pop1()}")
        elif name in ("PSF", "PS0F", "WS0F", "PSLF"):
            v = st.pop1()
            p = st.popd() if name == "PSLF" else st.pop1()
            say(pc, f"{field(offset(p, 0 if '0' in name else raw[1]), raw[-1])} = {v}")
            if name != "WS0F":
                st.recover()
            if name == "PSLF":
                st.recover()
        elif name == "LLKB":
            st.pushd(f"&{link(a)}")
        elif name == "RKIB":
            st.push(link(a) + "^")
        elif name == "RKDIB":
            st.pushd(link(a) + "^")
        elif name == "LKB":
            say(pc, f"L0 = outer frame (- {a})")
            st.pop()
        elif name == "SHIFTSB":
            v = st.pop1()
            a = a - 256 if a > 127 else a
            st.push(f"{paren(v)} {'<<' if a >= 0 else '>>'} {abs(a)}")
        elif name in ("REC", "REC2"):
            st.recover()
            if name == "REC2":
                st.recover()
        elif name == "DIS":
            st.pop()
        elif name == "DIS2":
            st.pop()
            st.pop()
        elif name == "EXCH":
            v, u = st.pop(), st.pop()
            st.push(v, u)
        elif name == "DEXCH":
            d, c, b, a_ = st.pop(), st.pop(), st.pop(), st.pop()
            st.push(c, d, a_, b)
        elif name == "DUP":
            v = st.pop()
            st.push(v, v)
        elif name == "DDUP":
            v, u = st.pop(), st.pop()
            st.push(u, v, u, v)
        elif name == "EXDIS":
            v = st.pop()
            st.pop()
            st.push(v)
        elif name == "NEG":
            st.push(f"-{paren(st.pop1())}")
        elif name in ("INC", "DEC", "ADDSB"):
            d = {"INC": 1, "DEC": -1}.get(name, a - 256 if a > 127 else a)
            st.push(plus(st.pop1(), d))
        elif name == "DINC":
            st.pushd(plus(st.popd(), 1))
        elif name in ("DBL", "TRPL"):
            st.push(f"{paren(st.pop1())}*{2 if name == 'DBL' else 3}")
        elif name == "DDBL":
            st.pushd(f"{paren(st.popd())}*2")
        elif name == "MUL":
            v, u = st.pop1(), st.pop1()
            e = f"{paren(u)}*{paren(v)}"
            st.push(("lo", e))
            st.above.append(("hi", e))
        elif name in BINARY:
            v, u = st.pop1(), st.pop1()
            e = binary(u, BINARY[name], v)
            st.push(e)
            if name in ("UDIV", "SDIV"):
                st.above.append(f"{paren(u)} MOD {paren(v)}")
        elif name in DOUBLE:
            v, u = st.popd(), st.popd()
            st.pushd(binary(u, DOUBLE[name], v))
            if name in ("UDDIV", "SDDIV"):
                e = f"{paren(u)} MOD {paren(v)}"
                st.above += [("hi", e), ("lo", e)]
        elif name == "LUDIV":
            v, u = st.pop1(), st.popd()
            st.push(f"{paren(u)} / {paren(v)}")
            st.above.append(f"{paren(u)} MOD {paren(v)}")
        elif name == "ADC":
            v, u = st.pop1(), st.popd()
            st.pushd(plus(u, int(v)) if v.isdigit() else binary(u, "+", v))
        elif name == "ACD":
            u, v = st.popd(), st.pop1()
            st.pushd(plus(u, int(v)) if v.isdigit() else binary(u, "+", v))
        elif name == "AL0IB":
            st.push(plus("L0", a))
        elif name in ("DCMP", "UDCMP"):
            v, u = st.popd(), st.popd()
            st.push(f"compare({u}, {v})")
        elif name == "LIN1":
            st.push("-1")
        elif name == "LINI":
            st.push("0x8000")
        elif name == "LINB":
            st.push(str(a - 256))
        elif name == "LIHB":
            st.push(str(raw[1] << 8))
        elif name == "LID0":
            st.push("0", "0")
        elif name == "LIW":
            st.push(str((raw[1] << 8) + raw[2]))
        elif base == "LI":
            st.push(str(n if num else raw[1]))
        elif name in ("LAW", "GAW", "LGAW"):
            e = f"@{'L' if name == 'LAW' else 'G'}{(raw[1] << 8) + raw[2]}"
            st.pushd(e) if name == "LGAW" else st.push(e)
        elif base in ("LA", "GA", "LGA"):
            e = f"@{'L' if base == 'LA' else 'G'}{n}"
            st.pushd(e) if base == "LGA" else st.push(e)
        elif name == "LP":
            st.pushd(st.pop1())
        elif base == "EFC":
            call(link(n))
        elif name == "LFC":
            call(local((raw[1] << 8) + raw[2]))
        elif name == "SFC":
            p = st.popd()
            call(f"({p})")
        elif name == "KFCB":
            call({35: "RAISE", 34: "SIGNAL"}.get(a, f"kernel{a}"))
        elif name == "DESC":
            st.pushd("&" + local((raw[-2] << 8) + raw[-1]))
        elif name == "RET":
            say(pc, f"return [{folded(st.words)}]" if st.words or not getattr(st, "under", 0) else "return (the call's results)")
            live = False
            st = Stack()
        elif name in ("BLT", "BLTL"):
            d = st.popd() if name == "BLTL" else st.pop1()
            c = st.pop1()
            s = st.popd() if name == "BLTL" else st.pop1()
            say(pc, f"copy {d} <- {s} ({c} words)")
        elif name in ("BLTC", "BLTCL"):
            d = st.popd() if name == "BLTCL" else st.pop1()
            c, s = st.pop1(), st.pop1()
            say(pc, f"copy {d} <- {constant(code, int(s), c) if s.isdigit() else f'code[{s}]'} ({c} words)")
        elif name == "BLEL":
            d, c = st.popd(), st.pop1()
            st.push(f"same({d}, {st.popd()}, {c} words)")
        elif name == "BLECL":
            d, c, s = st.popd(), st.pop1(), st.pop1()
            st.push(f"same({d}, {constant(code, int(s), c) if s.isdigit() else s}, {c} words)")
        elif name == "BNDCK":
            limit = st.pop1()
            v = st.pop1()
            say(pc, f"check {v} < {limit}")
            st.push(v)
        elif name in ("RC/L", "RCFS"):
            s = st.pop1()
            st.push(f"code[{s}{f' + {a}' if a else ''}]")
        elif name in ("ME", "MX"):
            say(pc, f"{'enter' if name == 'ME' else 'leave'} monitor {st.popd()}")
            if name == "ME":
                st.push("entered")
        elif name == "FF":
            # A frame fragment: the block of words named by its size index.
            st.push(f"frame({a})")
        elif name in ("DI", "EI"):
            pass
        else:
            say(pc, f"{name} {' '.join(op[1:])} [{folded(st.words)}]")
            if name in ("NC", "BC"):
                st = Stack()
    if not show:
        return
    print(f"\n{mod}.{number}:")
    shown = sorted(set(labels))
    k = 0
    for pc, s in out:
        while k < len(shown) and shown[k] <= pc:
            print(f" {shown[k]:x}:")
            k += 1
        print(f"    {s}")
    while k < len(shown):
        print(f" {shown[k]:x}:")
        k += 1


def main():
    path, name, *numbers = sys.argv[1:]
    links, entries, code, starts = module(path, name)
    for number, lines in entries:
        if not numbers or str(number) in numbers:
            known = {}
            for show in (False, True):
                entry(name, number, lines, links, code, starts, known, show)


main()
