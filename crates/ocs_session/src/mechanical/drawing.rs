//! Entidades CAD comuns, sem identidade de peça ou contribuição para a BOM.
use super::*;
use document::entities::{Line, XLine};

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ConstructionDirection {
    Horizontal,
    Vertical,
    Degrees(f64),
    Through([f64; 3]),
}

fn draw(
    session: &mut Session,
    role: LayerRole,
    build: impl FnOnce(&Document, &MechanicalProfile) -> Result<Vec<EntityType>, MechanicalError>,
) -> Result<Vec<Handle>, MechanicalError> {
    require_drawing_space(session)?;
    let model = storage::known(&session.document)?;
    storage::validate(&model)?;
    let (profile, layer, _) = active_resources(&session.document, &model, role)?;
    let entities = build(&session.document, profile)?;
    let mut doc = session.document.clone();
    let mut handles = Vec::new();
    for mut entity in entities {
        entity.common_mut().layer = layer.into();
        handles.push(
            doc.add_entity_to_layout(entity, &session.current_layout)
                .map_err(MechanicalError::from_error)?,
        );
    }
    commit_document(session, doc);
    Ok(handles)
}

fn segment(start: Vector3, end: Vector3) -> Result<Line, MechanicalError> {
    let delta = end - start;
    if !delta.length().is_finite() || delta.length() <= 1e-10 {
        return Err(MechanicalError::message(
            "Specify distinct mechanical points",
        ));
    }
    Ok(Line::from_points(start, end))
}

pub fn center_line(
    session: &mut Session,
    start: [f64; 3],
    end: [f64; 3],
) -> Result<Vec<Handle>, MechanicalError> {
    draw(session, LayerRole::Center, |_, _| {
        Ok(vec![EntityType::Line(segment(vec3(start)?, vec3(end)?)?)])
    })
}

pub fn center_mark(session: &mut Session, target: Handle) -> Result<Vec<Handle>, MechanicalError> {
    let owner = session
        .find_layout(|name| name == session.current_layout)
        .map(|(_, layout)| layout.block_record);
    draw(session, LayerRole::Center, |doc, profile| {
        let invalid =
            || MechanicalError::message("Select an XY circle or arc in the current space");
        let entity = doc.get_entity(target).ok_or_else(invalid)?;
        if Some(entity.common().owner_handle) != owner {
            return Err(invalid());
        }
        let (center, radius, normal) = match entity {
            EntityType::Circle(c) => (c.center, c.radius, c.normal),
            EntityType::Arc(a) => (a.center, a.radius, a.normal),
            _ => return Err(invalid()),
        };
        if normal != Vector3::UNIT_Z || !radius.is_finite() || radius <= 0. {
            return Err(invalid());
        }
        let span = radius + profile.text_height;
        [Vector3::UNIT_X, Vector3::UNIT_Y]
            .into_iter()
            .map(|axis| {
                let offset = axis * span;
                segment(center - offset, center + offset).map(EntityType::Line)
            })
            .collect()
    })
}

pub fn construction_line(
    session: &mut Session,
    through: [f64; 3],
    direction: ConstructionDirection,
) -> Result<Vec<Handle>, MechanicalError> {
    draw(session, LayerRole::Construction, |_, _| {
        let base = vec3(through)?;
        let line = match direction {
            ConstructionDirection::Horizontal => XLine::horizontal(base),
            ConstructionDirection::Vertical => XLine::vertical(base),
            ConstructionDirection::Degrees(a) if a.is_finite() => {
                XLine::at_angle(base, a.to_radians())
            }
            ConstructionDirection::Degrees(_) => {
                return Err(MechanicalError::message("Invalid mechanical angle"))
            }
            ConstructionDirection::Through(p) => {
                let end = vec3(p)?;
                segment(base, end)?;
                XLine::from_points(base, end)
            }
        };
        Ok(vec![EntityType::XLine(line)])
    })
}
