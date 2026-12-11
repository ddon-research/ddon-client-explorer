"""Apply a backlog revalidation round's verdicts to the specs' tasks.md files (ddon-backlog-revalidate).

One script for every round: it reads the slices' TSVs in the fixed contract (SKILL.md, "The TSV"),
the coordinator's rulings in the same contract, and the plan headings' TSV, checks them all first,
and writes nothing when one row is wrong.

Usage (from any directory; paths are C:/... in Git Bash):
  python -X utf8 -I apply.py --round 036-3 --date 2026-12-02 \
      --tasks 036=C:/.../specs/036-packet-io/tasks.md --tasks 037=C:/.../specs/037-client-explorer/tasks.md \
      [--rulings rulings.tsv] [--headings headings.tsv] [--dry] verdicts-a.tsv verdicts-b.tsv ...

Verdicts and what the script does with each item (the item stays where it is unless moved):
  done, obsolete, duplicate  `- [ ]` becomes `- [x]`, with `(closed DATE, revalidation ROUND: VERDICT: REASON'S FIRST SENTENCE)`;
                             a duplicate names the item it keeps (`destination`), which must exist.
  reword, stale-marker       the text after the id and priority tag becomes `new_text`; `(reworded DATE, revalidation ROUND)`.
  defer                      moved to the end of `### Deferred` (made before `### Closed` when absent).
  promote                    moved to the end of the section whose heading is `destination` (any level).
  keep, excluded             untouched.
Each tasks.md is rewritten through a temporary file and os.replace, retried on a Windows lock.
"""
import argparse
import csv
import os
import re
import sys
import time

COLUMNS = ['spec', 'id', 'verdict', 'destination', 'next', 'new_text', 'reason', 'evidence']
HEAD_COLUMNS = ['spec', 'heading', 'status', 'text']
VERDICTS = {'done', 'obsolete', 'duplicate', 'stale-marker', 'keep', 'reword', 'defer', 'promote', 'excluded'}
CLOSING = {'done', 'obsolete', 'duplicate'}
NEEDS_NEXT = {'keep', 'reword', 'stale-marker', 'promote'}
NEXT = re.compile(r'^(ready [SML]: .+|research: .+|blocked: .+)$')
ID = re.compile(r'^B\d+$')
ITEM = re.compile(r'^- \[([ x\-])\] (B\d+)\b ?')
PRIO = re.compile(r'^(?:\*\*\[high\]\*\*|\[(?:high|medium|low)\]) ')
STATUSES = {'open', 'done', 'paused', 'ended', 'obsolete'}


def read_tsv(path, columns):
    with open(path, encoding='utf-8', newline='') as f:
        r = csv.reader(f, delimiter='\t', quoting=csv.QUOTE_NONE)
        rows = list(r)
    if not rows or rows[0] != columns:
        sys.exit(f'{path}: the header must be exactly {"\t".join(columns)!r}, found {rows[0] if rows else None!r}')
    out = []
    for n, row in enumerate(rows[1:], 2):
        if not any(row):
            continue
        if len(row) != len(columns):
            sys.exit(f'{path}:{n}: {len(row)} columns, the contract has {len(columns)} (a tab or newline inside a field?)')
        d = dict(zip(columns, (c.strip() for c in row)))
        d['_at'] = f'{path}:{n}'
        out.append(d)
    return out


def check(r):
    errs = []
    if not ID.match(r['id']):
        errs.append(f'id {r["id"]!r} is not B<number>')
    v = r['verdict']
    if v not in VERDICTS:
        errs.append(f'verdict {v!r} is not one of {sorted(VERDICTS)}')
    if v in ('reword', 'stale-marker') and not r['new_text']:
        errs.append(f'{v} needs new_text: the full new item text, without the checkbox, id and priority tag')
    if v not in ('reword', 'stale-marker') and r['new_text']:
        errs.append(f'new_text is only for reword and stale-marker, not {v}')
    if r['new_text'] and (r['new_text'].startswith('"') or ITEM.match(r['new_text']) or re.match(r'^B\d+ ', r['new_text'])):
        errs.append('new_text starts with a quote, a checkbox or the id: give the bare text')
    if v == 'duplicate' and not ID.match(r['destination']):
        errs.append('duplicate needs destination: the id of the item that stays')
    if v == 'promote' and not r['destination']:
        errs.append('promote needs destination: the heading text of the section it moves to')
    light = v == 'keep' and r['reason'] == 'deferred, unchanged' and not r['next']
    if v in NEEDS_NEXT and not light and not NEXT.match(r['next']):
        errs.append(f'{v} needs next: "ready S|M|L: <first step>", "research: <question>" or "blocked: <on what>"')
    if v in CLOSING | {'defer', 'excluded'} and r['next']:
        errs.append(f'next is empty for {v}')
    if not r['reason']:
        errs.append('reason is empty')
    return [f'{r["_at"]}: {r["id"]}: {e}' for e in errs]


