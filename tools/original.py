"""Finding the files of the original.

They come off the floppies as `SCRANTIC.EXE` and out of the installer as
`scrantic.exe`, and only some disks think those are the same name.
"""

import os
import sys

DIR = 'original'


def find(name, folder=DIR):
    """The path of `name` in `folder`, in whatever case, or None."""
    names = os.listdir(folder) if os.path.isdir(folder) else []
    for n in sorted(names, key=lambda n: n != name):
        if n.lower() == name.lower():
            return os.path.join(folder, n)
    return None


def path(name, folder=DIR):
    """The same, but stop with an explanation if it is not there."""
    found = find(name, folder)
    if found is None:
        sys.exit('no %s in %s/ -- to unpack it: python3 tools/extract_original.py'
                 % (name, folder))
    return found


def read(name, folder=DIR):
    with open(path(name, folder), 'rb') as fh:
        return fh.read()
