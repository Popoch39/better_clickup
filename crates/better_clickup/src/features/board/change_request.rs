//! Asking ClickUp to make a change of a Task other than its Status, as the board makes it or as
//! an Undo toast sends it back.

use clickup::{Client, Error};

use super::task_edit::TaskChange;

/// Asks ClickUp to make `change` to the Task `task_id`. What ClickUp answers with is not read:
/// the change already shows.
pub async fn send_change(client: &Client, task_id: &str, change: TaskChange) -> Result<(), Error> {
    match change {
        TaskChange::Rename(name) => client.rename_task(task_id, &name).await.map(drop),
        TaskChange::Describe(markdown) => {
            client.set_description(task_id, &markdown).await.map(drop)
        }
        TaskChange::Priority(priority) => client.set_priority(task_id, priority).await.map(drop),
        TaskChange::Dates(dates) => client
            .set_dates(task_id, dates.start, dates.due)
            .await
            .map(drop),
        TaskChange::Assign(user) => client.assign(task_id, &user.id).await.map(drop),
        TaskChange::Unassign(user_id) => client.unassign(task_id, &user_id).await.map(drop),
        TaskChange::ResolveItem(resolution) => client
            .set_checklist_item_resolved(
                &resolution.checklist_id,
                &resolution.item_id,
                resolution.resolved,
            )
            .await
            .map(drop),
        TaskChange::TimeEstimate(estimate) => {
            client.set_time_estimate(task_id, estimate).await.map(drop)
        }
        TaskChange::Points(points) => client.set_points(task_id, points).await.map(drop),
        TaskChange::AddTag(tag) => client.add_tag(task_id, &tag.name).await,
        TaskChange::RemoveTag(name) => client.remove_tag(task_id, &name).await,
        TaskChange::SetField(change) => {
            client
                .set_custom_field(task_id, &change.field_id, change.input.as_ref())
                .await
        }
    }
}