def first_sentence(s, limit=240):
    cut = re.search(r'(?<=[a-z0-9)`])\. ', s)
    s = s[:cut.start() + 1] if cut else s
    return s if len(s) <= limit else s[:limit - 1].rstrip() + '...'


class Tasks:
    def __init__(self, path):
        self.path = path
        text = open(path, encoding='utf-8', newline='').read()
        self.eol = '\r\n' if '\r\n' in text else '\n'
        self.lines = text.split(self.eol)

    def find(self, bid):
        hits = [i for i, l in enumerate(self.lines) if (m := ITEM.match(l)) and m.group(2) == bid]
        if len(hits) != 1:
            raise LookupError(f'{bid}: {len(hits)} lines in {self.path} (want 1)')
        return hits[0]

    def block(self, i):
        j = i + 1
        while j < len(self.lines) and self.lines[j].startswith('  ') and self.lines[j].strip():
            j += 1
        return i, j

    def heading(self, title):
        hits = [i for i, l in enumerate(self.lines) if re.match(r'^#{2,5} ', l) and l.lstrip('#').strip() == title]
        if len(hits) != 1:
            raise LookupError(f'heading {title!r}: {len(hits)} in {self.path} (want 1)')
        return hits[0]

    def section_end(self, h):
        level = len(self.lines[h]) - len(self.lines[h].lstrip('#'))
        for j in range(h + 1, len(self.lines)):
            m = re.match(r'^(#{1,6}) ', self.lines[j])
            if m and len(m.group(1)) <= level:
                return j
        return len(self.lines)

    def move_to_end_of(self, i, h_title, create_before=None):
        a, b = self.block(i)
        blk = self.lines[a:b]
        del self.lines[a:b]
        try:
            h = self.heading(h_title)
        except LookupError:
            if create_before is None:
                raise
            at = next((k for k, l in enumerate(self.lines) if l.strip() == create_before), len(self.lines))
            self.lines[at:at] = [f'### {h_title}', '', '']
            h = at
        end = self.section_end(h)
        # A promoted item goes before the section's own Deferred and Closed lists (round 036-8c:
        # 037's `## Backlog` runs to the end of the file, so B2031 landed after `### Closed`).
        for k in range(h + 1, end):
            m = re.match(r'^#{1,6} (.*)', self.lines[k])
            if m and m.group(1).strip() in ('Deferred', 'Closed'):
                end = k
                break
        items = [k for k in range(h, end) if ITEM.match(self.lines[k])]
        at = self.block(items[-1])[1] if items else h + 2
        self.lines[at:at] = blk

    def write(self, dry):
        if dry:
            return
        tmp = self.path + '.apply-tmp'
        for attempt in range(8):
            try:
                with open(tmp, 'w', encoding='utf-8', newline='') as f:
                    f.write(self.eol.join(self.lines))
                os.replace(tmp, self.path)
                return
            except OSError as e:  # PermissionError, and EINVAL (Errno 22) seen on 2026-12-01
                print(f'{self.path}: locked ({e}); retry {attempt + 1}', file=sys.stderr)
                time.sleep(0.5 * (attempt + 1))
        sys.exit(f'{self.path}: still locked after 8 tries; nothing of it was written')


