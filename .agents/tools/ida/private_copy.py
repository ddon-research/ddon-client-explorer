# An agent's private copy of the user's IDA database, the only database IDA's
# MCP server may open (026 P30b; the hook guard_ida refuses any other path).
# The server's worker saves what it opens (`save_on_close`, a save on
# shutdown, `execute_python`'s buffer flush), so it must never open the
# user's `.i64`, which is the user's GUI session; the copy's own save is
# harmless.
#
# It copies the database fresh to
# D:/ddon-client-explorer/target/ida/<name>/DDOORBIS.elf.i64, checks
# the copy's bytes against the original, opens the copy with headless idalib
# without auto-analysis to check its input SHA-256 against the Season 2 ELF
# (as export.py does), closes it without saving, checks the bytes again, and
# prints the path. The original is only read (hashed and copied).
#
# Run it through tools/ida/private_copy.sh <name> (the venv with idalib).
import argparse
import os
import re
import shutil
import stat
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from export import DATABASE, ELF_SHA256, sha256  # noqa: E402

ROOT = Path('D:/ddon-client-explorer/target/ida')
NAME = re.compile(r'[A-Za-z0-9][A-Za-z0-9_-]{0,63}')
REPARSE_POINT = getattr(stat, 'FILE_ATTRIBUTE_REPARSE_POINT', 0x400)


def copy_path(name, database=DATABASE):
    """The copy's path for `name` (letters, digits, `_` and `-`, at most 64), or None."""
    if not NAME.fullmatch(name):
        return None
    return ROOT / name / Path(database).name


def is_link(path):
    """Whether `path` itself is a symlink or a junction (any reparse point), never following it."""
    try:
        status = os.lstat(path)
    except FileNotFoundError:
        return False
    return stat.S_ISLNK(status.st_mode) or bool(getattr(status, 'st_file_attributes', 0) & REPARSE_POINT)


def replace_refusal(root, folder):
    """Why `folder` (a copy's directory in `root`) must not be deleted and remade, or None.

    026 P30b review: `rmtree` refuses a link only at its top, so a junction at or below `root`
    could delete what it points at (the user's database folder). Refused: `root` or `folder`
    reached through a link (its real path is not its own), either being a link, or anything
    in `folder` being one. Nothing is followed."""
    for path in (root, folder):
        if is_link(path):
            return '%s is a link or junction' % path
        if os.path.normcase(os.path.realpath(path)) != os.path.normcase(os.path.abspath(path)):
            return '%s resolves to %s' % (path, os.path.realpath(path))
    if os.path.lexists(folder):
        for top, dirs, files in os.walk(folder, followlinks=False):
            for entry in dirs + files:
                if is_link(os.path.join(top, entry)):
                    return '%s holds the link or junction %s' % (folder, os.path.join(top, entry))
    return None


def check_input(copy, expected_sha256):
    import idapro

    if idapro.open_database(str(copy), run_auto_analysis=False) != 0:
        sys.exit('idalib could not open %s' % copy)
    try:
        import ida_nalt

        found = ida_nalt.retrieve_input_file_sha256().hex()
    finally:
        idapro.close_database(save=False)
    if expected_sha256 and found != expected_sha256:
        sys.exit('the database input is %s, not the expected %s' % (found, expected_sha256))


def main():
    parser = argparse.ArgumentParser(description='a private copy of the IDA database for the MCP server')
    parser.add_argument('name', help="the copy's directory under target/ida (letters, digits, _ and -)")
    parser.add_argument('database_pos', nargs='?', default=None, help='optional path to the source .i64/.idb (defaults to DDOORBIS.elf.i64)')
    parser.add_argument('--database', default=None, help='path to the source .i64/.idb (defaults to DDOORBIS.elf.i64)')
    parser.add_argument('--sha256', default=None, help='optional expected input binary SHA-256 (defaults to Season 2 ELF SHA-256 for DDOORBIS.elf.i64)')
    args = parser.parse_args()
    db_arg = args.database or args.database_pos or DATABASE
    copy = copy_path(args.name, db_arg)
    if copy is None:
        sys.exit('the name %r is not letters, digits, _ and - (at most 64)' % args.name)
    original = Path(db_arg)
    expected_sha256 = args.sha256
    if expected_sha256 is None and os.path.normcase(original.name) == os.path.normcase(Path(DATABASE).name):
        expected_sha256 = ELF_SHA256
    original_sha256 = sha256(original)
    refusal = replace_refusal(ROOT, copy.parent)
    if refusal:
        sys.exit('refused, nothing deleted: %s' % refusal)
    try:
        if os.path.lexists(copy.parent):
            shutil.rmtree(copy.parent)
    except OSError as error:
        sys.exit('%s is in use (%s): reuse the open copy (list_databases) or pick another name' % (copy.parent, error))
    copy.parent.mkdir(parents=True)
    shutil.copyfile(original, copy)
    if sha256(copy) != original_sha256:
        sys.exit('the private copy differs from %s' % original)
    check_input(copy, expected_sha256)
    if sha256(copy) != original_sha256:
        sys.exit('idalib changed the copy %s' % copy)
    leftovers = sorted(p.name for p in copy.parent.iterdir() if p != copy)
    if leftovers:
        sys.exit('idalib left %s beside the copy' % ', '.join(leftovers))
    print(copy.as_posix())


if __name__ == '__main__':
    main()
