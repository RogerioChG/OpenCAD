//! Categorias de erro voltadas ao usuário; detalhes técnicos do adaptador ficam no log.
pub(in crate::app) fn text(error: &str) -> String {
    log::warn!("Mechanical command: {error}");
    #[cfg(test)]
    eprintln!("MECHANICAL_TECHNICAL_ERROR {error}");
    let message = if error.contains("Select an XY circle") {
        crate::t!("Select an XY circle or arc in the current space.")
    } else if error.contains("distinct mechanical points") {
        crate::t!("Specify two distinct points.")
    } else if error.contains("Construction layer is plottable") {
        crate::t!("Turn off plotting for the construction layer before drawing.")
    } else if error.contains("Mechanical layer is locked") {
        crate::t!("Unlock the mechanical layer before drawing.")
    } else if error.contains("active viewport") {
        crate::t!("Exit the viewport before drawing in paper space.")
    } else if error.contains("model space only") || error.contains("source type or space is unsupported") {
        crate::t!("Copy supported geometry and annotations in model space only.")
    } else if error.contains("OCMSETUP") {
        crate::t!("Run OCMSETUP to create the mechanical profile and its resources.")
    } else if error.contains("already reserved")
        || error.contains("item number space exhausted")
    {
        crate::t!("The mechanical item number is reserved or unavailable. Choose another number.")
    } else if error.contains("Geometry already carries mechanical semantics") {
        crate::t!("This geometry already has a mechanical reference. Use its existing occurrence or select unassigned geometry.")
    } else if error.contains("profile/revision") {
        crate::t!("The existing mechanical profile revision is preserved. An explicit migration is required.")
    } else if error.contains("units") || error.contains("length") || error.contains("finite") {
        crate::t!("The drawing units or mechanical lengths are incompatible. Convert units explicitly before applying the metric profile.")
    } else if error.contains("schema") || error.contains("unsupported mechanical") {
        crate::t!("Unsupported mechanical data version; original data is preserved.")
    } else if error.contains("incompatible CAD type") {
        crate::t!("A mechanical annotation has an incompatible CAD type or column count. Restore it before updating.")
    } else if error.contains("Select existing geometry") {
        crate::t!("Select existing geometry before creating the mechanical reference.")
    } else if error.contains("Missing entity")
        || error.contains("missing entity")
        || error.contains("occurrence")
        || error.contains("Occurrence")
        || error.contains("definition")
    {
        crate::t!("The mechanical reference or its geometry is missing or ambiguous. Run OCMAUDIT and select a valid reference.")
    } else if error.contains("BOM item") || error.contains("BOM row") {
        crate::t!("The selected occurrence has no valid BOM item. Run OCMAUDIT.")
    } else if error.contains("cycle") {
        crate::t!("Cycle in physical part occurrences.")
    } else if error.contains("4 MiB") {
        crate::t!("The mechanical data exceeds the supported size limit.")
    } else {
        crate::t!("Mechanical data is invalid or incomplete. Original data is preserved; run OCMAUDIT and review the application log.")
    };
    message.into_owned()
}