def main():
    p = argparse.ArgumentParser()
    p.add_argument('--round', required=True, help='the round, e.g. 036-3')
    p.add_argument('--date', required=True)
    p.add_argument('--tasks', action='append', required=True, help='SPEC=PATH, once per spec')
    p.add_argument('--rulings', help="the coordinator's rows (same contract); each replaces every slice row of its id")
    p.add_argument('--headings', action='append', default=[], help='a plan headings TSV (spec, heading, status, text); once per slice')
    p.add_argument('--dry', action='store_true')
    p.add_argument('tsv', nargs='+')
    a = p.parse_args()
    tag = f'revalidation {a.round}'
    tasks = {}
    for t in a.tasks:
        spec, _, path = t.partition('=')
        tasks[spec] = Tasks(path)

    rows = [r for f in a.tsv for r in read_tsv(f, COLUMNS)]
    rulings = read_tsv(a.rulings, COLUMNS) if a.rulings else []
    errs = [e for r in rows + rulings for e in check(r)]
    errs += [f'{r["_at"]}: spec {r["spec"]!r} has no --tasks' for r in rows + rulings if r['spec'] not in tasks]
    ruled = {(r['spec'], r['id']) for r in rulings}
    by_id = {}
    for r in rows:
        by_id.setdefault((r['spec'], r['id']), []).append(r)
    for key, rs in by_id.items():
        if len(rs) > 1 and key not in ruled and len({(r['verdict'], r['destination'], r['new_text']) for r in rs}) > 1:
            errs.append(f'{key[0]} {key[1]}: conflicting rows {[r["_at"] + " " + r["verdict"] for r in rs]}: add a ruling row')
    # A duplicate pair judged both ways ("A duplicates B" and "B duplicates A") is a conflict too.
    dups = {(r['spec'], r['id']): r['destination'] for r in rows if r['verdict'] == 'duplicate'}
    for (spec, x), y in dups.items():
        if dups.get((spec, y)) == x and (spec, x) not in ruled and (spec, y) not in ruled:
            errs.append(f'{spec} {x} and {y} each close as the other\'s duplicate: add a ruling row')
    final = {k: v[0] for k, v in by_id.items()}
    final.update({(r['spec'], r['id']): r for r in rulings})
    for (spec, bid), r in final.items():
        if spec in tasks:
            try:
                tasks[spec].find(bid)
                if r['verdict'] == 'duplicate':
                    tasks[spec].find(r['destination'])
            except LookupError as e:
                errs.append(f'{r["_at"]}: {e}')
    heads = [h for f in a.headings for h in read_tsv(f, HEAD_COLUMNS)]
    for h in heads:
        if h['status'] not in STATUSES:
            errs.append(f'{h["_at"]}: status {h["status"]!r} is not one of {sorted(STATUSES)}')
    if errs:
        print('\n'.join(errs), file=sys.stderr)
        sys.exit(f'{len(errs)} error(s); nothing written')

    counts = {}
    for (spec, bid), r in sorted(final.items()):
        t, v = tasks[spec], r['verdict']
        i = t.find(bid)
        line = t.lines[i]
        if v in CLOSING:
            if not line.startswith('- [ ]'):
                v = 'already closed'
            else:
                why = f'duplicate of {r["destination"]}' if v == 'duplicate' else v
                t.lines[i] = line.replace('- [ ]', '- [x]', 1) + f' (closed {a.date}, {tag}: {why}: {first_sentence(r["reason"])})'
        elif v in ('reword', 'stale-marker'):
            m = ITEM.match(line)
            rest = line[m.end():]
            prio = PRIO.match(rest)
            t.lines[i] = line[:m.end()] + (prio.group(0) if prio else '') + r['new_text'] + f' (reworded {a.date}, {tag})'
        elif v == 'defer':
            t.lines[i] = line + f' (deferred {a.date}, {tag})'
            t.move_to_end_of(i, 'Deferred', create_before='### Closed')
        elif v == 'promote':
            t.lines[i] = line + f' (promoted {a.date}, {tag}: {first_sentence(r["reason"], 160)})'
            t.move_to_end_of(i, r['destination'])
        counts[v] = counts.get(v, 0) + 1

    for h in heads:
        t = tasks[h['spec']]
        hs = [i for i, l in enumerate(t.lines) if l.startswith(f'### plan-{h["heading"]}:')]
        if len(hs) != 1:
            sys.exit(f'{h["_at"]}: plan-{h["heading"]}: {len(hs)} headings (want 1); the items are applied but not written')
        s = next((k for k in range(hs[0] + 1, min(hs[0] + 5, len(t.lines))) if t.lines[k].startswith('**Status:')), None)
        new = f'**Status: {h["status"]}** ({h["text"]}) ({a.date}, {tag})'
        if s is None:
            t.lines[hs[0] + 1:hs[0] + 1] = ['', new]
        else:
            t.lines[s] = new
        counts['heading'] = counts.get('heading', 0) + 1

    for t in tasks.values():
        t.write(a.dry)
    print(('dry: ' if a.dry else '') + ', '.join(f'{k} {n}' for k, n in sorted(counts.items())))


if __name__ == '__main__':
    main()
