#!/usr/bin/env python3
"""Benchmark feedback inbox search and duplicate candidate queries on PostgreSQL and SQLite.

Measures before (baseline B-tree indexes + NOT IN) and after (pg_trgm GIN indexes on PostgreSQL,
partial ungrouped candidate index, and correlated NOT EXISTS) at 10,000 and 50,000 rows with
900+ byte messages and 10% linked duplicates.

Usage:
    python3 scripts/benchmark-feedback-search.py
    python3 scripts/benchmark-feedback-search.py --pg-container feedback-pg
    python3 scripts/benchmark-feedback-search.py --rows 10000 50000
"""

from __future__ import annotations

import argparse
import os
import re
import sqlite3
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

BASE_SCHEMA_PG = """
DROP TABLE IF EXISTS feedbacks;
CREATE TABLE feedbacks (
    id bigserial PRIMARY KEY,
    project_id bigint NOT NULL,
    workspace_id bigint,
    message text NOT NULL,
    email varchar(255),
    status varchar(255) NOT NULL,
    category varchar(255),
    canonical_feedback_id bigint REFERENCES feedbacks(id),
    created_at timestamptz NOT NULL,
    updated_at timestamptz NOT NULL
);
CREATE INDEX feedbacks_project_id_status_index ON feedbacks (project_id, status);
CREATE INDEX feedbacks_project_id_canonical_feedback_id_index ON feedbacks (project_id, canonical_feedback_id);
CREATE INDEX feedbacks_project_id_created_at_id_index ON feedbacks (project_id, created_at, id);
CREATE INDEX feedbacks_project_id_status_created_at_id_index ON feedbacks (project_id, status, created_at, id);
"""

AFTER_INDEXES_PG = """
CREATE EXTENSION IF NOT EXISTS pg_trgm;
CREATE INDEX feedbacks_ungrouped_candidates_idx
    ON feedbacks (project_id, created_at DESC, id DESC)
    WHERE canonical_feedback_id IS NULL;
CREATE INDEX feedbacks_message_trgm_idx
    ON feedbacks USING gin (message gin_trgm_ops);
CREATE INDEX feedbacks_email_trgm_idx
    ON feedbacks USING gin (email gin_trgm_ops);
ANALYZE feedbacks;
"""

BASE_SCHEMA_SQLITE = """
CREATE TABLE feedbacks (
    id integer PRIMARY KEY AUTOINCREMENT,
    project_id integer NOT NULL,
    workspace_id integer,
    message text NOT NULL,
    email text,
    status text NOT NULL,
    category text,
    canonical_feedback_id integer REFERENCES feedbacks(id),
    created_at text NOT NULL,
    updated_at text NOT NULL
);
CREATE INDEX feedbacks_project_id_status_index ON feedbacks (project_id, status);
CREATE INDEX feedbacks_project_id_canonical_feedback_id_index ON feedbacks (project_id, canonical_feedback_id);
CREATE INDEX feedbacks_project_id_created_at_id_index ON feedbacks (project_id, created_at, id);
CREATE INDEX feedbacks_project_id_status_created_at_id_index ON feedbacks (project_id, status, created_at, id);
"""

AFTER_INDEXES_SQLITE = """
CREATE INDEX feedbacks_ungrouped_candidates_idx
    ON feedbacks (project_id, created_at DESC, id DESC)
    WHERE canonical_feedback_id IS NULL;
"""


