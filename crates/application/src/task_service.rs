//! Task CRUD use cases.

use std::fmt;
use std::sync::Arc;

use crud_domain::{Task, TaskChanges, TaskFilter, TaskRepository, TaskStatus};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::error::ApplicationError;

/// Default page size for [`TaskService::list_tasks`].
pub const DEFAULT_LIST_LIMIT: u32 = 20;
/// Largest accepted page size.
pub const MAX_LIST_LIMIT: u32 = 100;
/// Largest accepted pagination offset.
pub const MAX_LIST_OFFSET: u32 = 1_000_000;

/// Input for [`TaskService::create_task`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateTaskInput {
    /// Title of the new task (validated by the domain).
    pub title: String,
    /// Optional description; pass an empty string when omitted.
    pub description: String,
}

/// Input for [`TaskService::update_task`]; `None` leaves a field unchanged.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpdateTaskInput {
    /// New title, when it should change.
    pub title: Option<String>,
    /// New description, when it should change.
    pub description: Option<String>,
    /// New status, when it should change.
    pub status: Option<TaskStatus>,
}

/// Input for [`TaskService::list_tasks`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListTasksInput {
    /// Optional status filter.
    pub status: Option<TaskStatus>,
    /// Page size (`1..=MAX_LIST_LIMIT`).
    pub limit: u32,
    /// Number of rows to skip (`<= MAX_LIST_OFFSET`).
    pub offset: u32,
}

impl Default for ListTasksInput {
    fn default() -> Self {
        Self {
            status: None,
            limit: DEFAULT_LIST_LIMIT,
            offset: 0,
        }
    }
}

/// A page of tasks returned by [`TaskService::list_tasks`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskList {
    /// Tasks in the requested page (newest first).
    pub items: Vec<Task>,
    /// Total number of tasks matching the filter.
    pub total: u64,
    /// Page size that was applied.
    pub limit: u32,
    /// Offset that was applied.
    pub offset: u32,
}

/// Task use cases: the application service for the `Task` aggregate.
#[derive(Clone)]
pub struct TaskService {
    repository: Arc<dyn TaskRepository>,
}

impl fmt::Debug for TaskService {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("TaskService")
    }
}

impl TaskService {
    /// Creates the service on top of a repository port.
    #[must_use]
    pub fn new(repository: Arc<dyn TaskRepository>) -> Self {
        Self { repository }
    }

    /// Creates a new task in the `todo` state.
    ///
    /// # Errors
    ///
    /// Returns [`ApplicationError::Validation`] for invalid input and
    /// [`ApplicationError::Internal`] when the repository fails.
    pub async fn create_task(&self, input: CreateTaskInput) -> Result<Task, ApplicationError> {
        let task = Task::new(&input.title, &input.description, OffsetDateTime::now_utc())?;
        self.repository.create(&task).await?;
        Ok(task)
    }

    /// Returns a task by id.
    ///
    /// # Errors
    ///
    /// Returns [`ApplicationError::NotFound`] when the task does not exist and
    /// [`ApplicationError::Internal`] when the repository fails.
    pub async fn get_task(&self, id: Uuid) -> Result<Task, ApplicationError> {
        self.repository
            .find_by_id(id)
            .await?
            .ok_or(ApplicationError::NotFound)
    }

    /// Lists tasks with optional status filtering and pagination.
    ///
    /// # Errors
    ///
    /// Returns [`ApplicationError::Validation`] when `limit` or `offset` is out
    /// of range and [`ApplicationError::Internal`] when the repository fails.
    pub async fn list_tasks(&self, input: ListTasksInput) -> Result<TaskList, ApplicationError> {
        if input.limit == 0 || input.limit > MAX_LIST_LIMIT {
            return Err(ApplicationError::validation(format!(
                "limit must be between 1 and {MAX_LIST_LIMIT}"
            )));
        }
        if input.offset > MAX_LIST_OFFSET {
            return Err(ApplicationError::validation(format!(
                "offset must be at most {MAX_LIST_OFFSET}"
            )));
        }
        let filter = TaskFilter {
            status: input.status,
            limit: input.limit,
            offset: input.offset,
        };
        let page = self.repository.list(&filter).await?;
        Ok(TaskList {
            items: page.items,
            total: page.total,
            limit: input.limit,
            offset: input.offset,
        })
    }

