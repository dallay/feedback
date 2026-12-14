use laravel::db::{self, Builder, FromRow, col};
use laravel::time::{ToSpan, civil::Date};
use serde::Serialize;

#[derive(Clone, Copy)]
pub(crate) enum MetricsRange {
    Week,
    Month,
    Quarter,
}

impl From<Option<&str>> for MetricsRange {
    fn from(value: Option<&str>) -> Self {
        match value {
            Some("7") => Self::Week,
            Some("90") => Self::Quarter,
            _ => Self::Month,
        }
    }
}

impl MetricsRange {
    const fn days(self) -> i32 {
        match self {
            Self::Week => 7,
            Self::Month => 30,
            Self::Quarter => 90,
        }
    }
}

#[derive(FromRow)]
struct Bucket {
    day: Date,
    status: String,
    count: u64,
}

#[derive(Serialize)]
struct ActivityPoint {
    day: String,
    count: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DashboardMetrics {
    days: i32,
    received: u64,
    new: u64,
    in_progress: u64,
    resolved: u64,
    activity: Vec<ActivityPoint>,
}

/// Use the authorized project's subquery on the caller's workspace-bound connection.
/// The SQL results are bounded by calendar days and status, not report volume.
pub(crate) async fn load(project_ids: Builder, range: MetricsRange) -> laravel::Result<DashboardMetrics> {
    let invalid_date = |_| laravel::abort(500);
    let today = laravel::now().start_of_day().map_err(invalid_date)?;
    let days = range.days();
    let start = today.checked_sub((days - 1).days()).map_err(invalid_date)?;
    let end = today.checked_add(1.day()).map_err(invalid_date)?;
    let day = col("created_at").date();
    let buckets = db::table("feedbacks")
        .filter(col("project_id").is_in(project_ids))
        .filter(col("created_at").ge(&start))
        .filter(col("created_at").lt(&end))
        .select([
            day.clone().alias("day"),
            col("status").into(),
            col("*").count().alias("count"),
        ])
        .group_by([day, col("status")])
        .get::<Bucket>()
        .await?;

    let mut metrics = DashboardMetrics {
        days,
        received: 0,
        new: 0,
        in_progress: 0,
        resolved: 0,
        activity: Vec::with_capacity(days as usize),
    };
    for offset in 0..days {
        let date = start.date().checked_add(offset.days()).map_err(invalid_date)?;
        let mut count = 0;
        for bucket in buckets.iter().filter(|bucket| bucket.day == date) {
            count += bucket.count;
            match bucket.status.as_str() {
                "new" => metrics.new += bucket.count,
                "in progress" => metrics.in_progress += bucket.count,
                "resolved" => metrics.resolved += bucket.count,
                _ => {}
            }
        }
        metrics.received += count;
        metrics.activity.push(ActivityPoint {
            day: date.to_string(),
            count,
        });
    }
    Ok(metrics)
}