def pg_queries(needle: str, canonical_id: int) -> dict[str, dict[str, str]]:
    like = f"%{needle}%"
    return {
        "before": {
            "inbox_search_page": (
                "SELECT id, message, email, status, created_at FROM feedbacks "
                f"WHERE project_id = 1 AND (message::text ILIKE '{like}' OR email::text ILIKE '{like}') "
                "ORDER BY created_at DESC, id DESC LIMIT 25"
            ),
            "inbox_search_count": (
                "SELECT COUNT(*) FROM feedbacks "
                f"WHERE project_id = 1 AND (message::text ILIKE '{like}' OR email::text ILIKE '{like}')"
            ),
            "dup_candidates_unsearched": (
                "SELECT id, message, status, created_at FROM feedbacks "
                f"WHERE project_id = 1 AND workspace_id = 1 AND id <> {canonical_id} "
                "AND canonical_feedback_id IS NULL "
                "AND id NOT IN ("
                "  SELECT canonical_feedback_id FROM feedbacks "
                "  WHERE project_id = 1 AND workspace_id = 1 AND canonical_feedback_id IS NOT NULL"
                ") "
                "ORDER BY created_at DESC, id DESC LIMIT 20"
            ),
            "dup_candidates_searched": (
                "SELECT id, message, status, created_at FROM feedbacks "
                f"WHERE project_id = 1 AND workspace_id = 1 AND id <> {canonical_id} "
                "AND canonical_feedback_id IS NULL "
                "AND id NOT IN ("
                "  SELECT canonical_feedback_id FROM feedbacks "
                "  WHERE project_id = 1 AND workspace_id = 1 AND canonical_feedback_id IS NOT NULL"
                ") "
                f"AND message::text ILIKE '{like}' "
                "ORDER BY created_at DESC, id DESC LIMIT 20"
            ),
        },
        "after": {
            "inbox_search_page": (
                "SELECT id, message, email, status, created_at FROM feedbacks "
                f"WHERE project_id = 1 AND (message::text ILIKE '{like}' OR email::text ILIKE '{like}') "
                "ORDER BY created_at DESC, id DESC LIMIT 25"
            ),
            "inbox_search_count": (
                "SELECT COUNT(*) FROM feedbacks "
                f"WHERE project_id = 1 AND (message::text ILIKE '{like}' OR email::text ILIKE '{like}')"
            ),
            "dup_candidates_unsearched": (
                "SELECT id, message, status, created_at FROM feedbacks "
                f"WHERE project_id = 1 AND workspace_id = 1 AND id <> {canonical_id} "
                "AND canonical_feedback_id IS NULL "
                "AND NOT EXISTS ("
                "  SELECT dup.id FROM feedbacks AS dup "
                "  WHERE dup.project_id = 1 AND dup.workspace_id = 1 "
                "  AND dup.canonical_feedback_id = feedbacks.id"
                ") "
                "ORDER BY created_at DESC, id DESC LIMIT 20"
            ),
            "dup_candidates_searched": (
                "SELECT id, message, status, created_at FROM feedbacks "
                f"WHERE project_id = 1 AND workspace_id = 1 AND id <> {canonical_id} "
                "AND canonical_feedback_id IS NULL "
                "AND NOT EXISTS ("
                "  SELECT dup.id FROM feedbacks AS dup "
                "  WHERE dup.project_id = 1 AND dup.workspace_id = 1 "
                "  AND dup.canonical_feedback_id = feedbacks.id"
                ") "
                f"AND message::text ILIKE '{like}' "
                "ORDER BY created_at DESC, id DESC LIMIT 20"
            ),
        },
    }


def sqlite_queries(needle: str, canonical_id: int) -> dict[str, dict[str, tuple[str, tuple]]]:
    like = f"%{needle}%"
    return {
        "before": {
            "inbox_search_page": (
                "SELECT id, message, email, status, created_at FROM feedbacks "
                "WHERE project_id = 1 AND (message LIKE ? ESCAPE '\\' OR email LIKE ? ESCAPE '\\') "
                "ORDER BY created_at DESC, id DESC LIMIT 25",
                (like, like),
            ),
            "inbox_search_count": (
                "SELECT COUNT(*) FROM feedbacks "
                "WHERE project_id = 1 AND (message LIKE ? ESCAPE '\\' OR email LIKE ? ESCAPE '\\')",
                (like, like),
            ),
            "dup_candidates_unsearched": (
                "SELECT id, message, status, created_at FROM feedbacks "
                "WHERE project_id = 1 AND workspace_id = 1 AND id <> ? "
                "AND canonical_feedback_id IS NULL "
                "AND id NOT IN ("
                "  SELECT canonical_feedback_id FROM feedbacks "
                "  WHERE project_id = 1 AND workspace_id = 1 AND canonical_feedback_id IS NOT NULL"
                ") "
                "ORDER BY created_at DESC, id DESC LIMIT 20",
                (canonical_id,),
            ),
            "dup_candidates_searched": (
                "SELECT id, message, status, created_at FROM feedbacks "
                "WHERE project_id = 1 AND workspace_id = 1 AND id <> ? "
                "AND canonical_feedback_id IS NULL "
                "AND id NOT IN ("
                "  SELECT canonical_feedback_id FROM feedbacks "
                "  WHERE project_id = 1 AND workspace_id = 1 AND canonical_feedback_id IS NOT NULL"
                ") "
                "AND message LIKE ? ESCAPE '\\' "
                "ORDER BY created_at DESC, id DESC LIMIT 20",
                (canonical_id, like),
            ),
        },
        "after": {
            "inbox_search_page": (
                "SELECT id, message, email, status, created_at FROM feedbacks "
                "WHERE project_id = 1 AND (message LIKE ? ESCAPE '\\' OR email LIKE ? ESCAPE '\\') "
                "ORDER BY created_at DESC, id DESC LIMIT 25",
                (like, like),
            ),
            "inbox_search_count": (
                "SELECT COUNT(*) FROM feedbacks "
                "WHERE project_id = 1 AND (message LIKE ? ESCAPE '\\' OR email LIKE ? ESCAPE '\\')",
                (like, like),
            ),
            "dup_candidates_unsearched": (
                "SELECT id, message, status, created_at FROM feedbacks "
                "WHERE project_id = 1 AND workspace_id = 1 AND id <> ? "
                "AND canonical_feedback_id IS NULL "
                "AND NOT EXISTS ("
                "  SELECT dup.id FROM feedbacks AS dup "
                "  WHERE dup.project_id = 1 AND dup.workspace_id = 1 "
                "  AND dup.canonical_feedback_id = feedbacks.id"
                ") "
                "ORDER BY created_at DESC, id DESC LIMIT 20",
                (canonical_id,),
            ),
            "dup_candidates_searched": (
                "SELECT id, message, status, created_at FROM feedbacks "
                "WHERE project_id = 1 AND workspace_id = 1 AND id <> ? "
                "AND canonical_feedback_id IS NULL "
                "AND NOT EXISTS ("
                "  SELECT dup.id FROM feedbacks AS dup "
                "  WHERE dup.project_id = 1 AND dup.workspace_id = 1 "
                "  AND dup.canonical_feedback_id = feedbacks.id"
                ") "
                "AND message LIKE ? ESCAPE '\\' "
                "ORDER BY created_at DESC, id DESC LIMIT 20",
                (canonical_id, like),
            ),
        },
    }


