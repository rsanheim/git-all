# git-all Specification

Version: 0.2.5
Status: Draft

## Abstract

`git-all` runs Git in one repository (Single-Repo) or across a set of repositories (Multi-Repo).
In Single-Repo mode, `git-all` passes the original command-line arguments to Git unchanged.
Git inherits the caller's standard input, standard output, and standard error directly.
In Multi-Repo mode, `git-all` runs the command in parallel and reports one result line per
repository. This specification defines how the working directory and command name determine
which behavior applies.

*Note: This project was renamed from `fit` to `git-all` in v0.2.0.*

## Conformance

The key words "MUST", "MUST NOT", "REQUIRED", "SHALL", "SHALL NOT", "SHOULD", "SHOULD NOT",
"RECOMMENDED", "NOT RECOMMENDED", "MAY", and "OPTIONAL" in this document are to be interpreted
as described in BCP 14 ([RFC 2119](https://www.rfc-editor.org/rfc/rfc2119) and
[RFC 8174](https://www.rfc-editor.org/rfc/rfc8174)) when, and only when, they appear in all
capitals, as shown here.

## 1. Operating Modes

### 1.0 Command and Mode Selection

`git-all` MUST apply the following rules in order. The first matching rule determines the
behavior for the entire invocation.

1. If the command name is `meta`, `git-all` MUST handle the request itself in any working
   directory. Both `git-all meta` and `git-all meta help` MUST display help for `git-all`,
   including the versions of `git-all` and Git.
2. If Git recognizes the current directory as part of a repository, `git-all` MUST use
   single-repository mode (Section 1.1).
3. Otherwise, `git-all` MUST use multi-repository mode (Section 1.2).

The command name is the initial subcommand following any global options and their values
(Appendix A). A later argument named `meta`, as in `git-all log -- meta`, is an argument
to the selected command.

### 1.1 Single-Repository Mode

Repository detection MUST agree with `git rev-parse --git-dir` in the caller's environment,
including subdirectories, linked worktrees, bare repositories, and an explicit `GIT_DIR`.

`git-all` MUST replace itself with Git in the current working directory, preserving the
original arguments, their order, and their boundaries. Options such as `--dry-run` and
`--workers` MUST reach Git unchanged. `git-all` MUST NOT apply its own option semantics,
search for other repositories, or add per-repository options.

Git MUST inherit the caller's standard input, standard output, and standard error unchanged.
Git's exit status and signal behavior MUST be the same as for a direct invocation of Git.
Section 7.1.2 specifies the output requirements.

### 1.2 Multi-Repository Mode

`git-all` MUST discover repositories under the current directory (Section 2). Finding only
one repository MUST NOT change the mode. For each repository where a command is attempted,
`git-all` MUST write exactly one result line to standard output, whether it goes to a terminal,
a pipe, or a file. Progress indicators and the failure summary are separate from these results.

The command name selects the result for each repository.

| Command name | Result |
| --- | --- |
| `status`, `pull`, `fetch` | A command-specific summary (Sections 4 and 7.1.1) |
| Any other Git command, including a user-defined alias | A first-line result (Sections 5 and 7.1.3) |

Sections 2 through 6 apply only in multi-repository mode. A dry run displays the planned
commands instead of executing them (Section 6.1).

## 2. Repository Discovery

### 2.1 Discovery Algorithm

The **discovery root** is the current working directory. A directory's **depth** is the
number of directory levels below that root. Immediate children are at depth 1.

A **nested repository** is a repository within another repository's working tree.
An ordinary parent directory, such as a directory used to group projects, increases
depth without making a repository nested.

1. `git-all` MUST search below the discovery root up to and including the depth specified
   by `--scan-depth` (Section 6.4).

2. For discovery, `git-all` MUST recognize a directory as a repository if and only if it
   contains a `.git` directory or file.

3. Discovery MUST stop at each repository it finds. `git-all` MUST NOT search inside that
   repository or include nested repositories, even with `--scan-depth all`.

4. Discovery MUST skip symbolic links without following them.

5. Discovery order MUST be deterministic (Section 3.2). Alphabetical order by repository
   path relative to the discovery root is RECOMMENDED.

### 2.2 Empty Results

1. If no repositories are discovered, the implementation MUST print a message to stdout and exit with status 9.

2. The message SHOULD be: "No git repositories found in current directory"

### 2.3 Discovery Depth and Repository Boundaries (Non-normative)

Suppose the discovery root contains the following directories. Each `.git` marks a
repository.

```text
workspace/
├── app/
│   ├── .git/
│   └── library/
│       └── .git/
└── team/
    └── api/
        └── .git/
```

| Invocation from `workspace/` | Repositories discovered |
| --- | --- |
| `git-all status` | `app` |
| `git-all --scan-depth 2 status` | `app`, `team/api` |
| `git-all --scan-depth all status` | `app`, `team/api` |

Both `team/api` and `app/library` are at depth 2. Discovery can search `team` because it
is an ordinary directory. Discovery stops at `app`, so it never reaches `app/library`.

## 3. Command Execution

### 3.1 Git Invocation

1. Each repository command MUST run with `git -C <repo-path>`.
2. Git MUST receive `GIT_TERMINAL_PROMPT=0` to prevent interactive terminal prompts.
3. `git-all` MUST capture both standard output and standard error from each invocation.
   A command MUST NOT block indefinitely because either stream fills a pipe, even when
   only one line of its output will be displayed.

### 3.2 Parallelism

1. Commands MUST be executed in parallel across repositories.

2. The default maximum concurrent processes SHOULD be 8.

3. When `--workers 0` or `--max-connections 0` is specified, the implementation MUST spawn all processes immediately with no limit.

4. Output MUST be printed in a deterministic order (repository discovery order), regardless of process completion order.

### 3.3 Error Handling

1. If Git exits with a nonzero status or cannot be started in one repository, `git-all`
   MUST report a failure for that repository and continue processing the others.

2. If Git cannot be started, the result MUST identify the execution error. For a nonzero
   exit, Section 7.2.4 defines the message for summarized commands and Section 7.1.3
   defines it for other commands.

3. If any repositories failed, `git-all` SHOULD report the number of failures on standard
   error after the per-repository results.

## 4. Summarized Commands

### 4.1 General Requirements

For `status`, `pull`, and `fetch`, `git-all` MUST report a human-readable summary of the
operation in each repository. The summary MUST follow the command-specific rules below
and the column format in Section 7.1.1.

### 4.2 status Command

1. The implementation MUST use `git status --porcelain -b` for machine-readable output with branch tracking information.

2. The implementation SHOULD use `--no-optional-locks` to avoid index lock contention in parallel execution.

3. Output MUST conform to Section 7.2 (Status Output Format).

### 4.3 pull Command

1. Successful pulls with no changes SHOULD output "Already up to date" or equivalent.

2. Successful pulls with changes SHOULD show a summary of what changed.

### 4.4 fetch Command

1. Successful fetches with no new data MAY output an empty status or indicate up-to-date state.

## 5. Other Git Commands

### 5.1 Behavior

For any Git command outside Section 4, `git-all` MUST forward the command name and all
following arguments to Git unchanged in each repository. Git resolves aliases in the
context of that repository. The result MUST follow Section 7.1.3 even when an alias
expands to a command listed in Section 4.

### 5.2 Examples (Non-normative)

A command such as `git-all branch --show-current` produces a useful single line per
repository. A user can also define a Git alias that selects the information to display.

```ini
[alias]
    summary = log -1 --format='%h %s'
```

Running `git-all summary` in the parent directory of two repositories might produce
the following output.

```text
[api     ] a13bc42 Fix authentication timeout
[web     ] 9e712df Update navigation
```

## 6. Global Options

### 6.1 --dry-run

1. When `--dry-run` is specified, the implementation MUST NOT execute any git commands.

2. The implementation MUST print the exact command that would be executed for each repository.

3. Dry-run output SHOULD include a header indicating dry-run mode and the git-all version.

#### 6.1.1 Dry-Run Fidelity

The displayed command MUST be derived from the same fully resolved Git invocation used
for execution. It MUST include the repository path, configuration overrides, and user
arguments in their original order.

### 6.2 --ssh / --https

1. When `--ssh` is specified, the implementation MUST rewrite HTTPS URLs to SSH format using git config: `-c "url.git@github.com:.insteadOf=https://github.com/"`

2. When `--https` is specified, the implementation MUST rewrite SSH URLs to HTTPS format using git config: `-c "url.https://github.com/.insteadOf=git@github.com:"`

3. These flags MUST be mutually exclusive.

### 6.3 --workers / -n

1. This option MUST accept a non-negative integer.

2. Value 0 MUST mean "unlimited" (spawn all processes immediately).

3. The default value SHOULD be 8.

### 6.4 --scan-depth

1. `--scan-depth N` MUST accept a positive integer `N` as the maximum discovery depth.
   The default MUST be 1.

2. `--scan-depth all` MUST remove the depth limit. All other discovery rules in
   Section 2.1 still apply.

3. Only `--scan-depth` controls discovery depth. `git-all` MUST NOT interpret Git's
   `--depth` option as a discovery option.

### 6.5 --ssh-multiplexing / --no-ssh-multiplexing

1. The implementation MUST expose a paired boolean toggle as `--ssh-multiplexing` (enable) and `--no-ssh-multiplexing` (disable). The default behavior MUST be equivalent to `--no-ssh-multiplexing`.

2. When SSH multiplexing is disabled (the default, or when `--no-ssh-multiplexing` is specified), the implementation MUST disable SSH connection multiplexing for every git subprocess it spawns. This MUST be achieved by passing `-c core.sshCommand="ssh -o ControlMaster=no -o ControlPath=none"` to git, or by setting the `GIT_SSH_COMMAND` environment variable to an equivalent value in the subprocess environment.

3. The override MUST apply to every repository command, regardless of the output format
   or whether the remote uses SSH or HTTPS. The implementation MUST NOT inspect repository
   remotes to decide whether to apply the override.

4. When `--ssh-multiplexing` is specified, the implementation MUST NOT inject any SSH-related git config or environment variable, so that the user's `~/.ssh/config` and ambient `GIT_SSH_COMMAND` continue to apply unchanged.

5. If both `--ssh-multiplexing` and `--no-ssh-multiplexing` are specified on the same invocation, the last occurrence MUST win.

6. The override, when applied, MUST appear in the displayed dry-run command (Section 6.1).

7. Both `ControlMaster=no` and `ControlPath=none` MUST be set together. Setting `ControlMaster=no` alone is insufficient because a `ControlPath` configured in the user's `ssh_config` would still cause the client to attempt to reuse an existing master socket.

#### 6.5.1 Rationale (Non-normative)

When git-all fans out N parallel git processes against a single host (typically `github.com`), SSH connection multiplexing produces two failure modes:

* **MaxSessions ceiling**: All channels multiplex over a single SSH connection. OpenSSH's default `MaxSessions` is 10, and GitHub enforces a similar server-side cap. Firing 50 parallel git fetches through one master yields ~10 concurrent + 40 queued, not 50 truly in parallel.
* **Cold-start race**: When no master socket exists and N processes fan out simultaneously, they race to create it. Most lose the race and either fall back to their own connection or block briefly waiting for the master to come up — a thundering herd at the start of every run.

Disabling multiplexing forces each subprocess to open its own connection, which scales linearly with `--workers` and avoids both issues. Users with low repo counts who benefit from multiplexing can opt back in with `--ssh-multiplexing`.

## 7. Output Format

### 7.1 Output by Mode

In multi-repository mode, each result line MUST identify its repository. At depth 1,
the directory name alone is sufficient. For a scan with `--scan-depth N` where `N` is
greater than 1, or with `--scan-depth all`, the identifier MUST be the repository path
relative to the discovery root. This rule applies to both command-specific summaries
and first-line results.

#### 7.1.1 Multi-Repository Mode: Summarized Commands

The summaries defined in Section 4 MUST use a three-column pipe-delimited format:

```
<repo>                 | <branch>         | <message>
```

Example:

```
my-repo                | main             | clean
other-repo             | feature/login    | 1 modified, 2 untracked
third-repo             | HEAD (detached)  | 3 modified
infra-services-dock... | develop          | clean, 1 ahead
```

Column rules:

1. Each column MUST be left-aligned and padded to a consistent width across all rows.
2. Column widths SHOULD be computed from the actual values in the current run, not a fixed size.
3. Repo and branch columns SHOULD have a maximum width cap to prevent overly wide output. Values exceeding the cap SHOULD be truncated with a trailing ellipsis (e.g. `...`).
4. The repo column MUST contain the repository identifier defined in Section 7.1.
5. Detached HEAD state MUST be displayed as `HEAD (detached)` in the branch column.

#### 7.1.2 Single-Repository Mode

`git-all` MUST NOT capture, redirect, merge, or modify Git's standard output or standard
error. It MUST NOT add repository labels, progress indicators, summaries, or line breaks.
These requirements apply to every Git command, including `status`, `pull`, and `fetch`.

#### 7.1.3 Multi-Repository Mode: Other Git Commands

Each result line MUST contain the repository identifier (Section 7.1) and the message
selected below.

The following table defines the message. A non-empty line contains at least one
non-whitespace character. For successful commands, `git-all` MUST remove leading and
trailing whitespace from the selected line.

| Git result | Output available | Required message |
| --- | --- | --- |
| Success | At least one non-empty stdout line | First non-empty stdout line |
| Success | Only stderr has a non-empty line | First non-empty stderr line |
| Success | Neither stream has a non-empty line | `ok` |
| Nonzero exit | At least one non-empty stderr line | `ERROR:` followed by a space and the first non-empty stderr line |
| Nonzero exit | No non-empty stderr line | `ERROR: unknown error` |

`git-all` MUST NOT display additional lines from either stream for that repository.

#### 7.1.4 The Same Command in Both Modes (Non-normative)

Suppose `api` tracks `README.md` and `app.rb`, and `web` tracks `README.md` and `index.html`.
Inside `api`, `git-all ls-files` produces Git's complete output.

```text
README.md
app.rb
```

In the parent directory, the same command produces one result per repository.

```text
[api     ] README.md
[web     ] README.md
```

### 7.2 Status Output Format

In multi-repository mode, each `status` result MUST use human-readable word format.

#### 7.2.1 Rules

1. A clean repository with no ahead/behind MUST output: `clean`
2. File change counts MUST use the format `N <type>` where type is one of: *modified*, *added*, *deleted*, *renamed*, *untracked*
3. Multiple change types MUST be comma-separated: `1 modified, 2 untracked`
4. Ahead/behind remote counts are RECOMMENDED and MUST use format `N ahead` / `N behind`
5. When ahead/behind is shown alongside file changes, it MUST appear after file changes
6. Change types MUST appear in this order: *modified*, *added*, *deleted*, *renamed*, *untracked*, *ahead*, *behind*
7. Types with zero count MUST be omitted

#### 7.2.2 Porcelain Parsing

Each file's status is determined by the first two characters of `git status --porcelain` output:

* Position 0 (index/staged status): `M`=modified, `A`=added, `D`=deleted, `R`=renamed, `?`=untracked
* Position 1 (worktree/unstaged status): `M`=modified, `D`=deleted

When a file has both staged and unstaged changes (e.g. `MM`), it MUST be counted once using the index (position 0) status.
Worktree status (position 1) MUST only be counted when the index status is a space (no staged change).

#### 7.2.3 Expected Output Table

The following table maps `git status --porcelain -b` output to expected *branch* and *message* column values.
The repo column is determined by the repository path and is not covered here.
Implementations SHOULD use this table as a conformance test suite.

| Porcelain input | Branch | Message | Description |
|---|---|---|---|
| *(empty)* | *(unknown)* | `clean` | No changes, no branch info |
| `## main` | `main` | `clean` | Clean, no tracking branch |
| `## main...origin/main` | `main` | `clean` | Clean, up to date with remote |
| `## HEAD (no branch)` | `HEAD (detached)` | `clean` | Detached HEAD, clean |
| `## main`\n` M file.txt` | `main` | `1 modified` | One unstaged modification |
| `## main`\n` M a.txt`\n` M b.txt`\n` M c.txt` | `main` | `3 modified` | Multiple unstaged modifications |
| `## main`\n`M  file.txt` | `main` | `1 modified` | One staged modification |
| `## main`\n`MM file.txt` | `main` | `1 modified` | Staged + unstaged mod on same file counts once |
| `## main`\n`A  file.txt` | `main` | `1 added` | One staged new file |
| `## main`\n`AM file.txt` | `main` | `1 added` | Staged add, subsequent worktree mod counts as added |
| `## main`\n`D  file.txt` | `main` | `1 deleted` | One staged deletion |
| `## main`\n` D file.txt` | `main` | `1 deleted` | One unstaged deletion |
| `## main`\n`R  old.txt -> new.txt` | `main` | `1 renamed` | One rename |
| `## main`\n`?? file.txt` | `main` | `1 untracked` | One untracked file |
| `## main`\n`?? a.txt`\n`?? b.txt` | `main` | `2 untracked` | Multiple untracked files |
| `## main`\n` M mod.txt`\n`?? new.txt` | `main` | `1 modified, 1 untracked` | Mixed: modified + untracked |
| `## main`\n` M mod.txt`\n`A  add.txt`\n`?? new.txt` | `main` | `1 modified, 1 added, 1 untracked` | Mixed: multiple types |
| `## main`\n`M  a.txt`\n`A  b.txt`\n`D  c.txt`\n`R  d.txt -> e.txt`\n`?? f.txt` | `main` | `1 modified, 1 added, 1 deleted, 1 renamed, 1 untracked` | All types present |
| `## main...origin/main [ahead 2]` | `main` | `clean, 2 ahead` | Clean but ahead of remote |
| `## main...origin/main [behind 3]` | `main` | `clean, 3 behind` | Clean but behind remote |
| `## main...origin/main [ahead 2, behind 3]` | `main` | `clean, 2 ahead, 3 behind` | Clean, diverged from remote |
| `## main...origin/main [ahead 1]`\n` M file.txt` | `main` | `1 modified, 1 ahead` | Modified and ahead |
| `## feat...origin/feat [ahead 2, behind 1]`\n` M a.txt`\n`?? b.txt` | `feat` | `1 modified, 1 untracked, 2 ahead, 1 behind` | Mixed changes + diverged |

#### 7.2.4 Error Handling

For a failed command in Section 4, `git-all` MUST select the message according to the
following table. It MAY prefix the message with an error indicator such as `ERROR:`.
The selected line MUST otherwise be preserved verbatim.

| Condition | Expected output |
|---|---|
| Git command fails (non-zero exit) | First non-empty line of stderr (optionally prefixed) |
| Git command fails with empty stderr | `unknown error` (optionally prefixed) |

## 8. Exit Codes

In single-repository mode, Git determines the exit status (Section 1.1). The following
rules apply to multi-repository mode.

1. Exit code 0 MUST indicate the git-all command itself succeeded.

2. The implementation MAY exit non-zero if any individual repository operation failed.

3. Exit code 9 SHOULD be used for git-all-level failures (invalid arguments, etc.).

## Appendix A: Grammar

This grammar describes the `meta` command and multi-repository invocations. In
single-repository mode, Git accepts or rejects the original arguments (Section 1.1).

```
git-all [OPTIONS] <COMMAND> [ARGS...]

OPTIONS:
    --dry-run
    --ssh
    --https
    -n, --workers <N>
    --scan-depth <N|all>
    --ssh-multiplexing
    --no-ssh-multiplexing
    -h, --help
    -V, --version

COMMAND:
    meta | status | pull | fetch | <git-command>

ARGS:
    Interpreted by git-all for meta, otherwise supplied to Git
```

## Appendix B: References

* [RFC 2119 - Key words for use in RFCs to Indicate Requirement Levels](https://www.rfc-editor.org/rfc/rfc2119)
* [RFC 8174 - Ambiguity of Uppercase vs Lowercase in RFC 2119 Key Words](https://www.rfc-editor.org/rfc/rfc8174)
* [Git Documentation](https://git-scm.com/docs)

## Appendix C: Changelog

### v0.2.5 (2026-12-27)

* Distinguished single-repository execution from multi-repository reporting.
* Clarified that increasing discovery depth never permits crossing a repository boundary.
* Defined command-specific summaries and first-line results, including Git aliases,
  empty output, and failure messages.
* Added examples comparing the same Git command in both modes.

### v0.2.4 (2026-08-12)

* Added Section 2.1 rule requiring discovery to skip symlinks rather than follow them, so a repository reachable both directly and through a symlink is not discovered (and run against) twice

### v0.2.3 (2026-05-07)

* Added Section 6.5 specifying the `--ssh-multiplexing` / `--no-ssh-multiplexing` toggle, which defaults to disabled and injects an SSH `ControlMaster=no, ControlPath=none` override on every git subprocess to avoid `MaxSessions` saturation and cold-start races at high parallelism

### v0.2.2 (2026-02-10)

* Changed optimized command output to three-column pipe-delimited format: `repo | branch | message` (Section 7.1.1)
* Clarified passthrough command output is not condensed and preserves git output (Section 7.1.2)
* Clarified optimized error prefixing is optional and must preserve stderr content (Sections 3.3, 7.2.4)
* Replaced Section 7.2 status symbols with human-readable word format and executable test matrix
* Updated Section 4.2 to require `--porcelain -b` for branch tracking info
* Added ahead/behind remote as RECOMMENDED output

### v0.2.1 (2026-02-10)

* Renamed discovery depth option to `--scan-depth` to avoid conflicts with git's `--depth`

### v0.2.0 (2026-01-26)

* **Renamed project from `fit` to `git-all`**
* Updated all command references and examples
* Renamed `--fit-depth` option to `--depth`

### v0.1.1 (2026-01-12)

* Added `fit meta` Mode (Section 1.0)
* Added update exit codes (Section 8)

### v0.1.0 (Initial Draft)

* Initial specification based on Rust and Zig implementations
* Added Passthrough Mode (Section 1.1)
