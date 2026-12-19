"""Print the timing medians of several measurement cells side by side.

A "cell" is one combination of source revision and build settings; each cell's
harness output is a file of DC_ lines. This prints one markdown table with a
row per measured quantity and a column per cell, so that the same quantity can
be read across builds. It copies medians; it computes nothing except the
optional ratio column.

Usage:
  python3 -I -B tools/cell_table.py [--ratio A/B] NAME=DC_LINES_FILE [NAME=FILE ...]
  python3 -I -B tools/cell_table.py --selftest

--ratio A/B adds a column with cell A's value divided by cell B's.
All times are in milliseconds.
"""
import sys


def fields(line):
    out = {}
    for tok in line.split()[1:]:
        if "=" in tok:
            key, value = tok.split("=", 1)
            out[key] = value
    return out


def shape(f):
    parts = [f.get("part", "?")]
    for key in ("inputs", "outputs", "layers"):
        if key in f and f[key] != "0":
            parts.append("%s %s" % (f[key], key))
    return ", ".join(parts)


def load_lines(lines):
    """Return {(shape, quantity): milliseconds} in first-seen order."""
    out = {}
    for line in lines:
        line = line.strip()
        if line.startswith("DC_PROVE"):
            f = fields(line)
            if float(f.get("blinds_median_ms", "0")) > 0:
                out[(shape(f), "prepare blinds")] = float(f["blinds_median_ms"])
            out[(shape(f), "prove")] = float(f["median_ms"])
        elif line.startswith("DC_VERIFY"):
            f = fields(line)
            batch, threads = f.get("batch", "1"), f.get("threads", "1")
            if batch == "1" and threads == "1":
                quantity = "verify alone"
            elif threads == "1":
                quantity = "verify, batch of %s, per proof" % batch
            else:
                quantity = "verify, %s threads each a batch of %s, per proof" % (threads, batch)
            out[(shape(f), quantity)] = float(f.get("per_proof_ms", f["median_ms"]))
    return out


def fmt(ms):
    if ms >= 100:
        return "{:,.1f}".format(ms)
    return "{:.2f}".format(ms)


def table(cells, ratio=None):
    """cells: list of (name, {(shape, quantity): ms}). Returns markdown lines."""
    keys = []
    for _, data in cells:
        for key in data:
            if key not in keys:
                keys.append(key)
    names = [name for name, _ in cells]
    head = ["what", "quantity (ms)"] + names
    if ratio:
        head.append("%s / %s" % ratio)
    lines = ["| " + " | ".join(head) + " |", "|" + "---|" * len(head)]
    lookup = dict(cells)
    for key in keys:
        row = [key[0], key[1]]
        for name in names:
            row.append(fmt(lookup[name][key]) if key in lookup[name] else "not run")
        if ratio:
            a, b = lookup[ratio[0]].get(key), lookup[ratio[1]].get(key)
            row.append("%.3f" % (a / b) if a is not None and b else "")
        lines.append("| " + " | ".join(row) + " |")
    return lines


def selftest():
    sample = [
        "DC_PROVE  leg=256 part=fcmp inputs=2 layers=8 runs=3 blinds_median_ms=225.278 median_ms=1766.087",
        "DC_VERIFY leg=256 part=fcmp inputs=2 layers=8 batch=1 threads=1 runs=9 median_ms=36.874 per_proof_ms=36.874",
        "DC_VERIFY leg=256 part=fcmp inputs=2 layers=8 batch=16 threads=6 runs=3 median_ms=219.436 per_proof_ms=2.286",
        "DC_TAMPER leg=256 part=fcmp inputs=2 layers=8 case=byte_first rejected=true",
    ]
    other = load_lines(["DC_PROVE leg=256 part=sal inputs=1 layers=0 runs=3 blinds_median_ms=0.000 median_ms=0.44"])
    assert other == {("sal, 1 inputs", "prove"): 0.44}
    data = load_lines(sample)
    assert data[("fcmp, 2 inputs, 8 layers", "prove")] == 1766.087
    assert data[("fcmp, 2 inputs, 8 layers", "prepare blinds")] == 225.278
    assert data[("fcmp, 2 inputs, 8 layers", "verify alone")] == 36.874
    assert data[("fcmp, 2 inputs, 8 layers", "verify, 6 threads each a batch of 16, per proof")] == 2.286
    assert len(data) == 4
    slow = {("fcmp, 2 inputs, 8 layers", "prove"): 43420.0}
    out = table([("fast", data), ("slow", slow)], ratio=("fast", "slow"))
    assert out[0] == "| what | quantity (ms) | fast | slow | fast / slow |"
    assert "| fcmp, 2 inputs, 8 layers | prove | 1,766.1 | 43,420.0 | 0.041 |" in out
    assert "| fcmp, 2 inputs, 8 layers | verify alone | 36.87 | not run |  |" in out
    assert fmt(99.994) == "99.99" and fmt(100.0) == "100.0"
    print("selftest ok")


def main(argv):
    if argv == ["--selftest"]:
        selftest()
        return 0
    ratio = None
    if argv and argv[0] == "--ratio":
        a, b = argv[1].split("/", 1)
        ratio = (a, b)
        argv = argv[2:]
    if not argv or any("=" not in a for a in argv):
        sys.stderr.write(__doc__)
        return 2
    cells = []
    for arg in argv:
        name, path = arg.split("=", 1)
        with open(path) as handle:
            cells.append((name, load_lines(handle)))
    if ratio and not all(r in dict(cells) for r in ratio):
        sys.stderr.write("--ratio names a cell that was not given\n")
        return 2
    print("\n".join(table(cells, ratio)))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