def run_psql(container: str, db: str, sql: str) -> str:
    proc = subprocess.run(
        ["docker", "exec", "-i", container, "psql", "-X", "-v", "ON_ERROR_STOP=1", "-U", "postgres", "-d", db, "-At"],
        input=sql,
        text=True,
        capture_output=True,
        check=True,
    )
    return proc.stdout


def extract_pg_exec_ms(explain_output: str) -> float:
    match = re.search(r"Execution Time:\s+([0-9.]+)\s+ms", explain_output)
    if not match:
        raise RuntimeError(f"Could not parse Execution Time from:\n{explain_output}")
    return float(match.group(1))


def benchmark_postgres(container: str, row_counts: list[int], runs: int) -> None:
    db = "feedback_bench"
    subprocess.run(
        ["docker", "exec", container, "psql", "-U", "postgres", "-c", f"DROP DATABASE IF EXISTS {db};"],
        check=True,
        capture_output=True,
    )
    subprocess.run(
        ["docker", "exec", container, "psql", "-U", "postgres", "-c", f"CREATE DATABASE {db};"],
        check=True,
        capture_output=True,
    )

    try:
        for count in row_counts:
            print(f"\n=== PostgreSQL 17 ({count:,} rows, 900+ byte messages, 10% duplicates) ===")
            seed_sql = f"""
            {BASE_SCHEMA_PG}
            INSERT INTO feedbacks (project_id, workspace_id, message, email, status, created_at, updated_at)
            SELECT 1, 1,
                   md5(g::text) || ' ' || repeat('Customer checkout diagnostic payload with browser trace ', 17) || ' tok' || g,
                   CASE WHEN g % 2 = 0 THEN 'visitor' || g || '@example.test' ELSE NULL END,
                   CASE WHEN g % 3 = 0 THEN 'resolved' ELSE 'new' END,
                   NOW() - (({count} - g) || ' seconds')::interval,
                   NOW() - (({count} - g) || ' seconds')::interval
            FROM generate_series(1, {count}) AS g;

            UPDATE feedbacks
            SET canonical_feedback_id = id - 1
            WHERE id > 1 AND id % 10 = 0;

            ANALYZE feedbacks;
            """
            run_psql(container, db, seed_sql)

            target_idx = int(count * 0.75) - 1
            needle = f"tok{target_idx}"
            canonical_id = count - 1
            queries = pg_queries(needle, canonical_id)

            results: dict[str, dict[str, tuple[float, str]]] = {"before": {}, "after": {}}
            for phase in ("before", "after"):
                if phase == "after":
                    run_psql(container, db, AFTER_INDEXES_PG)
                for name, sql in queries[phase].items():
                    # Warmup + measured runs
                    times = []
                    last_plan = ""
                    for i in range(runs + 1):
                        out = run_psql(container, db, f"EXPLAIN (ANALYZE, BUFFERS) {sql};")
                        if i > 0:
                            times.append(extract_pg_exec_ms(out))
                        last_plan = out.strip()
                    results[phase][name] = (statistics.median(times), last_plan)

            print(f"{'Query':<30} {'Before (ms)':>12} {'After (ms)':>12} {'Speedup':>10}")
            print("-" * 68)
            for name in queries["before"]:
                before_ms = results["before"][name][0]
                after_ms = results["after"][name][0]
                speedup = before_ms / after_ms if after_ms > 0 else float("inf")
                print(f"{name:<30} {before_ms:>12.2f} {after_ms:>12.2f} {speedup:>9.1f}x")

            print("\n--- PostgreSQL After EXPLAIN (ANALYZE, BUFFERS) Plans ---")
            for name in ("inbox_search_page", "dup_candidates_unsearched", "dup_candidates_searched"):
                print(f"\n[{name}]\n{results['after'][name][1]}")
    finally:
        subprocess.run(
            ["docker", "exec", container, "psql", "-U", "postgres", "-c", f"DROP DATABASE IF EXISTS {db};"],
            check=False,
            capture_output=True,
        )


