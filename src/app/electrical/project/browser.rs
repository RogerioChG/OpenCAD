//! Read-only discovery for the browser's project chooser.
#[cfg(target_arch = "wasm32")]
use super::*;

#[cfg(target_arch = "wasm32")]
impl OpenCADStudio {
    pub(super) fn project_browse(&mut self) -> Task<Message> {
        self.project_task(async {
            let projects = project::Repository::stored_projects()
                .await
                .map_err(|error| {
                    crate::t!("Could not list stored projects: %{error}", error = error)
                        .into_owned()
                })?;
            // No Session::refresh, Completion::session or database access:
            // the active project's SQLite lifecycle belongs to open/close.
            Ok(Completion {
                browser_projects: Some(projects),
                ..Default::default()
            })
        })
    }
}