    /// Applies partial changes to an existing task.
    ///
    /// # Errors
    ///
    /// Returns [`ApplicationError::NotFound`] when the task does not exist,
    /// [`ApplicationError::Validation`] for invalid fields and
    /// [`ApplicationError::Internal`] when the repository fails.
    pub async fn update_task(
        &self,
        id: Uuid,
        input: UpdateTaskInput,
    ) -> Result<Task, ApplicationError> {
        let mut task = self.get_task(id).await?;
        task.update(
            TaskChanges {
                title: input.title,
                description: input.description,
                status: input.status,
            },
            OffsetDateTime::now_utc(),
        )?;
        self.repository.update(&task).await?;
        Ok(task)
    }

    /// Deletes a task by id.
    ///
    /// # Errors
    ///
    /// Returns [`ApplicationError::NotFound`] when the task does not exist and
    /// [`ApplicationError::Internal`] when the repository fails.
    pub async fn delete_task(&self, id: Uuid) -> Result<(), ApplicationError> {
        if self.repository.delete(id).await? {
            Ok(())
        } else {
            Err(ApplicationError::NotFound)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use async_trait::async_trait;
    use crud_domain::{RepositoryError, TaskPage};
    use time::OffsetDateTime;

    use super::*;

    #[derive(Debug, Default)]
    struct InMemoryTaskRepository {
        tasks: Mutex<HashMap<Uuid, Task>>,
    }

    impl InMemoryTaskRepository {
        fn seed(&self, task: Task) {
            self.tasks
                .lock()
                .expect("test repository lock is not poisoned")
                .insert(task.id(), task);
        }
    }

    #[async_trait]
    impl TaskRepository for InMemoryTaskRepository {
        async fn create(&self, task: &Task) -> Result<(), RepositoryError> {
            self.tasks
                .lock()
                .expect("test repository lock is not poisoned")
                .insert(task.id(), task.clone());
            Ok(())
        }

        async fn find_by_id(&self, id: Uuid) -> Result<Option<Task>, RepositoryError> {
            Ok(self
                .tasks
                .lock()
                .expect("test repository lock is not poisoned")
                .get(&id)
                .cloned())
        }

        async fn update(&self, task: &Task) -> Result<(), RepositoryError> {
            let mut tasks = self
                .tasks
                .lock()
                .expect("test repository lock is not poisoned");
            if let Some(existing) = tasks.get_mut(&task.id()) {
                *existing = task.clone();
                Ok(())
            } else {
                Err(RepositoryError::NotFound)
            }
        }

        async fn delete(&self, id: Uuid) -> Result<bool, RepositoryError> {
            Ok(self
                .tasks
                .lock()
                .expect("test repository lock is not poisoned")
                .remove(&id)
                .is_some())
        }

        async fn list(&self, filter: &TaskFilter) -> Result<TaskPage, RepositoryError> {
            let tasks = self
                .tasks
                .lock()
                .expect("test repository lock is not poisoned");
            let mut items: Vec<Task> = tasks
                .values()
                .filter(|task| filter.status.is_none_or(|status| task.status() == status))
                .cloned()
                .collect();
            items.sort_by(|left, right| {
                right
                    .created_at()
                    .cmp(&left.created_at())
                    .then_with(|| left.id().cmp(&right.id()))
            });
            let total = u64::try_from(items.len()).unwrap_or(u64::MAX);
            let limit = usize::try_from(filter.limit).unwrap_or(usize::MAX);
            let offset = usize::try_from(filter.offset).unwrap_or(usize::MAX);
            let items = items.into_iter().skip(offset).take(limit).collect();
            Ok(TaskPage { items, total })
        }
    }

    #[derive(Debug)]
    struct FailingRepository;

    #[async_trait]
    impl TaskRepository for FailingRepository {
        async fn create(&self, _task: &Task) -> Result<(), RepositoryError> {
            Err(RepositoryError::Unexpected("connection lost".to_owned()))
        }

        async fn find_by_id(&self, _id: Uuid) -> Result<Option<Task>, RepositoryError> {
            Err(RepositoryError::Unexpected("connection lost".to_owned()))
        }

        async fn update(&self, _task: &Task) -> Result<(), RepositoryError> {
            Err(RepositoryError::Unexpected("connection lost".to_owned()))
        }

        async fn delete(&self, _id: Uuid) -> Result<bool, RepositoryError> {
            Err(RepositoryError::Unexpected("connection lost".to_owned()))
        }

        async fn list(&self, _filter: &TaskFilter) -> Result<TaskPage, RepositoryError> {
            Err(RepositoryError::Unexpected("connection lost".to_owned()))
        }
    }

    fn service() -> TaskService {
        TaskService::new(Arc::new(InMemoryTaskRepository::default()))
    }

    #[tokio::test]
    async fn create_get_update_delete_lifecycle() {
        let service = service();
        let task = service
            .create_task(CreateTaskInput {
                title: "  Ship template ".to_owned(),
                description: "Write tests".to_owned(),
            })
            .await
            .expect("create succeeds");
        assert_eq!(task.title(), "Ship template");
        assert_eq!(task.status(), TaskStatus::Todo);

        let loaded = service.get_task(task.id()).await.expect("get succeeds");
        assert_eq!(loaded, task);

        let updated = service
            .update_task(
                task.id(),
                UpdateTaskInput {
                    title: Some("Ship it".to_owned()),
                    description: None,
                    status: Some(TaskStatus::InProgress),
                },
            )
            .await
            .expect("update succeeds");
        assert_eq!(updated.title(), "Ship it");
        assert_eq!(updated.description(), "Write tests");
        assert_eq!(updated.status(), TaskStatus::InProgress);

        service
            .delete_task(task.id())
            .await
            .expect("delete succeeds");
        assert_eq!(
            service.get_task(task.id()).await,
            Err(ApplicationError::NotFound)
        );
    }

    #[tokio::test]
    async fn create_rejects_invalid_input() {
        let service = service();
        let error = service
            .create_task(CreateTaskInput {
                title: "   ".to_owned(),
                description: String::new(),
            })
            .await;
        assert!(
            matches!(error, Err(ApplicationError::Validation(_))),
            "blank title must be a validation error: {error:?}"
        );
    }

    #[tokio::test]
    async fn missing_tasks_map_to_not_found() {
        let service = service();
        let missing_id = Uuid::new_v4();
        assert_eq!(
            service.get_task(missing_id).await,
            Err(ApplicationError::NotFound)
        );
        assert_eq!(
            service
                .update_task(missing_id, UpdateTaskInput::default())
                .await,
            Err(ApplicationError::NotFound)
        );
        assert_eq!(
            service.delete_task(missing_id).await,
            Err(ApplicationError::NotFound)
        );
    }

    #[tokio::test]
    async fn list_validates_pagination_bounds() {
        let service = service();
        for (limit, offset) in [(0, 0), (MAX_LIST_LIMIT + 1, 0), (10, MAX_LIST_OFFSET + 1)] {
            let result = service
                .list_tasks(ListTasksInput {
                    status: None,
                    limit,
                    offset,
                })
                .await;
            assert!(
                matches!(result, Err(ApplicationError::Validation(_))),
                "limit={limit} offset={offset} must fail validation"
            );
        }
    }

    #[tokio::test]
    async fn list_filters_by_status_and_paginates() {
        let repository = Arc::new(InMemoryTaskRepository::default());
        let base =
            OffsetDateTime::from_unix_timestamp(1_700_000_000).expect("fixed timestamp is valid");
        for index in 0..5 {
            let mut task = Task::new(&format!("task {index}"), "", base).expect("valid task");
            if index % 2 == 0 {
                task.update(
                    TaskChanges {
                        status: Some(TaskStatus::Done),
                        ..TaskChanges::default()
                    },
                    base,
                )
                .expect("valid status change");
            }
            repository.seed(task);
        }
        let service = TaskService::new(repository);

        let page = service
            .list_tasks(ListTasksInput {
                status: Some(TaskStatus::Done),
                limit: 1,
                offset: 1,
            })
            .await
            .expect("list succeeds");
        assert_eq!(page.total, 3, "three tasks are done");
        assert_eq!(page.items.len(), 1, "limit of one item");
        assert_eq!(page.limit, 1);
        assert_eq!(page.offset, 1);
        assert_eq!(
            page.items[0].status(),
            TaskStatus::Done,
            "filter must be applied"
        );
    }

    #[tokio::test]
    async fn repository_failures_map_to_internal_errors() {
        let service = TaskService::new(Arc::new(FailingRepository));
        let error = service
            .create_task(CreateTaskInput {
                title: "title".to_owned(),
                description: String::new(),
            })
            .await;
        assert_eq!(
            error,
            Err(ApplicationError::Internal("connection lost".to_owned()))
        );
    }
}
