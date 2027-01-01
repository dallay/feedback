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
import shutil
import sqlite3
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

CONTAINER_NAME_RE = re.compile(r"^[A-Za-z0-9][A-Za-z0-9_.-]{0,127}$")
BENCH_DB = "feedback_bench"
PAYLOAD_CHUNK = "Customer checkout diagnostic payload with browser trace "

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


def require_docker() -> str:
    docker_bin = shutil.which("docker")
    if not docker_bin:
        raise RuntimeError("docker executable not found in PATH")
    return docker_bin


def resolve_running_container(docker_bin: str, requested: str) -> str:
    """Validate and resolve a user-supplied container name against running Docker containers."""
    if not CONTAINER_NAME_RE.fullmatch(requested):
        raise ValueError(f"Invalid Docker container name: {requested!r}")
    proc = subprocess.run(
        [docker_bin, "ps", "--format", "{{.Names}}"],
        text=True,
        capture_output=True,
        check=True,
    )
    for line in proc.stdout.splitlines():
        name = line.strip()
        if name == requested:
            return name
    raise RuntimeError(f"Running Docker container not found: {requested!r}")


def run_psql(docker_bin: str, container: str, db: str, sql: str) -> str:
    proc = subprocess.run(
        [
            docker_bin,
            "exec",
            "-i",
            "--",
            container,
            "psql",
            "-X",
            "-v",
            "ON_ERROR_STOP=1",
            "-U",
            "postgres",
            "-d",
            db,
            "-At",
        ],
        input=sql,
        text=True,
        capture_output=True,
        check=True,
    )
    return proc.stdout


def run_psql_admin(docker_bin: str, container: str, sql: str, *, check: bool = True) -> None:
    subprocess.run(
        [docker_bin, "exec", "--", container, "psql", "-U", "postgres", "-c", sql],
        check=check,
        capture_output=True,
    )


def extract_pg_exec_ms(explain_output: str) -> float:
    match = re.search(r"Execution Time:\s+([0-9.]+)\s+ms", explain_output)
    if not match:
        raise RuntimeError(f"Could not parse Execution Time from:\n{explain_output}")
    return float(match.group(1))


def print_comparison_table(
    query_names: list[str],
    results: dict[str, dict[str, tuple[float, str]]],
) -> None:
    print(f"{'Query':<30} {'Before (ms)':>12} {'After (ms)':>12} {'Speedup':>10}")
    print("-" * 68)
    for name in query_names:
        before_ms = results["before"][name][0]
        after_ms = results["after"][name][0]
        speedup = before_ms / after_ms if after_ms > 0 else float("inf")
        print(f"{name:<30} {before_ms:>12.2f} {after_ms:>12.2f} {speedup:>9.1f}x")


