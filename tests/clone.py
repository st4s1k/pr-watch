"""Copies for the tests that share their data on APFS (`cp -c`, clonefile): a copy takes no new disk blocks until one
side is written, so a full run writes far less. Where the volume cannot clone, or a clone fails, shutil's copy is
made instead. Only for copies whose bytes the test does not change first.
"""
import os
import shutil
import subprocess


def file(source, target):
    """`source` (a file) as `target`, cloned; a link is copied as a link."""
    if os.path.islink(source):
        os.symlink(os.readlink(source), target)
    elif subprocess.run(["cp", "-c", source, target], capture_output=True).returncode:
        shutil.copy2(source, target)


def tree(source, target, ignore=None):
    """The folder `source` as `target` (new), links kept as links, files cloned; `ignore` as shutil's."""
    if ignore is None and subprocess.run(["cp", "-cR", source, target], capture_output=True).returncode == 0:
        return
    shutil.rmtree(target, ignore_errors=True)
    shutil.copytree(source, target, symlinks=True, ignore=ignore, copy_function=_each)


def _each(source, target):
    file(source, target)
    shutil.copystat(source, target, follow_symlinks=False)
    return target
