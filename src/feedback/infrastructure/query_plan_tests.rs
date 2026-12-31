use laravel::db::{self, AssertSqlSafe, Driver, FromRow, Sql, col};

use crate::feedback::application::load_dashboard::{InboxCategory, InboxFilters};
use crate::models::Feedback;

use super::laravel_dashboard::inbox_query;
use super::laravel_duplicate_store::LaravelDuplicateStore;

#[derive(FromRow)]
struct SqliteExplainRow {
    detail: String,
}

#[derive(FromRow)]
struct IndexNameRow {
    indexname: String,
}

async fn explain_postgres(sql: &Sql) -> laravel::Result<String> {
    let mut query = db::default_connection()?.query(AssertSqlSafe(format!("EXPLAIN {}", sql.text())));
    for binding in sql.bindings() {
        query = query.bind(binding.clone());
    }
    let rows: Vec<String> = query.select_as().await?;
    Ok(rows.join("\n"))
}

async fn explain_sqlite(sql: &Sql) -> laravel::Result<String> {
    let mut query = db::default_connection()?.query(AssertSqlSafe(format!("EXPLAIN QUERY PLAN {}", sql.text())));
    for binding in sql.bindings() {
        query = query.bind(binding.clone());
    }
    let rows: Vec<SqliteExplainRow> = query.select_as().await?;
    Ok(rows.into_iter().map(|row| row.detail).collect::<Vec<_>>().join("\n"))
}

#[laravel::test(app = crate::testing::create)]
async fn postgres_inbox_and_duplicate_search_use_pg_trgm_and_not_exists() -> laravel::Result<()> {
    if db::default_connection()?.driver() != Driver::Postgres {
        return Ok(());
    }

    let index_rows: Vec<IndexNameRow> = db::default_connection()?
        .query("SELECT indexname FROM pg_indexes WHERE schemaname = current_schema() AND tablename = 'feedbacks'")
        .select_as()
        .await?;
    let index_names: Vec<&str> = index_rows.iter().map(|row| row.indexname.as_str()).collect();
    for expected in [
        "feedbacks_message_trgm_idx",
        "feedbacks_email_trgm_idx",
        "feedbacks_ungrouped_candidates_idx",
    ] {
        assert!(
            index_names.contains(&expected),
            "expected index `{expected}` on feedbacks, found: {index_names:?}"
        );
    }

    let project = crate::testing::legacy_project().await?;
    let workspace_id = project.workspace_id.expect("legacy project workspace_id");

    // Seed 2,000 realistic rows (~900+ byte messages, 10% linked duplicates) so the planner
    // chooses index scans over sequential scans.
    db::default_connection()?
        .query(
            "INSERT INTO feedbacks (project_id, workspace_id, message, email, status, created_at, updated_at) \
             SELECT $1, $2, \
                    repeat('Detailed customer feedback payload for search indexing ', 16) || ' item_' || g, \
                    CASE WHEN g % 2 = 0 THEN 'visitor_' || g || '@example.test' ELSE NULL END, \
                    CASE WHEN g % 3 = 0 THEN 'resolved' ELSE 'new' END, \
                    NOW() - ((2000 - g) || ' seconds')::interval, \
                    NOW() - ((2000 - g) || ' seconds')::interval \
             FROM generate_series(1, 2000) AS g",
        )
        .bind(project.id)
        .bind(workspace_id)
        .statement()
        .await?;

    // Link 10% of rows as duplicates of earlier reports.
    db::default_connection()?
        .query(
            "WITH numbered AS ( \
                 SELECT id, row_number() OVER (ORDER BY id) AS rn \
                 FROM feedbacks WHERE project_id = $1 \
             ) \
             UPDATE feedbacks AS child \
             SET canonical_feedback_id = parent.id \
             FROM numbered AS n_child \
             JOIN numbered AS parent ON parent.rn = ((n_child.rn - 1) / 10) + 1 \
             WHERE child.id = n_child.id AND n_child.rn > 1800",
        )
        .bind(project.id)
        .statement()
        .await?;

    db::default_connection()?
        .query("SELECT gin_clean_pending_list('feedbacks_message_trgm_idx')")
        .statement()
        .await?;
    db::default_connection()?
        .query("SELECT gin_clean_pending_list('feedbacks_email_trgm_idx')")
        .statement()
        .await?;
    db::default_connection()?.query("ANALYZE feedbacks").statement().await?;

    let canonical_id = db::table("feedbacks")
        .select(["id"])
        .filter(col("project_id").eq(project.id))
        .filter(col("canonical_feedback_id").is_null())
        .order_by(col("id").desc())
        .first::<i64>()
        .await?
        .expect("canonical feedback row");
    let canonical_id = u64::try_from(canonical_id).expect("positive canonical id");

    // 1. Inbox search must use both pg_trgm GIN indexes (message and email).
    let filters = InboxFilters {
        status: None,
        category: InboxCategory::All,
        search: Some("item_1750"),
    };
    let inbox_sql = inbox_query(Feedback::project_id.eq(project.id), &filters)
        .limit(25)
        .to_sql()?;
    let inbox_plan = explain_postgres(&inbox_sql).await?;
    assert!(
        inbox_plan.contains("feedbacks_message_trgm_idx"),
        "expected inbox search plan to use feedbacks_message_trgm_idx, got:\n{inbox_plan}"
    );
    assert!(
        inbox_plan.contains("feedbacks_email_trgm_idx"),
        "expected inbox search plan to use feedbacks_email_trgm_idx, got:\n{inbox_plan}"
    );

    let store = LaravelDuplicateStore {
        workspace_id,
        project_id: project.id,
    };

    // 2. Duplicate candidate search must use NOT EXISTS and the message pg_trgm GIN index.
    let dup_search_sql = store.candidates_query(canonical_id, Some("item_1750")).to_sql()?;
    let dup_search_text = dup_search_sql.text().to_ascii_lowercase();
    assert!(
        dup_search_text.contains("not exists"),
        "expected NOT EXISTS in duplicate candidate SQL, got: {}",
        dup_search_sql.text()
    );
    assert!(
        !dup_search_text.contains("not in"),
        "duplicate candidate SQL must not use NOT IN, got: {}",
        dup_search_sql.text()
    );
    let dup_search_plan = explain_postgres(&dup_search_sql).await?;
    assert!(
        dup_search_plan.contains("feedbacks_message_trgm_idx"),
        "expected duplicate search plan to use feedbacks_message_trgm_idx, got:\n{dup_search_plan}"
    );
    assert!(
        !dup_search_plan.contains("SubPlan"),
        "expected duplicate search plan to avoid NOT IN SubPlan, got:\n{dup_search_plan}"
    );

    // 3. Unsearched duplicate candidates must use an ordered index scan + Anti Join without sorting or full scan.
    let dup_list_sql = store.candidates_query(canonical_id, None).to_sql()?;
    let dup_list_plan = explain_postgres(&dup_list_sql).await?;
    assert!(
        dup_list_plan.contains("Anti Join"),
        "expected unsearched duplicate candidates plan to use Anti Join, got:\n{dup_list_plan}"
    );
    assert!(
        dup_list_plan.contains("feedbacks_ungrouped_candidates_idx")
            || dup_list_plan.contains("feedbacks_project_id_created_at_id_index"),
        "expected unsearched duplicate candidates plan to use an ordered candidate index, got:\n{dup_list_plan}"
    );
    assert!(
        !dup_list_plan.contains("SubPlan"),
        "expected unsearched duplicate candidates plan to avoid NOT IN SubPlan, got:\n{dup_list_plan}"
    );
    assert!(
        !dup_list_plan.contains("Sort  ("),
        "expected unsearched duplicate candidates plan to avoid Sort, got:\n{dup_list_plan}"
    );
    assert!(
        !dup_list_plan.contains("Seq Scan on feedbacks"),
        "expected unsearched duplicate candidates plan to avoid Seq Scan, got:\n{dup_list_plan}"
    );

    Ok(())
}

