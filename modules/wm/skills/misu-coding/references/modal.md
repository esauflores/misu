# Modal: data and batch jobs

Use this when project data (videos, datasets, extracted features) goes on a
Modal Volume, or when a batch job runs on Modal. Storage is a separate step
from compute: store first, run jobs later.

## Store data on a Volume

1. **Check the login.** Run `modal volume list`. "Token missing" means the
   user has not logged in. Ask them to run `modal setup` (it opens a browser)
   and wait. Never read, print or ask for the token.
2. **Use the project's own CLI** by path from the project root
   (`.venv/bin/modal`). Keep downloaded project data inside the project
   folder (an ignored folder such as `_ref/` or `data/`), never in a shared
   folder outside it. Do not upload the virtual environment: Modal builds its
   own image for jobs.
3. **Name the upload before you run it.** Say what goes up, how big it is
   (from `du -sh`, not from memory) and the rough cost, and wait for a yes
   that names the data.
4. **Create one Volume per project** (`modal volume create <name>`) and lay
   it out by source: `/<source>/videos/`, `/<source>/*.csv`. The docs
   recommend Volumes v2 for new Volumes (`--version=2`); not tested here.
5. **Upload** with `modal volume put <vol> <local path> <remote path>`. A
   directory uploads whole; quote names with spaces. Run big uploads (about
   1 GB and more) as a background job with a completion notice, small files
   first and the big directory last.
6. **Verify; do not trust the success line.** Count files with
   `modal volume ls <vol> <dir>` against the local count, and fetch one small
   file back with `modal volume get <vol> <remote> <local> --force` and `cmp`
   it. State what you checked and what you did not.
7. **Report** the layout (paths in the Volume), the counts and the cost.
8. **Update the project notes.** Write the Volume layout (one line per
   folder, plus what is NOT uploaded) into the project's `AGENTS.md` after
   every upload. Grep it first for stale lines such as "X is not uploaded".

## Run batch jobs

- **Pilot first**: run about 20 items spread over the list (`items[::n//20]`).
  Check outputs, time per item and cost, then run all.
- **One function per item**, `starmap` over all items, with `retries=`,
  `timeout=` and `max_containers=` set. Use
  `starmap(..., return_exceptions=True)`, write a failed list, and skip items
  whose output exists, so a re-run only does the missing work.
- **Write outputs atomically**: write a `.tmp` file, then `os.replace`, so a
  killed container cannot leave a partial file that the skip check trusts.
- **Download weights at build time** (a dummy call in `run_commands`), not in
  every container.
- **Validate after the run**: count outputs against the input list, check
  that no `.tmp` is left, and check output shapes on a sample.
- Estimate cost from a timed sample and the price list, and say it is an
  estimate, not the bill.

## Pitfalls

- `modal volume get <remote_dir> <local>`: create the local folder first
  (`mkdir -p`). The files land in `<local>/<remote_dir_name>/`; without the
  folder, the CLI writes one stray file named like it.
- Pyright and pyrefly can show false errors on Modal's `.map`, `.starmap` and
  `.remote`; the run is fine.
- `RuntimeError: aclose(): asynchronous generator is already running` at the
  end of `modal run` after a complete run is shutdown noise once the counts
  check out.
- After moving a project folder, the venv keeps the old absolute path in its
  script shebangs, and `.venv/bin/modal` fails with "bad interpreter".
  Recreate the venv (`uv sync`) or rewrite the shebangs, then test `modal`.

## Cost (from the pricing page; recheck before quoting)

- Storage is $0.09 per GiB per month, counted by a daily snapshot; deleted
  data can bill for up to four days. A few GB costs well under a dollar a
  month.
- Starter plan: $0 plus compute, with $30 of monthly credits. CPU is about
  $0.0000131 per core-second.

## Sharing

- There are no public links and no per-Volume sharing. Invite the person to
  the workspace (on Starter a member can read and write everything and can
  spend your credits), copy the files into their own account (`volume get`,
  then their `volume put`), or send the files another way.
- The web page downloads files up to 16 MB only; use the CLI for larger ones.
- Sharing is distribution. When the data has rights limits, share derived
  features instead of the media, or wait for the owners' answer.
