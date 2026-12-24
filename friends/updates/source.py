from pathlib import PurePosixPath
import re
import subprocess

from artifacts import FIRST, ROOT, SECRET, git, run, require, tag
from distribution import GITHUB, REPO

MAIN = "refs/heads/main"


def remote(n):
    require(git("remote", "get-url", "--push", "--all", "origin") == GITHUB + ".git" and
            git("remote", "get-url", "origin") == GITHUB + ".git", "Wrong origin")
    rows = git("ls-remote", "origin", MAIN, f"refs/tags/{tag(n-1)}", f"refs/tags/{tag(n)}")
    return {ref: sha for sha, ref in (row.split() for row in rows.splitlines())}


def clean():
    require(not git("status", "--porcelain"), "Commit reviewed source changes before publishing")
    require(git("branch", "--show-current"), "Use an attached branch")
    return git("rev-parse", "HEAD")


def audit(previous, tip):
    git("merge-base", "--is-ancestor", previous, tip)
    commits = git("rev-list", f"{previous}..{tip}").splitlines()
    require(not git("rev-list", "--merges", f"{previous}..{tip}"), "Review merge history separately")
    for commit in commits:
        message = git("log", "-1", "--format=%B", commit)
        require(not SECRET.search(message.encode()), "Review commit message")
        files = git("diff-tree", "-r", "--no-commit-id", "--no-renames", "--name-only",
                    "-z", commit).rstrip("\0")
        for name in files.split("\0") if files else []:
            path = PurePosixPath(name)
            require(name in ("README.md", "HANDOFF.md") or name.startswith("friends/"),
                    f"Unexpected outgoing path: {name}")
            require(path.suffix.lower() not in {".key", ".dpapi", ".pfx", ".pem", ".zip", ".env",
                    ".log", ".exe", ".dll", ".bin"} and not any(
                        p.startswith(".env") or p in (".local", "node_modules", "profile") for p in path.parts),
                    f"Unexpected outgoing file: {name}")
        patch = subprocess.check_output(["git", "show", "--format=", "--no-renames", "--no-ext-diff",
                                         "--text", "-U0", commit], cwd=ROOT)
        require(not SECRET.search(patch), f"Review outgoing commit {commit[:10]}")
    print(f"Checked {len(commits)} outgoing commits")


def account():
    require(run("gh", "api", "user", "--jq", ".login", output=True) == REPO.split("/")[0],
            "Wrong GitHub account")


def preflight(n, base):
    refs = remote(n)
    old = git("rev-parse", tag(n-1))
    require(refs[f"refs/tags/{tag(n-1)}"] == old, "Previous tag mismatch")
    require(f"refs/tags/{tag(n)}" not in refs and not git("tag", "--list", tag(n)), "Tag already exists")
    require(git("diff", "--name-only", old, base, "--", "friends/desktop", "friends/control"),
            "No client changes since the last release")
    git("merge-base", "--is-ancestor", old, refs[MAIN])
    audit(refs[MAIN], base)
    return refs[MAIN]


def version_commit(work, files, n, base):
    name = git("log", "-1", "--format=%an", tag(FIRST))
    email = git("log", "-1", "--format=%ae", tag(FIRST))
    env = {"GIT_DIR": git("rev-parse", "--absolute-git-dir"), "GIT_WORK_TREE": str(work),
           "GIT_INDEX_FILE": str(work / ".local/version.index"),
           "GIT_AUTHOR_NAME": name, "GIT_COMMITTER_NAME": name,
           "GIT_AUTHOR_EMAIL": email, "GIT_COMMITTER_EMAIL": email}

    def isolated(*args):
        return run("git", *args, cwd=work, output=True, **env)

    isolated("read-tree", base)
    isolated("add", "--", *files)
    isolated("diff", "--cached", "--check", base)
    require(set(isolated("diff", "--cached", "--name-only", "-z", base).rstrip("\0").split("\0"))
            == set(files), "Unexpected version changes")
    tree = isolated("write-tree")
    return isolated("commit-tree", tree, "-p", base, "-m",
                    f"release(friends): 发布好友联机测试版 {n} / Release Windows preview {n}")


def sync(plan):
    n, base, tip = plan["version"], plan["base"], plan["tip"]
    require(re.fullmatch(r"[0-9a-f]{40}", tip) and git("rev-parse", f"{tip}^") == base, "Bad checkpoint")
    require(clean() in (base, tip) and git("branch", "--show-current") == plan["branch"],
            "Return to the original release branch and commit")
    refs = remote(n)
    ref = f"refs/tags/{tag(n)}"
    require(refs[f"refs/tags/{tag(n-1)}"] == git("rev-parse", tag(n-1)), "Previous tag changed")
    already = refs[MAIN] == tip and refs.get(ref) == tip
    require(already or (refs[MAIN] == plan["main"] and ref not in refs), "Remote moved during release")
    if git("tag", "--list", tag(n)):
        require(git("rev-parse", tag(n)) == tip, "Local tag collision")
    audit(plan["main"], tip)
    if clean() == base:
        run("git", "merge", "--ff-only", tip)
    require(clean() == tip, "Release commit changed")
    if not already:
        run("git", "-c", "push.followTags=false", "push", "--atomic", "origin",
            f"{tip}:{MAIN}", f"{tip}:{ref}")
    refs = remote(n)
    require(refs.get(ref) == refs[MAIN] == tip, "Remote source not confirmed")
    if not git("tag", "--list", tag(n)):
        run("git", "tag", tag(n), tip)
