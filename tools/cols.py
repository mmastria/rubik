"""Rotations (x, y, z) live only in two side columns of an algorithm line: PRE (before the line's moves) and POST (after them)."""
ROT = lambda t: t[0] in "xyz"

def columnize(groups):
    """groups: [(kind, toks, cnt)] -> [(kind, toks, cnt, pre, post)] where toks hold no rotations."""
    out = []; pend = []                      # rotations of lone rotation groups wait to become the PRE of the next line
    for kind, toks, cnt in groups:
        runs = []                            # alternating move runs / rotation runs, in order
        for t in toks:
            r = ROT(t)
            if runs and runs[-1][0] == r: runs[-1][1].append(t)
            else: runs.append([r, [t]])
        if all(r for r, _ in runs):          # lone rotation group
            pend += [t for _, ts in runs for t in ts]; continue
        pre = pend; pend = []
        first = True
        for i, (r, ts) in enumerate(runs):
            if r:
                if i == 0: pre = pre + ts                       # leading rotation: PRE of this group's first line
                elif i == len(runs) - 1: out[-1][4].extend(ts)  # trailing rotation: POST of the group's last line
                else: pend = pend + ts                          # between two move runs: PRE of the next run
            else:
                out.append([kind, ts, cnt, pre if first else pend, []])
                if first: first = False
                else: pass
                pre = []
                if not first and out[-1][3] is pend: pend = []
        # (pend is consumed above when a later run takes it)
    if pend:                                  # rotations at the very end: POST of the last line
        out[-1][4].extend(pend)
    return [tuple(o) for o in out]
