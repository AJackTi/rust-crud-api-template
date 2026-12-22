//! The `Task` aggregate, its status value object and invariants.

use std::fmt;
use std::str::FromStr;

use time::OffsetDateTime;
use uuid::Uuid;

use crate::error::DomainError;

/// Maximum length of a task title, in characters.
pub const TITLE_MAX_LEN: usize = 120;
/// Maximum length of a task description, in characters.
pub const DESCRIPTION_MAX_LEN: usize = 2_000;

/// Workflow state of a task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[expect(
    clippy::exhaustive_enums,
    reason = "the task workflow is a closed domain ontology with exactly three states"
)]
pub enum TaskStatus {
    /// Not started yet (the initial state).
    Todo,
    /// Currently being worked on.
    InProgress,
    /// Finished.
    Done,
}

impl TaskStatus {
    /// All statuses in workflow order.
    pub const ALL: [Self; 3] = [Self::Todo, Self::InProgress, Self::Done];

    /// Stable database and API representation (`todo`, `in_progress`, `done`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Todo => "todo",
            Self::InProgress => "in_progress",
            Self::Done => "done",
        }
    }
}

impl fmt::Display for TaskStatus {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl FromStr for TaskStatus {
    type Err = DomainError;

    /// Parses a status from its database/API representation.
    ///
    /// # Errors
    ///
    /// Returns [`DomainError::Validation`] when `value` is not a known status.
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "todo" => Ok(Self::Todo),
            "in_progress" => Ok(Self::InProgress),
            "done" => Ok(Self::Done),
            other => Err(DomainError::validation(format!(
                "status must be one of: todo, in_progress, done (got {other:?})"
            ))),
        }
    }
}

/// Requested changes to an existing task; `None` leaves a field untouched.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TaskChanges {
    /// New title, when it should change.
    pub title: Option<String>,
    /// New description, when it should change.
    pub description: Option<String>,
    /// New status, when it should change.
    pub status: Option<TaskStatus>,
}

/// A task: the aggregate root of this template.
///
/// Fields are private so every mutation goes through the validated constructors
/// and [`Task::update`]. Persistence adapters rebuild instances with
/// [`Task::rehydrate`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    id: Uuid,
    title: String,
    description: String,
    status: TaskStatus,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
}

impl Task {
    /// Creates a new task in the [`TaskStatus::Todo`] state.
    ///
    /// The title is trimmed and must be 1..=[`TITLE_MAX_LEN`] characters; the
    /// description is trimmed and must be at most [`DESCRIPTION_MAX_LEN`]
    /// characters.
    ///
    /// # Errors
    ///
    /// Returns [`DomainError::Validation`] when the title or description is
    /// invalid.
    pub fn new(title: &str, description: &str, now: OffsetDateTime) -> Result<Self, DomainError> {
        let title = validate_title(title)?;
        let description = validate_description(description)?;
        Ok(Self {
            id: Uuid::new_v4(),
            title,
            description,
            status: TaskStatus::Todo,
            created_at: now,
            updated_at: now,
        })
    }

    /// Rebuilds a task from persisted data without re-validating it.
    ///
    /// Only persistence adapters should call this; all other code goes through
    /// [`Task::new`] and [`Task::update`].
    #[must_use]
    pub const fn rehydrate(
        id: Uuid,
        title: String,
        description: String,
        status: TaskStatus,
        created_at: OffsetDateTime,
        updated_at: OffsetDateTime,
    ) -> Self {
        Self {
            id,
            title,
            description,
            status,
            created_at,
            updated_at,
        }
    }

    /// Applies a set of changes atomically.
    ///
    /// Every provided field is validated before any of them is applied, so a
    /// failed update leaves the task unchanged. `updated_at` moves to `now`
    /// only when at least one field was provided.
    ///
    /// # Errors
    ///
    /// Returns [`DomainError::Validation`] when a provided title or
    /// description is invalid.
    pub fn update(&mut self, changes: TaskChanges, now: OffsetDateTime) -> Result<(), DomainError> {
        let TaskChanges {
            title,
            description,
            status,
        } = changes;
        let new_title = title.as_deref().map(validate_title).transpose()?;
        let new_description = description
            .as_deref()
            .map(validate_description)
            .transpose()?;
        let has_changes = new_title.is_some() || new_description.is_some() || status.is_some();

        if let Some(title) = new_title {
            self.title = title;
        }
        if let Some(description) = new_description {
            self.description = description;
        }
        if let Some(status) = status {
            self.status = status;
        }
        if has_changes {
            self.updated_at = now;
        }
        Ok(())
    }

    /// Unique identifier of the task.
    #[must_use]
    pub const fn id(&self) -> Uuid {
        self.id
    }

    /// Task title.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Task description (possibly empty).
    #[must_use]
    pub fn description(&self) -> &str {
        &self.description
    }

