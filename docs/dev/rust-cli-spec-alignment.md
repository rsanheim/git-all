# Align the Rust CLI with the git-all specification

This plan follows [the draft specification, v0.2.5](../SPEC.md) and Rust at `0b5ec98`.
[PR #53](https://github.com/rsanheim/git-all/pull/53) merged the single clap parse and
preserves native arguments in Single-Repo mode. Keep its tests in `rust/tests/cli_test.rs`.

Start with a small clarity pass. Prioritize lost arguments and incorrect status reports over
optional renames. Give each behavior fix its own failing integration test before changing code.
Keep output layout changes separate so users can review them independently.

## 1. Clarify existing behavior

Handle `meta` first. For Git commands, the working directory selects the mode. Only Multi-Repo
mode selects a formatter by command name (§§1, 4–5). With one repository `app` containing
tracked files `a` and `b`, the following examples capture the distinction.

| Invocation | Who handles it | Expected result |
| --- | --- | --- |
| `git-all meta help` anywhere | git-all | Help with both versions |
| `git-all ls-files` inside `app` | Single-Repo mode | Git prints both paths |
| `git-all status` in the parent | Multi-Repo mode, summarized command | One status summary for `app` |
| `git-all ls-files` in the parent | Multi-Repo mode, other Git command | One labeled row for `app` showing `a` |

### Names and comments

| Location under `rust/src/` | Current | Proposed | Reason |
| --- | --- | --- | --- |
| `lib.rs` | `passthrough_to_git` | `run_single_repo` | Covers Unix `exec` and the non-Unix wait path |
| `lib.rs` | `run_commands` | `run_multi_repo` | Dispatches per-repository commands and reports failures |
| `commands/passthrough.rs` | `PassthroughFormatter` | `FirstLineFormatter` | Describes the result selection rule |
| `runner.rs` | `max_connections` | `worker_limit` | Limits active Git processes, including local commands |
| `runner.rs` | `display_root` | `discovery_root` | Repository labels are relative to the directory searched |

Keep `Commands::External` alongside clap's `external_subcommand` attribute. Preserve the actual
command name in traces. Defer moving `passthrough.rs` and rewording the footer comment until
those files need other edits. Avoid adding a mode enum or duplicating the command list.

* In `lib.rs`, keep #53's explanation of deferred clap errors. Replace “Pass through to git”
  with the rule for other Git commands. Git resolves aliases per repository, so even an alias
  for `status` uses the first-line formatter. Delete the “show help” comment where we print a hint.
* In `runner.rs`, explain why both pipes must drain even when only one line is displayed.
  Describe `build_args` as the shared argument source. Quoting for display is a separate step.
  Use the private worker limit directly if that removes a redundant getter.
* In `repo.rs`, distinguish the current ancestor heuristic from discovery below the working
  directory. Explain why the scan stops at a repository even with `--scan-depth all`. Use
  `team/api` for a deeper repository and `app/library` for an excluded nested one (§2.3).
* In `rust/tests/ssh_multiplexing_test.rs`, use “summarized command” and “other Git command”
  in test names and diagnostics. Both exercise Multi-Repo mode.

### Help, examples, and tests

Keep clap's `about` short for `-h` and the man page NAME. Put the mode explanation in
`long_about` for `--help` and DESCRIPTION. Have `meta.rs` use `cli_command().print_long_help()`
so users inside a repository can see the same explanation.

> Run `git-all meta help` anywhere for help and versions. Inside a repository, Git receives
> your original arguments and controls its input and output. Outside a repository, git-all
> prints one line per repository. It summarizes `status`, `pull`, and `fetch`. For other Git
> commands and aliases, a successful run shows the first non-empty line from stdout or,
> if none, from stderr. If both streams are blank, it shows `ok`.

Update `README.md` and `docs/index.md` together. Replace misleading multiline examples with
`git-all branch --show-current`. Use `git-all --dry-run pull` outside a repository. Putting
`--dry-run` after `pull` starts Git and passes the flag to it. Document the scan boundary and
Rust worker defaults of 8 generally, 16 for fetch and pull, and 0 for unlimited. The spec
recommends 8 (§6.3). Keep the network defaults pending performance evidence.

* Test both `ls-files` examples (§7.1.4). Compare stdout, stderr, and exit status with Git inside
  `app`. From the parent, check one labeled row without relying on padding. Repeat with a local
  alias for `status` whose raw output differs from the summary.
* Cover the §7.1.3 table, including whitespace-only lines, stream priority, success trimming,
  silent success, and failures with and without stderr. Count failures from process outcomes.
* In `meta_test.rs`, check the banner against the package version and `git --version`.
  The current `contains("git")` assertion matches `git-all` alone.

## 2. Fix correctness issues

### Preserve argument boundaries first (§§1, 5, 6.1.1 and Appendix A)

Extend `cli_test.rs` with a temporary Git executable that records each argument separately.
Write the expected arguments in the test. Check execution and dry-run display independently
against that expectation. Both currently agree when clap has already dropped an argument.

| Reproduction | Current behavior | Acceptance criterion |
| --- | --- | --- |
| `status -- --ignored` from the parent | Git treats the filename as an option | Preserve `--` and select only that path. Check fetch and pull with the recorder too. |
| `--dry-run help status` or `--dry-run status --help` | clap prints its own usage | Show the planned Git invocation. Keep top-level `--help` outside a repository local. |
| `meta --help` inside a repository | Git receives `meta` | Handle initial `meta` help and errors locally. Test `--workers 2 meta help` and `log -- meta` too. |
| Empty arguments or embedded quotes | Dry-run display loses boundaries | Quote only for display and preserve the order of overrides, `-C`, command, and arguments. |
| Non-UTF-8 arguments or paths on Unix | Multi-Repo clap rejects arguments and `display()` can alter paths | Test native user arguments and the `-C` path separately. Keep native values through execution. |

Keep #53's single parse. Test a real repository with a file named `--ignored` alongside two
other staged files so the first case also verifies the observable result.

### Prevent false status summaries (§§4.2, 7.2)

With three staged files, `status --porcelain=v2` reports `clean` and `status -z` reports
`1 added`. The parser assumes newline-delimited porcelain v1. Decide whether to support
alternate record formats or reject incompatible options with a clear diagnostic. Never feed
those records to the v1 line parser. Test both cases with real Git and keep Single-Repo
arguments untouched. Preserve index-first counting for `MM` and `AM` and the existing `UU` test.

### Separate mode selection from discovery (§§1.1, 2.1, 6.1)

* **Mode selection.** A bare repository currently produces “No git repositories found”.
  During fixture setup, use `git rev-parse --git-dir` as the oracle for bare repositories,
  subdirectories, worktrees, malformed markers, `GIT_CEILING_DIRECTORIES`, and valid and invalid
  `GIT_DIR`. Use the recorder to prove Multi-Repo dry runs start zero Git processes. Before
  adopting a Git probe, resolve how to meet both requirements. An unconditional probe breaks
  the dry-run guarantee.
* **Discovery.** `scan_dir` skips symlinked directories, but `path.join(".git").exists()`
  follows marker symlinks and accepts special files. Use `symlink_metadata` and accept
  only a regular file or directory. Test a symlink and a Unix FIFO. Neither should stop
  discovery of a valid repository farther down the tree.

### Preserve error and exit semantics (§§2.2, 3.3, 7.1, 8)

* Return exit code 9 for empty discovery with the existing stdout message. Carry the exit
  code through `run_commands`, `run`, and `main` so the trace still flushes. A flush failure
  must still report the write error and exit 1 as covered by `trace_test.rs`. Preserve the
  current exit policy for individual repository failures.
* Replace `stderr.lines().next()` in the three summary formatters with shared selection of
  the first non-empty stderr line. Preserve the selected whitespace and use `unknown error`
  if every line is blank. Keep the required `ERROR:` prefix for other Git commands and
  distinguish failures to start Git from nonzero exits.

## 3. Improve output without delaying results

* **Repository labels (§§1.2, 7.1).** The shared 48-byte cap makes long paths with a common
  prefix indistinguishable. A newline in a name splits a result across rows. Preserve distinct
  relative paths for other Git commands and escape line breaks in labels. Test depth 2 and
  `all`, including duplicate basenames, in plain and terminal output.
* **Summaries (§§4, 7.1.1, 7.2).** Add `-b` to `status --porcelain` and keep
  `--no-optional-locks`. Use the §7.2.3 fixtures for branch, detached HEAD, change counts,
  and tracking information. Decide how to obtain the branch for pull and fetch and measure
  the cost before adding processes. Carry branch and message separately to both printers.
* **Rendering.** Share the duplicated final-row loop in `printer.rs`. Apply aligned
  `repo | branch | message` columns only to summarized commands. Choose widths before the
  first row prints. Consistent alignment is mandatory, run-derived widths are recommended.
  With a slow last repository, check that the first row appears promptly, final rows stay
  in discovery order, and the terminal footer keeps updating.

## Verification

From `rust/`, use mise to run the workspace checks and generate the man page.

```sh
mise exec -- cargo fmt --all --check
mise exec -- cargo test --locked --workspace
mise exec -- cargo clippy --locked --workspace --all-targets --all-features
mise exec -- cargo xtask mangen
mise exec -- cargo run --locked --bin git-all -- meta help
```

Inspect NAME and DESCRIPTION in `target/man/git-all.1`. From a temporary directory outside
any repository, run the checkout's absolute `target/debug/git-all` path with `-h` and `--help`.
Compare with `meta help` inside the checkout. A bare `git-all` can select an installed version.
