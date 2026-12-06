# Python style

The user reads code in Zed, which runs **pyrefly** and **ruff** for Python
(basedpyright, pyright and ty are off). Code is done when it reads well and
those two tools are clean. The project layout and the build backend come from
[stack.md](stack.md) (`uv init` defaults: src layout, `uv_build`). Data and
batch jobs on Modal: [modal.md](modal.md).

## Steps separated by blank lines

Inside a function, separate its steps with one blank line: load, change,
send, save. A block (`if`, `for`, `while`, `with`, `try`, `match`) usually
starts a new step; a short check that belongs to the line above it stays
with that line. A final `return` after several statements gets its own line
of space. Formatters never add these lines, so write them yourself, by
judgment:

```python
def sync(path):
    rows = load(path)
    rows = [r for r in rows if r.ok]

    result = api.send(rows)

    if result.failed:
        log(result)
        return None

    save(result)
    return result.id
```

## Procedure (every change)

1. Write the code with its steps separated, then format:
   `uvx ruff format src tests`.
2. Check like Zed does:
   ```sh
   uvx ruff check src tests && uvx pyrefly check src tests
   ```
   Fix every warning, including ones the project config does not select:
   the user sees Zed's ruff defaults (for example SIM905, BLE001, RUF015).
3. Run the tests, then commit style-only changes in their own commit.

## Rules

- Put `[tool.ruff]` in `pyproject.toml` (`line-length = 110`,
  `extend-select = ["SIM", "I", "UP", "B", "C4"]`) so the command line and the
  editor report the same warnings.
- Write word lists as literals (a set or list literal), not `"a b c".split()`;
  group long literals by meaning with a comment, and add `# fmt: skip` so the
  formatter keeps several words per line.
- Catch specific exceptions (library error base class, `OSError`,
  `urllib.error.URLError`, `KeyError`, `ValueError`), never bare `Exception`;
  name why in a short comment.
- Fix pyrefly errors with types (`typing.Any`, a precise annotation), not
  `# pyrefly: ignore`: suppressions show up as "N suppressed" in the check
  output and hide real errors later.
- Prefer `next(x for x in ...)` over `[...][0]`, `itertools.pairwise` over
  `zip(a, a[1:])`, and `datetime.UTC` over `timezone.utc`.
- Add `.ruff_cache/` (beside `.pytest_cache/`) to `.gitignore` when you first
  run ruff in a repo; the user sees it in Zed's file tree.
- Re-read a block after `ruff format` before a text patch to it: the formatter
  rewraps calls, and an old-shape patch lands inside the call and breaks the
  syntax. A `str.replace` on rewrapped text matches nothing and fails
  silently. Run `ruff check` and the tests right after every patch batch.
