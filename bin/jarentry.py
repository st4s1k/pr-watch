#!/usr/bin/python3
"""A file inside a dependency jar in the local Maven folder (~/.m2/repository), printed, or the jar's list: what the
version of a library the service pins really ships. The reference repos are read at their latest main, so they
cannot answer for an older version; the jar can. It only reads, and only a jar under that folder: a review's allowed
list stays tight (DECISIONS "A background session's allowed list stays tight"), so no unzip is on it.

    jarentry.py <jar>               the jar's entries, one per line
    jarentry.py <jar> <folder>/     the entries under that folder
    jarentry.py <jar> <entry>       that entry's text

Exit 1: no such entry or folder, or the entry is not text; 2: no such jar, or not one under ~/.m2/repository.
"""
import os
import sys
import zipfile
import zlib


def repository():
    """The local Maven folder, its real path."""
    return os.path.realpath(os.path.join(os.path.expanduser("~"), ".m2", "repository"))


def inside(jar):
    """The jar's real path when it is a .jar file under the local Maven folder (a link out of it does not count),
    else None."""
    real = os.path.realpath(os.path.expanduser(jar))
    return real if real.endswith(".jar") and real.startswith(repository() + os.sep) and os.path.isfile(real) else None


def names(archive, folder=""):
    """The archive's entries under `folder` ("": all), the folder itself left out."""
    return [name for name in archive.namelist() if name.startswith(folder) and name != folder]


def read(jar, entry=""):
    """(exit code, what to print on stdout, what to print on stderr) for one call."""
    real = inside(jar)
    if not real:
        return 2, "", f"jarentry.py: {jar} is not a jar under {repository()}: only the local Maven folder's jars" \
            if os.path.exists(os.path.expanduser(jar)) else f"jarentry.py: no such jar: {jar}"
    try:
        with zipfile.ZipFile(real) as archive:
            if not entry or entry.endswith("/"):
                found = names(archive, entry)
                return (0, "".join(name + "\n" for name in found), "") if found \
                    else (1, "", f"jarentry.py: no entries under {entry} in {jar}")
            data = archive.read(entry)
    except KeyError:
        return 1, "", f"jarentry.py: no {entry} in {jar}; its list: jarentry.py <jar>"
    except (zipfile.BadZipFile, zlib.error, NotImplementedError, RuntimeError, OSError, EOFError) as failure:
        return 2, "", f"jarentry.py: {jar} could not be read: {failure}"
    try:
        return 0, data.decode("utf-8"), ""
    except UnicodeDecodeError:
        return 1, "", f"jarentry.py: {entry} is not text ({len(data)} bytes)"


def main():
    args = sys.argv[1:]
    if not args or len(args) > 2 or args[0] in ("-h", "--help"):
        sys.exit(__doc__)
    code, out, err = read(*args)
    sys.stdout.write(out)
    if err:
        print(err, file=sys.stderr)
    sys.exit(code)


if __name__ == "__main__":
    main()
