import sys, re
def lines(f): return [b.split("\n", 2)[2].replace("\n", " / ") for b in open(f, encoding="utf-8-sig").read().replace("\r", "").strip().split("\n\n")]
for a, b in zip(lines(sys.argv[1]), lines(sys.argv[2])): print(f"PAR {a}  =>  {b}")