    /// Current workflow state.
    #[must_use]
    pub const fn status(&self) -> TaskStatus {
        self.status
    }

    /// Creation timestamp (UTC).
    #[must_use]
    pub const fn created_at(&self) -> OffsetDateTime {
        self.created_at
    }

    /// Last modification timestamp (UTC).
    #[must_use]
    pub const fn updated_at(&self) -> OffsetDateTime {
        self.updated_at
    }
}

fn validate_title(title: &str) -> Result<String, DomainError> {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        return Err(DomainError::validation("title must not be empty"));
    }
    if trimmed.chars().count() > TITLE_MAX_LEN {
        return Err(DomainError::validation(format!(
            "title must be at most {TITLE_MAX_LEN} characters"
        )));
    }
    Ok(trimmed.to_owned())
}

fn validate_description(description: &str) -> Result<String, DomainError> {
    let trimmed = description.trim();
    if trimmed.chars().count() > DESCRIPTION_MAX_LEN {
        return Err(DomainError::validation(format!(
            "description must be at most {DESCRIPTION_MAX_LEN} characters"
        )));
    }
    Ok(trimmed.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> OffsetDateTime {
        OffsetDateTime::from_unix_timestamp(1_700_000_000).expect("fixed timestamp is valid")
    }

    #[test]
    fn new_task_trims_fields_and_starts_as_todo() {
        let task = Task::new("  Write docs  ", "  Details  ", now()).expect("valid input");
        assert_eq!(task.title(), "Write docs");
        assert_eq!(task.description(), "Details");
        assert_eq!(task.status(), TaskStatus::Todo);
        assert_eq!(task.created_at(), now());
        assert_eq!(task.updated_at(), now());
    }

    #[test]
    fn title_is_required_and_bounded() {
        assert!(
            Task::new("   ", "", now()).is_err(),
            "blank titles must fail"
        );
        let too_long = "x".repeat(TITLE_MAX_LEN + 1);
        assert!(
            Task::new(&too_long, "", now()).is_err(),
            "long titles must fail"
        );
        let max = "x".repeat(TITLE_MAX_LEN);
        assert!(
            Task::new(&max, "", now()).is_ok(),
            "max-length title is allowed"
        );
    }

    #[test]
    fn description_is_bounded_and_optional() {
        let task = Task::new("title", "", now()).expect("empty description is allowed");
        assert_eq!(task.description(), "");
        let too_long = "x".repeat(DESCRIPTION_MAX_LEN + 1);
        assert!(
            Task::new("title", &too_long, now()).is_err(),
            "long descriptions must fail"
        );
    }

    #[test]
    fn update_applies_valid_changes_and_moves_updated_at() {
        let created = now();
        let later =
            OffsetDateTime::from_unix_timestamp(1_700_000_500).expect("fixed timestamp is valid");
        let mut task = Task::new("old", "old description", created).expect("valid input");
        task.update(
            TaskChanges {
                title: Some(" new ".to_owned()),
                description: None,
                status: Some(TaskStatus::Done),
            },
            later,
        )
        .expect("valid changes");
        assert_eq!(task.title(), "new");
        assert_eq!(task.description(), "old description");
        assert_eq!(task.status(), TaskStatus::Done);
        assert_eq!(task.created_at(), created);
        assert_eq!(task.updated_at(), later);
    }

    #[test]
    fn invalid_update_leaves_task_unchanged() {
        let created = now();
        let mut task = Task::new("keep", "description", created).expect("valid input");
        let before = task.clone();
        let later =
            OffsetDateTime::from_unix_timestamp(1_700_000_500).expect("fixed timestamp is valid");
        let result = task.update(
            TaskChanges {
                title: Some(" ".to_owned()),
                description: None,
                status: Some(TaskStatus::Done),
            },
            later,
        );
        assert!(result.is_err(), "blank title must fail validation");
        assert_eq!(task, before, "failed update must not mutate the task");
    }

    #[test]
    fn empty_update_keeps_updated_at() {
        let mut task = Task::new("title", "description", now()).expect("valid input");
        let before = task.clone();
        let later =
            OffsetDateTime::from_unix_timestamp(1_700_000_500).expect("fixed timestamp is valid");
        task.update(TaskChanges::default(), later)
            .expect("no-op update is valid");
        assert_eq!(task, before);
    }

    #[test]
    fn status_roundtrips_through_its_string_form() {
        for status in TaskStatus::ALL {
            let parsed: TaskStatus = status.as_str().parse().expect("known status parses");
            assert_eq!(parsed, status);
            assert_eq!(status.to_string(), status.as_str());
        }
        assert!(
            "paused".parse::<TaskStatus>().is_err(),
            "unknown status must fail"
        );
    }
}
