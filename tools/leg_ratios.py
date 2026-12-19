"""Membership-proof medians of the two legs side by side, with ratios.

Usage: python3 -I tools/leg_ratios.py DC256_LINES DC383_LINES
Reads the DC_ lines of one run per leg and prints a markdown table of the
membership proof's prove, blinds and verify medians at each shape, and the
383/256 ratio. Every figure is read from the files; nothing is scaled.
"""
import sys


def fields(line):
    out = {}
    for tok in line.split()[1:]:
        if "=" in tok:
            k, v = tok.split("=", 1)
            out[k] = v
    return out


def load(path):
    prove, verify, phase = {}, {}, {}
    with open(path) as f:
        for line in f:
            kind = line.split()[0] if line.strip() else ""
            d = fields(line) if kind.startswith("DC_") else {}
            if kind == "DC_PROVE" and d.get("part") == "fcmp":
                key = (int(d["inputs"]), int(d["layers"]))
                prove[key] = (float(d["blinds_median_ms"]), float(d["median_ms"]))
            elif kind == "DC_VERIFY" and d.get("part") == "fcmp":
                key = (int(d["inputs"]), int(d["layers"]), int(d["batch"]), int(d["threads"]))
                verify[key] = float(d["per_proof_ms"])
            elif kind == "DC_PHASE":
                phase[(int(d["inputs"]), int(d["layers"]), d["phase"])] = float(d["ms"])
    return prove, verify, phase


def row(label, a, b, unit, div=1.0):
    return "| %s | %.2f | %.2f | %.2f | measured (256); measured on our port (383); ratio computed |" % (
        label + ", " + unit, a / div, b / div, b / a)


def main(argv):
    p256, v256, ph256 = load(argv[1])
    p383, v383, ph383 = load(argv[2])
    print("| membership proof only | 256-bit leg | 383-bit leg, our port | 383 / 256 | how obtained |")
    print("|---|---|---|---|---|")
    for key in sorted(set(p256) & set(p383), key=lambda k: (-k[1], k[0])):
        n, layers = key
        name = "%d inputs, %d layers" % (n, layers)
        print(row(name + ": prepare blinds", p256[key][0], p383[key][0], "s", 1000.0))
        print(row(name + ": prove", p256[key][1], p383[key][1], "s", 1000.0))
        for (vn, vl, batch, threads) in sorted(set(v256) & set(v383)):
            if (vn, vl) != key:
                continue
            what = "verify alone" if (batch, threads) == (1, 1) else (
                "verify, batch of %d, per proof" % batch if threads == 1 else
                "verify, %d threads each a batch of %d, per proof" % (threads, batch))
            print(row(name + ": " + what, v256[(vn, vl, batch, threads)],
                      v383[(vn, vl, batch, threads)], "ms"))
    print()
    print("| inside one proof (2 inputs, 8 layers) | 256-bit leg, s | 383-bit leg, our port, s | 383 / 256 | how obtained |")
    print("|---|---|---|---|---|")
    for (n, layers, name) in sorted(set(ph256) & set(ph383)):
        if name.startswith("prove_"):
            a, b = ph256[(n, layers, name)], ph383[(n, layers, name)]
            ratio = ("%.2f" % (b / a)) if a > 0 else "n/a"
            print("| %s | %.3f | %.3f | %s | measured (256); measured on our port (383) |" % (
                name[6:], a / 1000.0, b / 1000.0, ratio))


if __name__ == "__main__":
    main(sys.argv)
