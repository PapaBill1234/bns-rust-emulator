#!/usr/bin/env python3
"""Coverage of the C++ lift by the Rust port.

Reads the bns-lift parity baseline of each exe and gives each symbol one
Rust status:

  ported    a Rust `PDB:` doc line names the symbol
  replaced  a rule in rules.tsv: the modern runtime replaces the C++ code
  override  a line in overrides/*.tsv (dropped, folded, other Rust form);
            one file for each card, so parallel cards do not conflict
  todo      none of the above: port it

Usage:
  coverage.py [--lift DIR] [--rev REV] [--write] [--check]

--write  writes docs/coverage/<Exe>.tsv and docs/coverage/summary.md
--check  exits 1 when a symbol of the baseline is not in the committed
         <Exe>.tsv (a new C++ land that the Rust side did not sync yet)
"""
import argparse, json, os, re, subprocess, sys, collections

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
EXES = ['CacheGate', 'SmartCouponDaemon', 'PostOfficeDaemon', 'LobbyGate', 'LobbyDaemon', 'GameDaemon']
OUT = os.path.join(REPO, 'docs', 'coverage')


def norm(s):
    s = re.sub(r'\s*\[[^\]]*\]$', '', s)      # overload tag [?mangled]
    s = re.sub(r'\(.*\)$', '', s)              # (args)
    return re.sub(r'\s+', '', s)


def rust_pdb_names():
    names = {}
    for root, dirs, files in os.walk(os.path.join(REPO, 'crates')):
        dirs[:] = [d for d in dirs if d != 'target']
        for f in files:
            if not f.endswith('.rs'):
                continue
            p = os.path.join(root, f)
            rel = os.path.relpath(p, REPO)
            for i, line in enumerate(open(p, encoding='utf-8', errors='ignore'), 1):
                k = line.find('PDB:')
                if k < 0:
                    continue
                for n in re.findall(r'`([^`]+)`', line[k:]):
                    names.setdefault(norm(n), f'{rel}:{i}')
    return names


def load_tsv(path):
    rows = []
    if not os.path.exists(path):
        return rows
    for line in open(path, encoding='utf-8'):
        line = line.rstrip('\n')
        if not line or line.startswith('#'):
            continue
        rows.append(line.split('\t'))
    return rows


def baseline(lift, rev, exe):
    out = subprocess.run(['git', '-C', lift, 'show', f'{rev}:Docs/Parity/baseline/{exe}.json'],
                         capture_output=True, text=True, check=True).stdout
    return json.loads(out)


def classify(lift, rev):
    pdb = rust_pdb_names()
    rules = [(re.compile(r[0]), r[1], r[2] if len(r) > 2 else '') for r in load_tsv(os.path.join(HERE, 'rules.tsv'))]
    over = {}
    odir = os.path.join(HERE, 'overrides')
    for fn in sorted(os.listdir(odir)) if os.path.isdir(odir) else []:
        if fn.endswith('.tsv'):
            for r in load_tsv(os.path.join(odir, fn)):
                over[(r[1], norm(r[0]))] = (r[2], r[3] if len(r) > 3 else '')
    result = {}
    for exe in EXES:
        rows = []
        for sym, v in sorted(baseline(lift, rev, exe).items()):
            st = v.get('status', '?')
            n = norm(sym)
            if (exe, n) in over or ('*', n) in over:
                rs, note = over.get((exe, n)) or over[('*', n)]
            elif n in pdb:
                rs, note = 'ported', pdb[n]
            else:
                for rx, rs, note in rules:
                    if rx.search(sym):
                        break
                else:
                    rs, note = 'todo', ''
            rows.append((sym, st, rs, note))
        result[exe] = rows
    return result


def main():
    ap = argparse.ArgumentParser()
    lift = os.path.join(os.path.dirname(REPO), 'bns-lift')
    if not os.path.isdir(lift):  # a worktree in bns-wt/: use the bns-lift next to bns-wt
        lift = os.path.join(os.path.dirname(os.path.dirname(REPO)), 'bns-lift')
    ap.add_argument('--lift', default=os.environ.get('BNS_LIFT', lift))
    ap.add_argument('--rev', default='main')
    ap.add_argument('--write', action='store_true')
    ap.add_argument('--check', action='store_true')
    ap.add_argument('--todo', metavar='EXE', help='print the todo symbols of one exe')
    a = ap.parse_args()
    head = subprocess.run(['git', '-C', a.lift, 'rev-parse', '--short', a.rev], capture_output=True, text=True, check=True).stdout.strip()
    res = classify(a.lift, a.rev)
    if a.todo:
        for sym, st, rs, note in res[a.todo]:
            if rs == 'todo':
                print(f'{st}\t{sym}')
        return 0
    bad = 0
    lines = [f'# Rust coverage of the C++ lift', '',
             f'Anchor: bns-lift `{head}`. Made by `tools/coverage/coverage.py --write`. Do not edit.', '',
             '| Exe | C++ symbols | ported | replaced | override | todo (MATCH) | todo (DIFF) |',
             '| --- | ---: | ---: | ---: | ---: | ---: | ---: |']
    for exe, rows in res.items():
        c = collections.Counter(r[2] if r[2] in ('ported', 'replaced', 'todo') else 'override' for r in rows if r[1] != 'EXCLUDED')
        tm = sum(1 for r in rows if r[2] == 'todo' and r[1] == 'MATCH')
        td = sum(1 for r in rows if r[2] == 'todo' and r[1] != 'MATCH' and r[1] != 'EXCLUDED')
        n = sum(1 for r in rows if r[1] != 'EXCLUDED')
        lines.append(f'| {exe} | {n} | {c["ported"]} | {c["replaced"]} | {c["override"]} | {tm} | {td} |')
        print(f'{exe:18} n={n:5} ported={c["ported"]:4} replaced={c["replaced"]:4} override={c["override"]:4} todo={tm}+{td}')
        path = os.path.join(OUT, f'{exe}.tsv')
        if a.check:
            old = {r[0] for r in load_tsv(path)}
            new = [r[0] for r in rows if r[0] not in old]
            if new:
                bad = 1
                print(f'  NEW since last sync: {len(new)}: ' + ', '.join(new[:10]))
        if a.write:
            os.makedirs(OUT, exist_ok=True)
            with open(path, 'w', encoding='utf-8') as f:
                f.write(f'# anchor bns-lift {head}\tcpp\trust\twhere\n')
                for r in rows:
                    f.write('\t'.join(r) + '\n')
    lines += ['', 'Status: `ported` = a Rust `PDB:` line names the symbol. `replaced` = a rule in `tools/coverage/rules.tsv` (the modern runtime replaces it). '
              'Other values come from `tools/coverage/overrides/*.tsv`. `todo` = not ported yet.']
    if a.write:
        open(os.path.join(OUT, 'summary.md'), 'w').write('\n'.join(lines) + '\n')
    return bad


if __name__ == '__main__':
    sys.exit(main())
