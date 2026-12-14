import json
import os
import subprocess
import sys

W = r"C:\Users\DedXecs\Desktop\WinCore X"

json.load(open(os.path.join(W, "package.json"), encoding="utf-8"))


def g(*args, check=False):
    p = subprocess.run(["git"] + list(args), capture_output=True, text=True,
                       cwd=W, encoding="utf-8", errors="replace")
    if check and p.returncode != 0:
        print("FAILED", args)
        print(p.stdout[-1200:], p.stderr[-1200:])
        sys.exit(1)
    return p


base = g("rev-parse", "origin/main", check=True).stdout.strip()
g("add", "--", "scripts/package-updater-archive.mjs", "package.json", check=True)
changed = g("diff", "--cached", "--name-status", base).stdout.strip().splitlines()
print("BASE", base)
print("\n".join(changed))

tree = g("write-tree", check=True).stdout.strip()
commit = g("commit-tree", tree, "-p", base, "-m",
           "fix(packaging): write stored (method 0) NSIS updater archive",
           check=True).stdout.strip()
print("COMMIT", commit)

push = g("push", "origin", commit + ":refs/heads/main")
print("PUSH_RC", push.returncode)
print((push.stdout + push.stderr).strip()[:600])
print("REMOTE", g("ls-remote", "origin", "refs/heads/main").stdout.strip())

for stray in ["scripts/_resign_archive.py"]:
    try:
        os.remove(os.path.join(W, stray))
        print("removed", stray)
    except FileNotFoundError:
        pass
