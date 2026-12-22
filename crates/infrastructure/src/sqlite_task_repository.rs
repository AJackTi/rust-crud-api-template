//! SQLx/SQLite implementation of [`TaskRepository`].

use async_trait::async_trait;
use crud_domain::{RepositoryError, Task, TaskFilter, TaskPage, TaskRepository, TaskStatus};
use sqlx::FromRow;
use sqlx::sqlite::SqlitePool;
use time::format_description::well_known::Rfc3339;
use time::macros::format_description;
use time::{OffsetDateTime, UtcOffset};
use uuid::Uuid;

/// SQLite-backed task repository.
#[derive(Debug, Clone)]
pub struct SqliteTaskRepository {
    pool: SqlitePool,
}

impl SqliteTaskRepository {
    /// Creates a repository on top of an existing `SQLx` pool.
    #[must_use]
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(Debug, FromRow)]
struct TaskRow {
    id: String,
    title: String,
    description: String,
    status: String,
    created_at: String,
    updated_at: String,
}

const SELECT_COLUMNS: &str = "id, title, description, status, created_at, updated_at";

fn unexpected(message: impl Into<String>) -> RepositoryError {
    RepositoryError::Unexpected(message.into())
}

fn format_timestamp(timestamp: OffsetDateTime) -> String {
    // Fixed-width UTC timestamp (millisecond precision) so TEXT ordering is chronological.
    static FORMAT: &[time::format_description::BorrowedFormatItem<'static>] =
        format_description!("[year]-[month]-[day]T[hour]:[minute]:[second].[subsecond digits:3]Z");
    timestamp
        .to_offset(UtcOffset::UTC)
        .format(FORMAT)
        .expect("UTC timestamps always format as RFC 3339")
}

fn parse_timestamp(raw: &str, column: &str) -> Result<OffsetDateTime, RepositoryError> {
    OffsetDateTime::parse(raw, &Rfc3339)
        .map_err(|error| unexpected(format!("invalid {column} timestamp in database: {error}")))
}

fn to_domain(row: TaskRow) -> Result<Task, RepositoryError> {
    let id = Uuid::parse_str(&row.id)
        .map_err(|error| unexpected(format!("invalid task id in database: {error}")))?;
    let status = row
        .status
        .parse::<TaskStatus>()
        .map_err(|error| unexpected(format!("invalid task status in database: {error}")))?;
    let created_at = parse_timestamp(&row.created_at, "created_at")?;
    let updated_at = parse_timestamp(&row.updated_at, "updated_at")?;
    Ok(Task::rehydrate(
        id,
        row.title,
        row.description,
        status,
        created_at,
        updated_at,
    ))
}

#[async_trait]
impl TaskRepository for SqliteTaskRepository {
    async fn create(&self, task: &Task) -> Result<(), RepositoryError> {
        sqlx::query(
            "INSERT INTO tasks (id, title, description, status, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(task.id().to_string())
        .bind(task.title())
        .bind(task.description())
        .bind(task.status().as_str())
        .bind(format_timestamp(task.created_at()))
        .bind(format_timestamp(task.updated_at()))
        .execute(&self.pool)
        .await
        .map_err(|error| unexpected(format!("insert task: {error}")))?;
        Ok(())
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<Task>, RepositoryError> {
        let query = format!("SELECT {SELECT_COLUMNS} FROM tasks WHERE id = ?");
        let row = sqlx::query_as::<_, TaskRow>(&query)
            .bind(id.to_string())
            .fetch_optional(&self.pool)
            .await
            .map_err(|error| unexpected(format!("select task: {error}")))?;
        row.map(to_domain).transpose()
    }

    async fn update(&self, task: &Task) -> Result<(), RepositoryError> {
        let result = sqlx::query(
            "UPDATE tasks SET title = ?, description = ?, status = ?, updated_at = ? WHERE id = ?",
        )
        .bind(task.title())
        .bind(task.description())
        .bind(task.status().as_str())
        .bind(format_timestamp(task.updated_at()))
        .bind(task.id().to_string())
        .execute(&self.pool)
        .await
        .map_err(|error| unexpected(format!("update task: {error}")))?;
        if result.rows_affected() == 0 {
            return Err(RepositoryError::NotFound);
        }
        Ok(())
    }

    async fn delete(&self, id: Uuid) -> Result<bool, RepositoryError> {
        let result = sqlx::query("DELETE FROM tasks WHERE id = ?")
            .bind(id.to_string())
            .execute(&self.pool)
            .await
            .map_err(|error| unexpected(format!("delete task: {error}")))?;
        Ok(result.rows_affected() > 0)
    }

    async fn list(&self, filter: &TaskFilter) -> Result<TaskPage, RepositoryError> {
        let status = filter.status.map(TaskStatus::as_str);
        let limit = i64::from(filter.limit);
        let offset = i64::from(filter.offset);

        let total: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM tasks WHERE (? IS NULL OR status = ?)")
                .bind(status)
                .bind(status)
                .fetch_one(&self.pool)
                .await
                .map_err(|error| unexpected(format!("count tasks: {error}")))?;

        let query = format!(
            "SELECT {SELECT_COLUMNS} FROM tasks \
             WHERE (? IS NULL OR status = ?) \
             ORDER BY created_at DESC, id ASC LIMIT ? OFFSET ?"
        );
        let rows = sqlx::query_as::<_, TaskRow>(&query)
            .bind(status)
            .bind(status)
            .bind(limit)
            .bind(offset)
            .fetch_all(&self.pool)
            .await
            .map_err(|error| unexpected(format!("list tasks: {error}")))?;

        let items = rows
            .into_iter()
            .map(to_domain)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(TaskPage {
            items,
            total: u64::try_from(total).unwrap_or(0),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::connect;

    fn timestamp(seconds: i64) -> OffsetDateTime {
        OffsetDateTime::from_unix_timestamp(seconds).expect("fixed timestamp is valid")
    }

    async fn repository() -> SqliteTaskRepository {
        let pool = connect("sqlite::memory:")
            .await
            .expect("in-memory database connects");
        SqliteTaskRepository::new(pool)
    }

    fn task(title: &str, created_seconds: i64) -> Task {
        Task::new(title, "description", timestamp(created_seconds)).expect("valid task")
    }

    #[tokio::test]
    async fn create_find_update_delete_roundtrip() {
        let repository = repository().await;
        let mut task = task("first", 1_700_000_000);
        repository.create(&task).await.expect("create succeeds");

        let loaded = repository
            .find_by_id(task.id())
            .await
            .expect("find succeeds")
            .expect("task exists");
        assert_eq!(loaded, task, "persisted task must match the original");

        task.update(
            crud_domain::TaskChanges {
                title: Some("renamed".to_owned()),
                description: Some("updated".to_owned()),
                status: Some(TaskStatus::Done),
            },
            timestamp(1_700_000_600),
        )
        .expect("valid update");
        repository.update(&task).await.expect("update succeeds");
        let loaded = repository
            .find_by_id(task.id())
            .await
            .expect("find succeeds")
            .expect("task exists");
        assert_eq!(loaded, task, "updated task must round-trip");

        assert!(
            repository.delete(task.id()).await.expect("delete succeeds"),
            "existing task must be deleted"
        );
        assert!(
            repository
                .find_by_id(task.id())
                .await
                .expect("find succeeds")
                .is_none(),
            "deleted task must not be found"
        );
        assert!(
            !repository.delete(task.id()).await.expect("delete succeeds"),
            "deleting twice returns false"
        );
    }

    #[tokio::test]
    async fn updating_or_deleting_a_missing_task_reports_not_found() {
        let repository = repository().await;
        let missing = task("missing", 1_700_000_000);
        assert_eq!(
            repository.update(&missing).await,
            Err(RepositoryError::NotFound)
        );
        assert!(
            !repository
                .delete(missing.id())
                .await
                .expect("delete succeeds"),
            "missing task delete returns false"
        );
    }

    #[tokio::test]
    async fn list_filters_orders_and_paginates() {
        let repository = repository().await;
        let mut done_task = task("done", 1_700_000_300);
        done_task
            .update(
                crud_domain::TaskChanges {
                    status: Some(TaskStatus::Done),
                    ..crud_domain::TaskChanges::default()
                },
                timestamp(1_700_000_301),
            )
            .expect("valid update");
        repository
            .create(&task("oldest", 1_700_000_100))
            .await
            .expect("create");
        repository
            .create(&task("middle", 1_700_000_200))
            .await
            .expect("create");
        repository.create(&done_task).await.expect("create");

        let page = repository
            .list(&TaskFilter {
                status: None,
                limit: 2,
                offset: 0,
            })
            .await
            .expect("list succeeds");
        assert_eq!(page.total, 3);
        let titles: Vec<&str> = page.items.iter().map(Task::title).collect();
        assert_eq!(titles, ["done", "middle"], "newest tasks come first");

        let filtered = repository
            .list(&TaskFilter {
                status: Some(TaskStatus::Done),
                limit: 10,
                offset: 0,
            })
            .await
            .expect("list succeeds");
        assert_eq!(filtered.total, 1);
        assert_eq!(filtered.items.len(), 1);
        assert_eq!(filtered.items[0].title(), "done");

        let second_page = repository
            .list(&TaskFilter {
                status: None,
                limit: 2,
                offset: 2,
            })
            .await
            .expect("list succeeds");
        assert_eq!(second_page.total, 3);
        let titles: Vec<&str> = second_page.items.iter().map(Task::title).collect();
        assert_eq!(titles, ["oldest"], "offset skips the first two tasks");
    }
}