def benchmark_sqlite(row_counts: list[int], runs: int) -> None:
    payload = "Customer checkout diagnostic payload with browser trace " * 17  # 935 bytes
    for count in row_counts:
        print(f"\n=== SQLite ({count:,} rows, 900+ byte messages, 10% duplicates) ===")
        with tempfile.TemporaryDirectory() as tmpdir:
            db_path = Path(tmpdir) / "bench.sqlite"
            conn = sqlite3.connect(db_path)
            conn.executescript(BASE_SCHEMA_SQLITE)

            rows = []
            for g in range(1, count + 1):
                msg = f"id{g:06d} {payload} tok{g}"
                email = f"visitor{g}@example.test" if g % 2 == 0 else None
                status = "resolved" if g % 3 == 0 else "new"
                canonical = g - 1 if g > 1 and g % 10 == 0 else None
                ts = f"2026-12-01T{g // 3600:02d}:{(g // 60) % 60:02d}:{g % 60:02d}Z"
                rows.append((1, 1, msg, email, status, None, canonical, ts, ts))

            conn.executemany(
                "INSERT INTO feedbacks (project_id, workspace_id, message, email, status, category, "
                "canonical_feedback_id, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
                rows,
            )
            conn.commit()

            target_idx = int(count * 0.75) - 1
            needle = f"tok{target_idx}"
            canonical_id = count - 1
            queries = sqlite_queries(needle, canonical_id)

            results: dict[str, dict[str, tuple[float, str]]] = {"before": {}, "after": {}}
            for phase in ("before", "after"):
                if phase == "after":
                    conn.executescript(AFTER_INDEXES_SQLITE)
                for name, (sql, params) in queries[phase].items():
                    plan_rows = conn.execute(f"EXPLAIN QUERY PLAN {sql}", params).fetchall()
                    plan = "\n".join(str(r[-1]) for r in plan_rows)
                    # Warmup + measured runs
                    times = []
                    for i in range(runs + 1):
                        start = time.perf_counter()
                        conn.execute(sql, params).fetchall()
                        elapsed_ms = (time.perf_counter() - start) * 1000.0
                        if i > 0:
                            times.append(elapsed_ms)
                    results[phase][name] = (statistics.median(times), plan)

            print(f"{'Query':<30} {'Before (ms)':>12} {'After (ms)':>12} {'Speedup':>10}")
            print("-" * 68)
            for name in queries["before"]:
                before_ms = results["before"][name][0]
                after_ms = results["after"][name][0]
                speedup = before_ms / after_ms if after_ms > 0 else float("inf")
                print(f"{name:<30} {before_ms:>12.2f} {after_ms:>12.2f} {speedup:>9.1f}x")

            print("\n--- SQLite EXPLAIN QUERY PLAN (dup_candidates_unsearched) ---")
            print(f"[before]\n{results['before']['dup_candidates_unsearched'][1]}")
            print(f"[after]\n{results['after']['dup_candidates_unsearched'][1]}")
            conn.close()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rows", type=int, nargs="+", default=[10_000, 50_000])
    parser.add_argument("--runs", type=int, default=5)
    parser.add_argument("--pg-container", default=None, help="Existing running Postgres Docker container name")
    parser.add_argument("--skip-postgres", action="store_true")
    parser.add_argument("--skip-sqlite", action="store_true")
    args = parser.parse_args()

    ephemeral_container = None
    try:
        if not args.skip_postgres:
            container = args.pg_container
            if not container:
                container = f"feedback-bench-pg-{os.getpid()}"
                subprocess.run(
                    [
                        "docker", "run", "-d", "--rm", "--name", container,
                        "-e", "POSTGRES_PASSWORD=postgres",
                        "postgres:17-alpine",
                    ],
                    check=True,
                    capture_output=True,
                )
                ephemeral_container = container
                for _ in range(30):
                    ready = subprocess.run(
                        ["docker", "exec", container, "pg_isready", "-U", "postgres"],
                        capture_output=True,
                    )
                    if ready.returncode == 0:
                        break
                    time.sleep(0.5)
            benchmark_postgres(container, args.rows, args.runs)

        if not args.skip_sqlite:
            benchmark_sqlite(args.rows, args.runs)
    finally:
        if ephemeral_container:
            subprocess.run(["docker", "rm", "-f", ephemeral_container], capture_output=True)

    return 0


if __name__ == "__main__":
    sys.exit(main())
