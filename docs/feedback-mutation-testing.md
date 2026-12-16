# Feedback mutation testing pilot

Tracked in [#199](https://github.com/dallay/feedback/issues/199). This is an advisory check. A
regular test proves the current implementation passes; a mutation test checks that the test suite
rejects a temporary, compiling change to the implementation.

## Scope and evidence

The pilot only mutates `feedback/domain/status.rs` and `feedback/domain/duplicate.rs` and runs the
feedback-domain library tests. It does not start a database or exercise routing, migrations, or
delivery. The existing CI integration test separately verifies that saving the same status
twice does not append another timeline event.

Initial baseline on main `034ccca`, using cargo-mutants 27.1.0 and a warm native Apple Silicon
build cache:

| Selected | Caught | Survived | Timed out | Could not compile | Wall time |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 23 | 22 | 0 | 0 | 1 | 103 s |

The non-compiling mutation attempted to default a status that does not implement `Default`; it is
not credited as caught. The negative control removed the positive transition assertions in a
disposable checkout. The mutation that suppressed every transition then survived and was recorded
as missed. The normal tests rejected it. The temporary changes were not committed.

## Run locally

```sh
cargo install --locked cargo-mutants --version 27.1.0
bash scripts/test-feedback-mutations.sh
```

Local runs use cargo-mutants' isolated source copy by default. CI mutates its disposable checkout
in place and uploads outcomes and diffs. The summary distinguishes survivors, timeouts, mutations
that cannot compile, and an absent or incomplete run. The job reports survivors without blocking
merges. Timeouts and tool or baseline failures remain visible in the advisory job.

Run the full two-file scope even for test-only edits: a diff-only run would not notice when an
edited assertion stops catching mutations in unchanged production lines. Consider diff-scoping
and a required gate only after measuring representative GitHub runner timings and documenting what
should be required. Do not waive survivors or inflate the result by deleting assertions, changing
the expected rules, or hiding compilation and timeout outcomes.