#[laravel::test(app = crate::testing::create)]
async fn sqlite_duplicate_candidates_use_not_exists_and_partial_index_without_temp_sort() -> laravel::Result<()> {
    if db::default_connection()?.driver() != Driver::Sqlite {
        return Ok(());
    }

    let project = crate::testing::legacy_project().await?;
    let workspace_id = project.workspace_id.expect("legacy project workspace_id");

    db::default_connection()?
        .query(
            "WITH RECURSIVE seq(x) AS ( \
                 SELECT 1 UNION ALL SELECT x + 1 FROM seq WHERE x < 200 \
             ) \
             INSERT INTO feedbacks (project_id, workspace_id, message, status, created_at, updated_at) \
             SELECT $1, $2, 'Feedback item #' || x, 'new', \
                    datetime('2026-12-01 00:00:00', '+' || x || ' seconds'), \
                    datetime('2026-12-01 00:00:00', '+' || x || ' seconds') \
             FROM seq",
        )
        .bind(project.id)
        .bind(workspace_id)
        .statement()
        .await?;

    db::default_connection()?.query("ANALYZE").statement().await?;

    let canonical_id = db::table("feedbacks")
        .select(["id"])
        .filter(col("project_id").eq(project.id))
        .order_by(col("id").desc())
        .first::<i64>()
        .await?
        .expect("canonical feedback row");
    let canonical_id = u64::try_from(canonical_id).expect("positive canonical id");

    let store = LaravelDuplicateStore {
        workspace_id,
        project_id: project.id,
    };

    let dup_list_sql = store.candidates_query(canonical_id, None).to_sql()?;
    let dup_list_text = dup_list_sql.text().to_ascii_lowercase();
    assert!(
        dup_list_text.contains("not exists"),
        "expected NOT EXISTS in duplicate candidate SQL, got: {}",
        dup_list_sql.text()
    );
    assert!(
        !dup_list_text.contains("not in"),
        "duplicate candidate SQL must not use NOT IN, got: {}",
        dup_list_sql.text()
    );

    let plan = explain_sqlite(&dup_list_sql).await?;
    assert!(
        plan.contains("feedbacks_ungrouped_candidates_idx"),
        "expected SQLite plan to use feedbacks_ungrouped_candidates_idx, got:\n{plan}"
    );
    assert!(
        !plan.contains("LIST SUBQUERY"),
        "expected SQLite plan to eliminate LIST SUBQUERY, got:\n{plan}"
    );
    assert!(
        !plan.contains("TEMP B-TREE FOR ORDER BY"),
        "expected SQLite plan to eliminate TEMP B-TREE FOR ORDER BY, got:\n{plan}"
    );

    Ok(())
}
