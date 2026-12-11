# The recorded IDA export `validate --ida-export` reads (026 P25): IDA 9.5's
# jump tables and no-return facts for every function of DDOORBIS.elf, as
# corroboration counters that gate nothing (`ida.*` in the counters
# sidecar's `report` group).
#
# It copies the user's database to a private directory, opens the copy with
# headless idalib without auto-analysis, reads it, and closes it without
# saving; the original is only read (hashed and copied). It refuses a
# database whose input is not the Season 2 ELF.
#
# Output (JSON lines, in function order):
#   {"header": {"format": 1, "tool": "tools/ida/export.py", "input_sha256": …,
#               "database": …, "database_sha256": …, "ida": …, "functions": N}}
#   {"start": A, "noret": bool, "switches": [{"jump", "table", "element_size",
#    "cases", "targets"}], "noret_calls": [[site, callee], …]}
# `noret` is the function's FUNC_NORET; `noret_calls` the direct calls in it
# to a FUNC_NORET callee; a switch's `targets` are IDA's case targets, sorted
# and unique.
#
# Run it through tools/ida/export.sh, which finds the ida-domain-scripting
# venv's Python (idalib needs IDADIR):
#   bash tools/ida/export.sh [--database <.i64>] --out <file.jsonl>
import argparse
import hashlib
import json
import shutil
import sys
import tempfile
import time
from pathlib import Path
from typing import Any

ELF_SHA256 = '4236f598acc8f15893181455ed195e39dfa4dbfda4eeda8b56fcbd82312c63c0'
DATABASE = 'D:/research/DDON-binaries/IDA9.5/PS4_DDON_02020005_2016_12_21/DDOORBIS.elf.i64'


def sha256(path):
    digest = hashlib.sha256()
    with open(path, 'rb') as file:
        for block in iter(lambda: file.read(1 << 20), b''):
            digest.update(block)
    return digest.hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--database', default=DATABASE)
    parser.add_argument('--out', required=True)
    args = parser.parse_args()
    started = time.time()
    original = Path(args.database)
    database_sha256 = sha256(original)
    work = Path(tempfile.mkdtemp(prefix='ddon-ida-export-'))
    try:
        copy = work / original.name
        shutil.copyfile(original, copy)
        if sha256(copy) != database_sha256:
            sys.exit('the private copy differs from %s' % original)
        export(copy, original, database_sha256, Path(args.out))
    finally:
        shutil.rmtree(work, ignore_errors=True)
    if sha256(original) != database_sha256:
        sys.exit('%s changed during the export' % original)
    print('ida export: %s, sha256 %s, in %.1f s' % (args.out, sha256(args.out), time.time() - started))


def export(copy, original, database_sha256, out):
    import idapro

    if idapro.open_database(str(copy), run_auto_analysis=False) != 0:
        sys.exit('idalib could not open %s' % copy)
    try:
        import ida_bytes, ida_funcs, ida_idp, ida_nalt, ida_ua, ida_xref, idaapi, idautils

        input_sha256 = ida_nalt.retrieve_input_file_sha256().hex()
        if input_sha256 != ELF_SHA256:
            sys.exit('the database input is %s, not the ELF %s' % (input_sha256, ELF_SHA256))
        badaddr = idaapi.BADADDR
        functions: dict[int, dict[str, Any]] = {}
        for index in range(ida_funcs.get_func_qty()):
            function = ida_funcs.getn_func(index)
            functions[function.start_ea] = {
                'start': function.start_ea,
                'noret': bool(function.flags & ida_funcs.FUNC_NORET),
                'switches': [],
                'noret_calls': [],
            }
        for start, record in functions.items():
            for head in idautils.FuncItems(start):
                info = ida_nalt.get_switch_info(head)
                if info is None:
                    continue
                cases = ida_xref.calc_switch_cases(head, info)
                if cases is None:
                    sys.exit('IDA computes no cases for its switch at 0x%x' % head)
                record['switches'].append({
                    'jump': head,
                    'table': info.jumps,
                    'element_size': info.get_jtable_element_size(),
                    'cases': info.get_jtable_size(),
                    'targets': sorted(set(int(target) for target in cases.targets)),
                })
        insn = ida_ua.insn_t()
        for callee in sorted(start for start, record in functions.items() if record['noret']):
            for site in idautils.CodeRefsTo(callee, 0):
                if ida_ua.decode_insn(insn, site) <= 0 or not ida_idp.is_call_insn(insn):
                    continue
                if ida_xref.get_first_fcref_from(site) != callee:
                    continue
                owner = ida_funcs.get_func(site)
                if owner is not None:
                    functions[owner.start_ea]['noret_calls'].append([site, callee])
        header = {
            'format': 1,
            'tool': 'tools/ida/export.py',
            'input_sha256': input_sha256,
            'database': str(original).replace('\\', '/'),
            'database_sha256': database_sha256,
            'ida': idaapi.get_kernel_version(),
            'functions': len(functions),
        }
        with open(out, 'w', encoding='utf-8', newline='\n') as file:
            file.write(json.dumps({'header': header}, sort_keys=True) + '\n')
            for start in sorted(functions):
                record = functions[start]
                record['noret_calls'].sort()
                file.write(json.dumps(record, sort_keys=True) + '\n')
    finally:
        idapro.close_database(save=False)


if __name__ == '__main__':
    main()