def build_pg_seed_sql(count: int) -> str:
    return f"""
    {BASE_SCHEMA_PG}
    INSERT INTO feedbacks (project_id, workspace_id, message, email, status, created_at, updated_at)
    SELECT 1, 1,
           md5(g::text) || ' ' || repeat('{PAYLOAD_CHUNK}', 17) || ' tok' || g,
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


def measure_pg_query(
    docker_bin: str,
    container: str,
    db: str,
    sql: str,
    runs: int,
) -> tuple[float, str]:
    # Warmup run before timed runs.
    last_plan = run_psql(docker_bin, container, db, f"EXPLAIN (ANALYZE, BUFFERS) {sql};").strip()
    times = []
    for _ in range(runs):
        out = run_psql(docker_bin, container, db, f"EXPLAIN (ANALYZE, BUFFERS) {sql};")
        times.append(extract_pg_exec_ms(out))
        last_plan = out.strip()
    return statistics.median(times), last_plan


def run_pg_phase(
    docker_bin: str,
    container: str,
    db: str,
    queries: dict[str, str],
    runs: int,
) -> dict[str, tuple[float, str]]:
    return {
        name: measure_pg_query(docker_bin, container, db, sql, runs)
        for name, sql in queries.items()
    }


def benchmark_postgres_count(
    docker_bin: str,
    container: str,
    db: str,
    count: int,
    runs: int,
) -> None:
    print(f"\n=== PostgreSQL 17 ({count:,} rows, 900+ byte messages, 10% duplicates) ===")
    run_psql(docker_bin, container, db, build_pg_seed_sql(count))

    target_idx = int(count * 0.75) - 1
    queries = pg_queries(f"tok{target_idx}", count - 1)

    before_results = run_pg_phase(docker_bin, container, db, queries["before"], runs)
    run_psql(docker_bin, container, db, AFTER_INDEXES_PG)
    after_results = run_pg_phase(docker_bin, container, db, queries["after"], runs)
    results = {"before": before_results, "after": after_results}

    print_comparison_table(list(queries["before"].keys()), results)
    print("\n--- PostgreSQL After EXPLAIN (ANALYZE, BUFFERS) Plans ---")
    for name in ("inbox_search_page", "dup_candidates_unsearched", "dup_candidates_searched"):
        print(f"\n[{name}]\n{results['after'][name][1]}")


def benchmark_postgres(docker_bin: str, container: str, row_counts: list[int], runs: int) -> None:
    run_psql_admin(docker_bin, container, f"DROP DATABASE IF EXISTS {BENCH_DB};")
    run_psql_admin(docker_bin, container, f"CREATE DATABASE {BENCH_DB};")
    try:
        for count in row_counts:
            benchmark_postgres_count(docker_bin, container, BENCH_DB, count, runs)
    finally:
        run_psql_admin(docker_bin, container, f"DROP DATABASE IF EXISTS {BENCH_DB};", check=False)


def build_sqlite_row(g: int, payload: str) -> tuple:
    msg = f"id{g:06d} {payload} tok{g}"
    email = f"visitor{g}@example.test" if g % 2 == 0 else None
    status = "resolved" if g % 3 == 0 else "new"
    canonical = g - 1 if g > 1 and g % 10 == 0 else None
    ts = f"2026-12-01T{g // 3600:02d}:{(g // 60) % 60:02d}:{g % 60:02d}Z"
    return (1, 1, msg, email, status, None, canonical, ts, ts)


def seed_sqlite(conn: sqlite3.Connection, count: int, payload: str) -> None:
    conn.executescript(BASE_SCHEMA_SQLITE)
    rows = [build_sqlite_row(g, payload) for g in range(1, count + 1)]
    conn.executemany(
        "INSERT INTO feedbacks (project_id, workspace_id, message, email, status, category, "
        "canonical_feedback_id, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        rows,
    )
    conn.commit()


def measure_sqlite_query(
    conn: sqlite3.Connection,
    sql: str,
    params: tuple,
    runs: int,
) -> tuple[float, str]:
    plan_rows = conn.execute(f"EXPLAIN QUERY PLAN {sql}", params).fetchall()
    plan = "\n".join(str(r[-1]) for r in plan_rows)
    # Warmup run before timed runs.
    conn.execute(sql, params).fetchall()
    times = []
    for _ in range(runs):
        start = time.perf_counter()
        conn.execute(sql, params).fetchall()
        times.append((time.perf_counter() - start) * 1000.0)
    return statistics.median(times), plan


def run_sqlite_phase(
    conn: sqlite3.Connection,
    queries: dict[str, tuple[str, tuple]],
    runs: int,
) -> dict[str, tuple[float, str]]:
    return {
        name: measure_sqlite_query(conn, sql, params, runs)
        for name, (sql, params) in queries.items()
    }


def benchmark_sqlite_count(count: int, runs: int, payload: str) -> None:
    print(f"\n=== SQLite ({count:,} rows, 900+ byte messages, 10% duplicates) ===")
    with tempfile.TemporaryDirectory() as tmpdir:
        db_path = Path(tmpdir) / "bench.sqlite"
        conn = sqlite3.connect(db_path)
        try:
            seed_sqlite(conn, count, payload)
            target_idx = int(count * 0.75) - 1
            queries = sqlite_queries(f"tok{target_idx}", count - 1)

            before_results = run_sqlite_phase(conn, queries["before"], runs)
            conn.executescript(AFTER_INDEXES_SQLITE)
            after_results = run_sqlite_phase(conn, queries["after"], runs)
            results = {"before": before_results, "after": after_results}

            print_comparison_table(list(queries["before"].keys()), results)
            print("\n--- SQLite EXPLAIN QUERY PLAN (dup_candidates_unsearched) ---")
            print(f"[before]\n{results['before']['dup_candidates_unsearched'][1]}")
            print(f"[after]\n{results['after']['dup_candidates_unsearched'][1]}")
        finally:
            conn.close()


def benchmark_sqlite(row_counts: list[int], runs: int) -> None:
    payload = PAYLOAD_CHUNK * 17  # 935 bytes
    for count in row_counts:
        benchmark_sqlite_count(count, runs, payload)


def wait_for_pg_ready(docker_bin: str, container: str) -> None:
    for _ in range(30):
        ready = subprocess.run(
            [docker_bin, "exec", "--", container, "pg_isready", "-U", "postgres"],
            capture_output=True,
        )
        if ready.returncode == 0:
            return
        time.sleep(0.5)
    raise RuntimeError(f"PostgreSQL container {container!r} did not become ready in time")


def start_ephemeral_pg_container(docker_bin: str) -> str:
    container = f"feedback-bench-pg-{os.getpid()}"
    subprocess.run(
        [
            docker_bin,
            "run",
            "-d",
            "--rm",
            "--name",
            container,
            "-e",
            "POSTGRES_HOST_AUTH_METHOD=trust",
            "postgres:17-alpine",
        ],
        check=True,
        capture_output=True,
    )
    wait_for_pg_ready(docker_bin, container)
    return container


def run_postgres_suite(args: argparse.Namespace) -> None:
    docker_bin = require_docker()
    ephemeral_container = None
    try:
        if args.pg_container:
            container = resolve_running_container(docker_bin, args.pg_container)
        else:
            container = start_ephemeral_pg_container(docker_bin)
            ephemeral_container = container
        benchmark_postgres(docker_bin, container, args.rows, args.runs)
    finally:
        if ephemeral_container:
            subprocess.run(
                [docker_bin, "rm", "-f", "--", ephemeral_container],
                capture_output=True,
            )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rows", type=int, nargs="+", default=[10_000, 50_000])
    parser.add_argument("--runs", type=int, default=5)
    parser.add_argument(
        "--pg-container",
        default=None,
        help="Existing running Postgres Docker container name",
    )
    parser.add_argument("--skip-postgres", action="store_true")
    parser.add_argument("--skip-sqlite", action="store_true")
    args = parser.parse_args()

    if not args.skip_postgres:
        run_postgres_suite(args)
    if not args.skip_sqlite:
        benchmark_sqlite(args.rows, args.runs)

    return 0


if __name__ == "__main__":
    sys.exit(main())
