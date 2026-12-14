import os
import subprocess
import sys

W = r"C:\Users\DedXecs\Desktop\WinCore X"


def g(*args, check=False):
    p = subprocess.run(["git"] + list(args), capture_output=True, text=True,
                       cwd=W, encoding="utf-8", errors="replace")
    if check and p.returncode != 0:
        print("FAILED", args)
        print(p.stdout[-1200:], p.stderr[-1200:])
        sys.exit(1)
    return p


print("temp helpers present:",
      [p for p in ["scripts/_resign_archive.py", "scripts/package-updater-archive.ps1"]
       if os.path.exists(os.path.join(W, p))])

base = g("rev-parse", "origin/main", check=True).stdout.strip()
status = g("status", "--porcelain").stdout.strip().splitlines()
print("STATUS")
print("\n".join(line for line in status if "scripts/" in line or "workflows" in line))

g("add", "--", "scripts", ".github/workflows/release.yml", check=True)

staged = g("diff", "--cached", "--name-status", base).stdout.strip().splitlines()
print("STAGED")
print("\n".join(staged))

if any("_resign" in line or "package-updater-archive.ps1" in line for line in staged):
    sys.exit("TEMP_FILE_STAGED")

tree = g("write-tree", check=True).stdout.strip()
commit = g("commit-tree", tree, "-p", base, "-m",
           "fix(release): enforce uncompressed Store (method 0) for nsis updater zip",
           check=True).stdout.strip()
print("COMMIT", commit)

push = g("push", "origin", commit + ":refs/heads/main")
print("PUSH_RC", push.returncode)
print((push.stdout + push.stderr).strip()[:600])
print("REMOTE", g("ls-remote", "origin", "refs/heads/main").stdout.strip())
