//! Bounded, derived placement in NOD. Never TABLE authoring or mechanical STATE.
//! Register only on the Session candidate before publication.
use document::entities::table::CellType;
use document::entities::{AttachmentPoint, Table};
use document::objects::{ObjectType, XRecord, XRecordEntry, XRecordValue};
use document::types::Vector3;
use document::xdata::XDataValue as X;
use document::{Document, EntityType, Handle};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

const NAMESPACE: &str = "OCS_TABLE_DERIVED_PLACEMENT";
const VERSION: u32 = 4;
const LEGACY_VERSION: u32 = 3;
const MAX_BYTES: usize = 256 * 1024;
const MAX_CELLS: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TablePlacementError(pub String);
impl std::fmt::Display for TablePlacementError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for TablePlacementError {}
fn error(h: Handle, why: &str) -> TablePlacementError {
    TablePlacementError(format!(
        "TABLE {}: {why}; mechanical update cancelled before commit",
        h.value()
    ))
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Anchor {
    row: usize,
    col: usize,
    inputs: String,
    center: Vector3,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PictureProof {
    owner: Handle,
    count: usize,
    layout: String,
    members: String,
    shape: String,
    // Resource-independent generation inputs; never infer these from native None.
    recipe: String,
    block: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Payload {
    schema_version: u32,
    source: Handle,
    opt_in: bool,
    anchors: Vec<Anchor>,
    picture: Option<PictureProof>,
    checksum: String,
}
fn digest(value: &Value) -> Option<String> {
    fn ordered(v: &Value) -> Value {
        match v {
            Value::Object(m) => {
                let mut keys: Vec<_> = m.keys().collect();
                keys.sort();
                Value::Object(
                    keys.into_iter()
                        .map(|k| (k.clone(), ordered(&m[k])))
                        .collect(),
                )
            }
            Value::Array(a) => Value::Array(a.iter().map(ordered).collect()),
            _ => v.clone(),
        }
    }
    let result: String = Sha256::digest(serde_json::to_vec(&ordered(value)).ok()?)
        .iter().map(|b| format!("{b:02x}")).collect();
    #[cfg(any(test, feature = "test-hooks"))]
    PROJECTION_INPUTS.with(|t| {
        if let Some(inputs)=t.borrow_mut().as_mut() {
            inputs.push(json!({"value":value,"digest":&result}));
        }
    });
    Some(result)
}
fn checksum(p: &Payload) -> Option<String> {
    digest(
        &json!({"schema":p.schema_version,"source":p.source,"opt_in":p.opt_in,"anchors":p.anchors,"picture":p.picture}),
    )
}
fn key(handle: Handle) -> String {
    format!("T{:X}", handle.value())
}
fn unique(
    doc: &Document,
    owner: Handle,
    name: &str,
) -> Result<Option<Handle>, TablePlacementError> {
    let Some(ObjectType::Dictionary(dict)) = doc.objects.get(&owner) else {
        return Err(error(owner, "invalid placement dictionary"));
    };
    if dict.handle != owner {
        return Err(error(owner, "placement dictionary identity mismatch"));
    }
    let mut found = dict
        .entries
        .iter()
        .filter(|(n, _)| n.eq_ignore_ascii_case(name));
    let first = found.next().map(|(_, h)| *h);
    if found.next().is_some() {
        return Err(error(owner, "duplicate placement key"));
    }
    Ok(first)
}
// Private typed classification keeps unsupported envelopes distinct from
// provenance, JSON and known-schema integrity failures throughout capture.
enum PlacementRecord {
    Absent,
    Known(Handle, Payload),
    Unsupported { version: u32 },
}
fn read_record(
    doc: &Document,
    source: Handle,
) -> Result<PlacementRecord, TablePlacementError> {
    let root = doc.header.named_objects_dict_handle;
    if root.is_null() && doc.named_objects_dictionary().is_none() {
        return Ok(PlacementRecord::Absent);
    }
    let Some(owner) = unique(doc, root, NAMESPACE)? else {
        return Ok(PlacementRecord::Absent);
    };
    if !matches!(doc.objects.get(&owner),Some(ObjectType::Dictionary(d)) if d.owner==root) {
        return Err(error(source, "invalid placement namespace owner"));
    }
    let Some(handle) = unique(doc, owner, &key(source))? else {
        return Ok(PlacementRecord::Absent);
    };
    let Some(ObjectType::XRecord(rec)) = doc.objects.get(&handle) else {
        return Err(error(source, "placement payload is not an XRecord"));
    };
    if rec.owner != owner || rec.handle != handle || !rec.entries_complete {
        return Err(error(source, "invalid placement record provenance"));
    }
    let mut text = String::new();
    if !matches!(rec.entries.first(),Some(e) if e.code==340&&matches!(e.value,XRecordValue::Handle(h) if h==source))
    {
        return Err(error(
            source,
            "placement source reference is missing or foreign",
        ));
    }
    for entry in rec.entries.iter().skip(1) {
        let (1, XRecordValue::String(chunk)) = (entry.code, &entry.value) else {
            return Err(error(source, "unexpected placement entry"));
        };
        if text.len().saturating_add(chunk.len()) > MAX_BYTES {
            return Err(error(source, "placement payload exceeds limit"));
        }
        text.push_str(chunk);
    }
    let value: Value =
        serde_json::from_str(&text).map_err(|_| error(source, "invalid placement JSON"))?;
    // Classify only a bounded, valid envelope as an unsupported version.
    // Known corruption never becomes optional NotApplicable for batch repair.
    let version = value.get("schema_version").and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok()).filter(|v| *v != 0)
        .ok_or_else(|| error(source, "invalid placement schema version"))?;
    let payload_source: Handle = serde_json::from_value(
        value.get("source").cloned().ok_or_else(|| error(source, "placement source identity is missing"))?
    ).map_err(|_| error(source, "invalid placement source identity"))?;
    if payload_source != source || !matches!(doc.get_entity(source), Some(EntityType::Table(_))) {
        return Err(error(source, "placement source identity is foreign or missing"));
    }
    if version != VERSION && version != LEGACY_VERSION {
        return Ok(PlacementRecord::Unsupported { version });
    }
    let p: Payload =
        serde_json::from_value(value.clone()).map_err(|_| error(source, "invalid placement schema"))?;
    let typed=serde_json::to_value(&p).map_err(|_|error(source,"placement typed envelope unavailable"))?;
    if uninterpreted_payload_field(&value,&typed) {return Err(error(source,"uninterpreted placement field; raw payload retained"));}
    let mut cells = BTreeSet::new();
    if !p.opt_in
        || p.source != source
        || p.anchors.len() > MAX_CELLS
        || !matches!(doc.get_entity(source), Some(EntityType::Table(_)))
        || !p.anchors.iter().all(|a| cells.insert((a.row, a.col)))
        || checksum(&p).as_deref() != Some(p.checksum.as_str())
    {
        return Err(error(
            source,
            "placement identity, bounds or checksum mismatch",
        ));
    }
    Ok(PlacementRecord::Known(handle, p))
}
fn record(doc: &Document, source: Handle) -> Result<Option<(Handle, Payload)>, TablePlacementError> {
    match read_record(doc, source)? {
        PlacementRecord::Absent => Ok(None),
        PlacementRecord::Known(handle, payload) => Ok(Some((handle, payload))),
        PlacementRecord::Unsupported { version } => Err(error(source, &format!("unsupported placement schema {version}, payload retained"))),
    }
}
// Absolute origin is deliberately outside local layout dependencies. It is
// applied by the TABLE/INSERT frame, so coherent XYZ translation reuses proof.
pub(super) struct Context {
    common: String,
    fonts: BTreeMap<(String, String), Option<String>>,
    legacy: bool,
    prepared: Option<Table>,
}
pub(super) fn context_for(doc: &Document, h: Handle) -> Option<Context> {
    record(doc, h).ok()??;
    let Some(EntityType::Table(t)) = doc.get_entity(h) else {
        return None;
    };
    Context::new(doc, t)
}
impl Context {
    fn new(doc: &Document, t: &Table) -> Option<Self> {
        if t.table_style_handle.is_some() && super::super::effective_table_style(t,doc).is_none() {return None;}
        Some(Self {common:digest(&super::effective::common(t,doc))?,fonts:BTreeMap::new(),legacy:false,
            prepared:Some(super::prepared_source(t,doc))})
    }
    fn legacy_new(doc: &Document, t: &Table) -> Option<Self> {
        let style = t.table_style_handle.and_then(|h| doc.objects.get(&h));
        let common = digest(
            &json!({"engine":"F1-local-layout-v2","horizontal":t.horizontal_direction,"normal":t.normal,
            "columns":t.columns,"style":style,"base":t.base_style,"legacy":t.legacy_style_override,
            "borders":[serde_json::to_value(&t.legacy_border_colors).ok()?,serde_json::to_value(&t.legacy_border_line_weights).ok()?,serde_json::to_value(&t.legacy_border_visibility).ok()?],
            "merges":t.merged_ranges,"break_options":t.break_options,"break_flow":t.break_flow_direction,
            "break_spacing":t.break_spacing,"breaks":t.break_data,"break_ranges":t.break_ranges}),
        )?;
        Some(Self {
            common,
            fonts: BTreeMap::new(),
            legacy: true,
            prepared: None,
        })
    }
    fn glyphs(&mut self, font: &str, text: &str) -> Option<String> {
        self.fonts.entry((font.into(),text.into())).or_insert_with(||{
            let face=crate::text::font_face::Face::resolve(font);let chars:BTreeSet<_>=text.chars().collect();
            digest(&json!({"font":font,"letter":face.letter_spacing(),"word":face.word_spacing(),"descent":face.descent_ratio(),"line":face.line_spacing(),
                "glyphs":chars.into_iter().map(|ch|{let g=face.glyph(ch);json!({"char":ch,"after":face.spacing_after(ch),"glyph":g.as_ref().map(|g|json!({"advance":g.advance,"strokes":g.strokes,"fill":g.fill_tris}))})}).collect::<Vec<_>>()}))
        }).clone()
    }
    fn cell(&mut self, doc: &Document, t: &Table, row: usize, col: usize) -> Option<String> {
        self.cell_image(doc, t, row, col, true)
    }
    fn cell_image(&mut self, doc: &Document, t: &Table, row: usize, col: usize, effects: bool) -> Option<String> {
        if self.legacy {return self.legacy_cell_image(doc,t,row,col,effects);}
        let cell=t.cell(row,col)?;
        let projected=super::effective::row_style(t,doc,row,col);
        let role=projected.as_ref();
        let mut resources = Vec::new();
        for content in &cell.contents {
            let ts = super::super::cell_text_style_or_standard(
                doc,
                t,
                &t.rows[row],
                col,
                cell,
                Some(content),
                role,
                false,
            )
            .and_then(|h| doc.text_styles.iter().find(|s| s.handle == h));
            // Native generation resolves the style identity/name, while font,
            // width factor, oblique and glyphs are read live by the renderer.
            // Keep the former in the recipe, and the latter in the effect proof.
            if !effects {
                resources.push(json!({"style":ts.map(|s| (s.handle, &s.name))}));
                continue;
            }
            let resolved = crate::entities::text_support::resolve_text_style(
                ts.map_or("Standard", |s| s.name.as_str()),
                doc,
            );
            resources.push(json!({"font":resolved.font_name,"glyphs":self.glyphs(&resolved.font_name,content.value.display())?,
                "width":resolved.width_factor,"oblique":resolved.oblique_angle,"backward":resolved.is_backward,
                "upside_down":resolved.is_upside_down,"vertical":resolved.is_vertical}));
        }
        let mut logical=serde_json::to_value(self.prepared.as_ref()?.cell(row,col)?).ok()?;
        let obj = logical.as_object_mut()?;
        // These fields are export caches, not authoring. Their selected anchor
        // is captured separately below through the guarded resolver. Once an
        // anchor is registered it is the selected derived placement, bound to
        // the logical layout and to the payload checksum, not to Save's caches.
        for key in [
            "geometry",
            "geometries",
            "geometry_handle",
            "geometry_data_flag",
            "geometry_width_with_gap",
            "geometry_height_with_gap",
            "geometry_flags",
            "geometry_scale",
        ] {
            obj.remove(key);
        }
        for content in obj.get_mut("contents")?.as_array_mut()? {
            content.as_object_mut()?.remove("geometry");
        }
        // IDs are references. The selected format/grid/margins are resolved
        // below instead of hashing the codec's role-ID spelling.
        obj.remove("style_id");
        digest(&json!({"context":self.common,"row_height":t.rows[row].height,"cell":logical,
            "resolved":super::effective::row_image(t,doc,row,col),"resources":resources}))
    }
    fn legacy_cell_image(&mut self, doc: &Document, t: &Table, row: usize, col: usize, effects: bool) -> Option<String> {
        let cell = t.cell(row, col)?;
        let style = t
            .table_style_handle
            .and_then(|h| match doc.objects.get(&h) {
                Some(ObjectType::TableStyle(s)) => Some(&**s),
                _ => None,
            });
        let title = super::super::resolved_title_suppressed(t, style);
        let header = super::super::resolved_header_suppressed(t, style);
        let role_id = super::super::row_role_kind(t, title, header, row);
        let named = style.and_then(|s| {
            let kind = match role_id {
                0 => document::objects::TITLE_CELL_STYLE,
                1 => document::objects::HEADER_CELL_STYLE,
                _ => document::objects::DATA_CELL_STYLE,
            };
            (t.rows[row].style_id != 0)
                .then(|| s.cell_style_by_id(t.rows[row].style_id))
                .flatten()
                .or_else(|| s.cell_style(kind))
        });
        let projected = named.map(|s| s.cell_style.to_row_style());
        let role = projected.as_ref().or_else(|| {
            style.map(|s| match role_id {
                0 => &s.title_row_style,
                1 => &s.header_row_style,
                _ => &s.data_row_style,
            })
        });
        let mut resources = Vec::new();
        for content in &cell.contents {
            let ts = super::super::cell_text_style_or_standard(
                doc,
                t,
                &t.rows[row],
                col,
                cell,
                Some(content),
                role,
                false,
            )
            .and_then(|h| doc.text_styles.iter().find(|s| s.handle == h));
            // Native generation resolves the style identity/name, while font,
            // width factor, oblique and glyphs are read live by the renderer.
            // Keep the former in the recipe, and the latter in the effect proof.
            if !effects {
                resources.push(json!({"style":ts.map(|s| (s.handle, &s.name))}));
                continue;
            }
            let resolved = crate::entities::text_support::resolve_text_style(
                ts.map_or("Standard", |s| s.name.as_str()),
                doc,
            );
            resources.push(json!({"font":resolved.font_name,"glyphs":self.glyphs(&resolved.font_name,content.value.display())?,
                "width":resolved.width_factor,"oblique":resolved.oblique_angle,"backward":resolved.is_backward,
                "upside_down":resolved.is_upside_down,"vertical":resolved.is_vertical}));
        }
        let mut logical = serde_json::to_value(cell).ok()?;
        let obj = logical.as_object_mut()?;
        // These fields are export caches, not authoring. Their selected anchor
        // is captured separately below through the guarded resolver. Once an
        // anchor is registered it is the selected derived placement, bound to
        // the logical layout and to the payload checksum, not to Save's caches.
        for key in [
            "geometry",
            "geometries",
            "geometry_handle",
            "geometry_data_flag",
            "geometry_width_with_gap",
            "geometry_height_with_gap",
            "geometry_flags",
            "geometry_scale",
        ] {
            obj.remove(key);
        }
        for content in obj.get_mut("contents")?.as_array_mut()? {
            content.as_object_mut()?.remove("geometry");
        }
        digest(
            &json!({"context":self.common,"row_height":t.rows[row].height,"row_style":t.rows[row].style,
            "row_id":t.rows[row].style_id,"role":role_id,"title":title,"header":header,"cell":logical,"resources":resources}),
        )
    }
}

fn center_valid(t: &Table, row: usize, col: usize, p: Vector3) -> bool {
    let Some(r) = t.rows.get(row) else {
        return false;
    };
    let Some(c) = t.columns.get(col) else {
        return false;
    };
    p.x.is_finite()
        && p.y.is_finite()
        && p.z.is_finite()
        && p.z == 0.0
        && p.x >= 0.0
        && p.x <= c.width
        && p.y <= 0.0
        && p.y >= -r.height
}
fn preservable(doc: &Document, t: &Table, row: usize, col: usize) -> bool {
    let Some(cell) = t.cell(row, col) else {
        return false;
    };
    let Some(content) = cell.contents.first() else {
        return false;
    };
    let style = t
        .table_style_handle
        .and_then(|h| match doc.objects.get(&h) {
            Some(ObjectType::TableStyle(s)) => Some(&**s),
            _ => None,
        });
    t.horizontal_direction == Vector3::new(1.0, 0.0, 0.0)
        && t.normal == Vector3::UNIT_Z
        && t.merged_ranges.is_empty()
        && t.break_options.is_empty()
        && t.break_data.is_empty()
        && t.break_ranges.is_empty()
        && !super::super::resolved_flow_up(t, style)
        && t.rows[row].cells.len() == t.columns.len()
        && t.rows[row].height.is_finite()
        && t.rows[row].height > 0.0
        && t.columns[col].width.is_finite()
        && t.columns[col].width > 0.0
        && cell.cell_type == CellType::Text
        && (0..=1).contains(&cell.merge_width)
        && (0..=1).contains(&cell.merge_height)
        && cell.rotation == 0.0
        && cell.contents.len() == 1
        && cell.data_link_handle.is_none()
        && !cell.has_linked_data
        && cell.value_handle.is_none()
        && content.block_handle.is_none()
        && content.field_handle.is_none()
        && content.rotation == 0.0
        && content.value.display().len() <= 8192
        && !content.value.display().contains(['\\', '{', '}'])
        && !super::super::style_for_property(
            t,
            &t.rows[row],
            col,
            cell,
            document::entities::CellStylePropertyFlags::ROTATION,
        )
        .is_some_and(|s| s.rotation != 0.0)
}
fn matching(ctx: &mut Context, doc: &Document, t: &Table, a: &Anchor) -> Option<Vector3> {
    (center_valid(t, a.row, a.col, a.center)
        && preservable(doc, t, a.row, a.col)
        && ctx.cell(doc, t, a.row, a.col).as_deref() == Some(a.inputs.as_str()))
    .then_some(a.center)
}
fn placements(
    ctx: &mut Context,
    doc: &Document,
    t: &Table,
    p: &Payload,
) -> BTreeMap<(usize, usize), Vector3> {
    if p.schema_version==LEGACY_VERSION && !ctx.legacy {
        return Context::legacy_new(doc,t).map(|mut legacy|placements(&mut legacy,doc,t,p)).unwrap_or_default();
    }
    p.anchors
        .iter()
        .filter_map(|a| matching(ctx, doc, t, a).map(|center| ((a.row, a.col), center)))
        .collect()
}
pub fn resolved_table_placements(doc: &Document, t: &Table) -> BTreeMap<(usize, usize), Vector3> {
    let Some((_, p)) = record(doc, t.common.handle).ok().flatten() else {
        return BTreeMap::new();
    };
    let Some(mut ctx) = Context::new(doc, t) else {
        return BTreeMap::new();
    };
    placements(&mut ctx, doc, t, &p)
}
pub fn preserved_cell_anchor(
    doc: &Document,
    t: &Table,
    row: usize,
    col: usize,
    content: usize,
) -> Option<Vector3> {
    if content != 0 {
        return None;
    }
    resolved_table_placements(doc, t).get(&(row, col)).copied()
}

fn common_image(doc: &Document, e: &EntityType, source: Handle, resources: bool, canonical: bool) -> Option<Value> {
    let c = e.common();
    // The generated block owns its members. Unknown attached author data is
    // outside this proof and cannot be silently replaced on the next update.
    if !c.reactors.is_empty()
        || c.xdictionary_handle.is_some()
        || c.graphic_data.is_some()
        || c.entity_mode.is_some_and(|m| m != 0)
    {
        return None;
    }
    match e {
        EntityType::MText(t) => {
            let records = c.extended_data.records();
            if !doc.app_ids.contains(super::GENERATED_TEXT_APP)
                || records.len() != 1
                || records[0].application_name != super::GENERATED_TEXT_APP
                || !matches!(records[0].values.as_slice(),[X::Handle(h)] if *h==source)
                || !super::is_generated_picture_text(t, doc)
            {
                return None;
            }
        }
        EntityType::Line(_) | EntityType::Solid(_) => {
            if !c.extended_data.records().is_empty() {
                return None;
            }
        }
        _ => return None,
    }
    let layer = doc.layers.get(&c.layer)?;
    if c.layer_handle.is_some_and(|h| h != layer.handle) {
        return None;
    }
    let line_name = if c.linetype.is_empty() {
        "ByLayer"
    } else {
        c.linetype.as_str()
    };
    let line = doc.line_types.get(line_name);
    if c.linetype_handle
        .is_some_and(|h| line.is_none_or(|line| line.handle != h))
    {
        return None;
    }
    let mut image = serde_json::to_value(c).ok()?;
    let map = image.as_object_mut()?;
    // References None/Some are represented by the same resolved table record;
    // entity_mode None/owned0 is represented by verified owner/membership.
    for key in [
        "raw_record",
        "extended_data",
        "layer_handle",
        "linetype_handle",
        "entity_mode",
    ] {
        map.remove(key);
    }
    map.insert(
        "layer_resource".into(),
        if resources {
            if canonical {super::effective::layer_image(doc,layer)?} else {serde_json::to_value(layer).ok()?}
        } else {
            json!([layer.handle, &layer.name])
        },
    );
    map.insert(
        "line_resource".into(),
        if resources {
            serde_json::to_value(line).ok()?
        } else {
            json!(line.map(|l| (&l.handle, &l.name)))
        },
    );
    map.insert("linetype".into(), json!(line_name));
    Some(image)
}
fn member_shape(doc: &Document, e: &EntityType, source: Handle) -> Option<String> {
    let common = common_image(doc, e, source, false, false)?;
    let mut value = match e {
        EntityType::Line(l) => serde_json::to_value(l).ok()?,
        EntityType::Solid(s) => serde_json::to_value(s).ok()?,
        EntityType::MText(t) => {
            let mut v = serde_json::to_value(t).ok()?;
            let obj = v.as_object_mut()?;
            obj.insert(
                "dwg_x_direction".into(),
                json!(crate::entities::annotative::mtext_context_for(t).x_axis_dir),
            );
            obj.insert(
                "rectangle_height".into(),
                json!(t.rectangle_height.unwrap_or(0.0)),
            );
            obj.remove("extents_width");
            obj.remove("extents_height");
            if t.column_data.column_type == 0 {
                obj.insert(
                    "column_data".into(),
                    serde_json::to_value(document::entities::mtext::MTextColumnData::new()).ok()?,
                );
            }
            if t.background_fill_flags == 0 {
                obj.remove("background_scale");
                obj.remove("background_color");
                obj.remove("background_transparency");
            }
            v
        }
        _ => return None,
    };
    value.as_object_mut()?.insert("common".into(), common);
    digest(&value)
}
fn member_image(
    ctx: &mut Context,
    doc: &Document,
    e: &EntityType,
    source: Handle,
) -> Option<String> {
    let common = common_image(doc, e, source, true, !ctx.legacy)?;
    let image = match e {
        EntityType::Line(l) => {
            json!({"kind":"LINE","common":common,"start":l.start,"end":l.end,"normal":l.normal,"thickness":l.thickness})
        }
        EntityType::Solid(s) => {
            json!({"kind":"SOLID","common":common,"a":s.first_corner,"b":s.second_corner,"c":s.third_corner,"d":s.fourth_corner,"normal":s.normal,"thickness":s.thickness,"trace":s.is_trace})
        }
        EntityType::MText(t) => {
            if t.is_annotative {
                return None;
            }
            // This shared Model resolver retains a supplied effective axis and
            // synthesizes the identical axis for None. Never drop orientation.
            let axis = crate::entities::annotative::mtext_context_for(t).x_axis_dir;
            let layout = crate::entities::mtext::layout_of(t, doc, false);
            let mut strokes = Vec::new();
            for s in &layout.strokes {
                let run = match &s.run {
                    Some(r) => Some(
                        json!({"text":r.text,"font":r.font,"height":r.height,"rotation":r.rotation,
                    "width":r.width_factor,"oblique":r.oblique,"tracking":r.tracking,"bold":r.bold,"aci":r.aci,"glyphs":ctx.glyphs(&r.font,&r.text)?}),
                    ),
                    None => None,
                };
                strokes.push(json!({"origin":s.origin,"strokes":s.strokes,"fills":s.fill_tris,"color":s.color,"by_layer":s.by_layer,"run":run,
                    "plane":s.plane.map(|p|json!({"origin":p.origin,"scale_origin":p.scale_origin,"x":p.x_axis,"y":p.y_axis}))}));
            }
            json!({"kind":"MTEXT","common":common,"value":t.value,"position":t.insertion_point,"height":t.height,
                "width":t.rectangle_width,"rectangle_height":t.rectangle_height.unwrap_or(0.0),"axis":axis,"normal":t.normal,
                "style":t.style,"attachment":t.attachment_point,"direction":t.drawing_direction,"spacing":t.line_spacing_factor,"spacing_style":t.line_spacing_style,
                "background_flags":t.background_fill_flags,"background":(t.background_fill_flags!=0).then(||json!({"scale":t.background_scale,"color":t.background_color,"transparency":t.background_transparency})),
                "layout":strokes,"line_widths":layout.line_widths,"line_count":layout.line_count,"line_height":layout.line_height,
                "baseline":layout.line_baselines,"v_offset":layout.v_offset,"bounds":layout.local_bounds})
        }
        _ => return None,
    };
    digest(&image)
}
pub(super) fn picture_record<'a>(doc: &'a Document, t: &Table) -> Option<&'a document::tables::BlockRecord> {
    let named = (!t.block_name.is_empty())
        .then(|| crate::entities::block_ref::block_record_by_name(doc, &t.block_name)).flatten();
    if let Some(handle) = t.block_record_handle {
        // The actual TABLE renderer/reader binds active pictures by handle;
        // DWG may omit the redundant name. Neither a supplied conflicting
        // name nor an absent/ambiguous handle can authenticate another block.
        let mut records = doc.block_records.iter().filter(|b| b.handle == handle);
        let block = records.next()?;
        if records.next().is_some() || (!t.block_name.is_empty() && named.is_none_or(|b| b.handle != handle)) {
            return None;
        }
        Some(block)
    } else {
        named
    }
}
fn block_image(block: &document::tables::BlockRecord) -> Option<String> {
    digest(
        &json!({"handle":block.handle,"begin":block.block_entity_handle,"end":block.block_end_handle,
        "flags":block.flags,"layout":block.layout,"units":block.units,"explodable":block.explodable,"uniform":block.scale_uniformly,
        "xref":block.xref_path,"description":block.description,"preview":block.preview_data,"base":block.base_point}),
    )
}
// The recipe covers every authoring input used by prepared_source/native plan:
// common grid/TableStyle/base/legacy/merge/break/orientation, all local logical
// cell/content fields, row styles/heights and resolved text style identity/name.
// Output caches are projected exactly as in cell(); absolute origin is a frame
// translation. Selected anchors remain explicit generation inputs. No font
// effect is removed from proof_for's independent layout/members fingerprints.
fn recipe_for(ctx: &mut Context, doc: &Document, t: &Table, p: &Payload) -> Option<String> {
    if p.schema_version==LEGACY_VERSION && !ctx.legacy {
        return recipe_for(&mut Context::legacy_new(doc,t)?,doc,t,p);
    }
    let mut hash = Sha256::new();
    hash.update(ctx.common.as_bytes());
    for (row, r) in t.rows.iter().enumerate() {
        for col in 0..r.cells.len() {
            hash.update(ctx.cell_image(doc, t, row, col, false)?.as_bytes());
        }
    }
    hash.update(serde_json::to_vec(&placements(ctx, doc, t, p).into_iter().collect::<Vec<_>>()).ok()?);
    Some(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}
fn proof_for(ctx: &mut Context, doc: &Document, t: &Table, p: &Payload) -> Option<PictureProof> {
    if p.schema_version==LEGACY_VERSION && !ctx.legacy {
        return proof_for(&mut Context::legacy_new(doc,t)?,doc,t,p);
    }
    let block = picture_record(doc, t)?;
    if block.entity_handles.is_empty() {
        return None;
    }
    let mut logical = Sha256::new();
    logical.update(ctx.common.as_bytes());
    for (row, r) in t.rows.iter().enumerate() {
        for col in 0..r.cells.len() {
            logical.update(ctx.cell(doc, t, row, col)?.as_bytes());
        }
    }
    // Registered local anchors are actual layout inputs, not ignored caches.
    logical.update(
        serde_json::to_vec(
            &placements(ctx, doc, t, p)
                .into_iter()
                .map(|((r, c), p)| (r, c, p))
                .collect::<Vec<_>>(),
        )
        .ok()?,
    );
    let mut members = Sha256::new();
    let mut shapes = Sha256::new();
    let mut seen = BTreeSet::new();
    for handle in &block.entity_handles {
        if !seen.insert(*handle) {
            return None;
        }
        let entity = doc.get_entity(*handle)?;
        if entity.common().handle != *handle || entity.common().owner_handle != block.handle {
            return None;
        }
        members.update(handle.value().to_le_bytes());
        members.update(member_image(ctx, doc, entity, t.common.handle)?.as_bytes());
        shapes.update(handle.value().to_le_bytes());
        shapes.update(member_shape(doc, entity, t.common.handle)?.as_bytes());
    }
    let hex = |bytes: &[u8]| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
    Some(PictureProof {
        owner: block.handle,
        count: block.entity_handles.len(),
        layout: hex(&logical.finalize()),
        members: hex(&members.finalize()),
        shape: hex(&shapes.finalize()),
        recipe: recipe_for(ctx, doc, t, p)?,
        block: block_image(block)?,
    })
}
fn members_unchanged(doc: &Document, t: &Table, proof: &PictureProof) -> bool {
    let Some(block) = picture_record(doc, t) else {
        return false;
    };
    if proof.owner != block.handle
        || proof.count != block.entity_handles.len()
        || block_image(block).as_deref() != Some(proof.block.as_str())
    {
        return false;
    }
    let mut seen = BTreeSet::new();
    let mut hash = Sha256::new();
    for h in &block.entity_handles {
        if !seen.insert(*h) {
            return false;
        }
        let Some(e) = doc.get_entity(*h) else {
            return false;
        };
        if e.common().owner_handle != block.handle {
            return false;
        }
        let Some(shape) = member_shape(doc, e, t.common.handle) else {
            return false;
        };
        hash.update(h.value().to_le_bytes());
        hash.update(shape.as_bytes());
    }
    let actual: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    actual == proof.shape
}
#[cfg(test)]
pub(super) fn picture_reusable(doc: &Document, h: Handle) -> bool {
    let mut context = context_for(doc, h);
    picture_reusable_with(doc, h, context.as_mut())
}
pub(super) fn picture_reusable_with(
    doc: &Document,
    h: Handle,
    context: Option<&mut Context>,
) -> bool {
    let Some(ctx) = context else {
        return false;
    };
    let Some(EntityType::Table(t)) = doc.get_entity(h) else {
        return false;
    };
    let Some((_, p)) = record(doc, h).ok().flatten() else {
        return false;
    };
    p.picture
        .as_ref()
        .is_some_and(|proof| proof_for(ctx, doc, t, &p).as_ref() == Some(proof))
}
fn active_picture_with(
    doc: &Document,
    t: &Table,
    ctx: &mut Context,
) -> Result<bool, TablePlacementError> {
    let active = t
        .block_record_handle
        .and_then(|h| doc.block_records.iter().find(|b| b.handle == h))
        .is_some_and(|b| {
            b.entity_handles
                .iter()
                .any(|h| doc.get_entity(*h).is_some())
        });
    if !active {
        return Ok(false);
    }
    if !picture_reusable_with(doc, t.common.handle, Some(ctx)) {
        return Err(error(
            t.common.handle,
            "active picture is external, stale or has an unproved member",
        ));
    }
    Ok(true)
}
#[cfg(test)]
fn active_picture(doc: &Document, t: &Table) -> Result<bool, TablePlacementError> {
    let mut ctx = Context::new(doc, t).ok_or_else(|| error(t.common.handle, "invalid context"))?;
    active_picture_with(doc, t, &mut ctx)
}

fn write_payload(doc: &mut Document, p: Payload) -> Result<(), TablePlacementError> {
    let h = p.source;
    let mut p = p;
    p.checksum = checksum(&p).ok_or_else(|| error(h, "checksum failed"))?;
    let text = serde_json::to_string(&p).map_err(|_| error(h, "serialization failed"))?;
    if text.len() > MAX_BYTES {
        return Err(error(h, "placement payload exceeds limit"));
    }
    let existing = record(doc, h)?.map(|(h, _)| h);
    if existing.is_none()
        && doc
            .next_handle()
            .max(doc.header.handle_seed)
            .checked_add(3)
            .is_none()
    {
        return Err(error(h, "placement handle allocation exhausted"));
    }
    let owner = doc.ensure_subdictionary(NAMESPACE);
    let handle = existing.unwrap_or_else(|| doc.allocate_handle());
    let mut rec = XRecord::named(key(h));
    rec.handle = handle;
    rec.owner = owner;
    rec.add_entry(XRecordEntry::new(340, XRecordValue::Handle(h)));
    let mut chunk = String::new();
    for ch in text.chars() {
        if chunk.len() + ch.len_utf8() > 200 {
            rec.entries
                .push(XRecordEntry::string(1, std::mem::take(&mut chunk)));
        }
        chunk.push(ch);
    }
    if !chunk.is_empty() {
        rec.entries.push(XRecordEntry::string(1, chunk));
    }
    doc.objects.insert(handle, ObjectType::XRecord(rec));
    if let Some(ObjectType::Dictionary(d)) = doc.objects.get_mut(&owner) {
        d.hard_owner = true;
        d.insert(key(h), handle);
    }
    Ok(())
}
fn empty(source: Handle) -> Payload {
    Payload {
        schema_version: VERSION,
        source,
        opt_in: true,
        anchors: Vec::new(),
        picture: None,
        checksum: String::new(),
    }
}
/// Explicit opt-in only in a staged mechanical creation/copy. This is not a
/// role/STATE authority and places no plain-text/grid restriction on the table.
pub fn register_table_placement_target(
    doc: &mut Document,
    h: Handle,
) -> Result<(), TablePlacementError> {
    if !matches!(doc.get_entity(h), Some(EntityType::Table(_))) {
        return Err(error(h, "placement target TABLE is missing"));
    }
    if record(doc, h)?.is_none() {
        write_payload(doc, empty(h))?;
    }
    Ok(())
}
pub fn stage_table_placement(
    doc: &mut Document,
    before: &Table,
    after: &Table,
    origins: &[Option<usize>],
) -> Result<bool, TablePlacementError> {
    let h = before.common.handle;
    if before == after {
        return Ok(false);
    }
    if h != after.common.handle
        || !matches!(doc.get_entity(h),Some(EntityType::Table(t)) if **t==*before)
    {
        return Err(error(h, "invalid before-image identity"));
    }
    let previous = record(doc, h)?.map(|(_, p)| p);
    if let Some(proof) = previous.as_ref().and_then(|p| p.picture.as_ref()) {
        if picture_record(doc, before).is_some() && !members_unchanged(doc, before, proof) {
            return Err(error(
                h,
                "linked picture member was added, removed or authored outside its proof",
            ));
        }
    }
    let mut old_ctx =
        Context::new(doc, before).ok_or_else(|| error(h, "invalid source layout context"))?;
    let baked = active_picture_with(doc, before, &mut old_ctx)?;
    let old_placements = previous
        .as_ref()
        .map(|p| placements(&mut old_ctx, doc, before, p))
        .unwrap_or_default();
    let mut eligible = Vec::new();
    for (row, origin) in origins.iter().enumerate() {
        let Some(old_row) = *origin else {
            continue;
        };
        for col in 0..after.columns.len() {
            let Some(old_ct) = before.cell(old_row, col).and_then(|c| c.contents.first()) else {
                continue;
            };
            let Some(new_ct) = after.cell(row, col).and_then(|c| c.contents.first()) else {
                continue;
            };
            if new_ct.value.display().is_empty() || old_ct.value.display() != new_ct.value.display()
            {
                continue;
            }
            let center = old_placements.get(&(old_row, col)).copied().or_else(|| {
                (!baked)
                    .then(|| {
                        super::super::resolved_content_geometry(
                            doc,
                            before,
                            old_row,
                            col,
                            &before.rows[old_row].cells[col],
                            0,
                        )
                        .map(|g| g.distance_to_center)
                    })
                    .flatten()
            });
            if let Some(center) = center {
                eligible.push((row, old_row, col, center));
            }
        }
    }
    // Cache limitations constrain preservation ONLY when it is applicable.
    // A normal A{B}/large/rotated/merged table with no selected anchor keeps
    // its pre-existing public behavior; unknown records were still rejected.
    if eligible.len() > MAX_CELLS {
        return Err(error(h, "too many eligible preserved anchors"));
    }
    if !eligible.is_empty() {
        if origins.len() != after.rows.len() {
            return Err(error(h, "missing contributor mapping"));
        }
        let mut used = BTreeSet::new();
        if origins
            .iter()
            .flatten()
            .any(|r| *r >= before.rows.len() || !used.insert(*r))
        {
            return Err(error(h, "ambiguous contributor mapping"));
        }
    }
    let mut next_ctx =
        Context::new(doc, after).ok_or_else(|| error(h, "invalid target layout context"))?;
    let mut anchors = Vec::new();
    for (row, old_row, col, center) in eligible {
        if !preservable(doc, before, old_row, col) || !preservable(doc, after, row, col) {
            return Err(error(
                h,
                "eligible placement requires unrotated XY plain single-text cell adapter",
            ));
        }
        if !center_valid(before, old_row, col, center) || !center_valid(after, row, col, center) {
            return Err(error(h, "eligible source anchor outside cell bounds"));
        }
        let old = old_ctx
            .cell(doc, before, old_row, col)
            .ok_or_else(|| error(h, "source fingerprint failed"))?;
        let new = next_ctx
            .cell(doc, after, row, col)
            .ok_or_else(|| error(h, "target fingerprint failed"))?;
        if old != new {
            return Err(error(
                h,
                "unchanged preserved cell layout/resources changed",
            ));
        }
        anchors.push(Anchor {
            row,
            col,
            inputs: new,
            center,
        });
    }
    let mut p = previous.unwrap_or_else(|| empty(h));
    p.schema_version = VERSION;
    p.anchors = anchors;
    p.picture = None;
    // Reserve constant space for the compact complete picture proof. It has
    // aggregate hashes, not a per-member array whose size limits the command.
    if serde_json::to_vec(&p)
        .map_err(|_| error(h, "payload failed"))?
        .len()
        > MAX_BYTES - 2048
    {
        return Err(error(h, "preserved anchor payload exceeds limit"));
    }
    write_payload(doc, p)?;
    Ok(true)
}
pub(super) fn apply_registered(doc: &mut Document, h: Handle, context: Option<&mut Context>) {
    let Some(ctx) = context else {
        return;
    };
    let Some(EntityType::Table(t)) = doc.get_entity(h) else {
        return;
    };
    let table = (**t).clone();
    let Some((_, p)) = record(doc, h).ok().flatten() else {
        return;
    };
    let anchors = placements(ctx, doc, &table, &p);
    if anchors.is_empty() {
        return;
    }
    let Some(block) = doc.block_records.get(&table.block_name) else {
        return;
    };
    let texts: Vec<_> = block
        .entity_handles
        .iter()
        .copied()
        .filter(|h| matches!(doc.get_entity(*h), Some(EntityType::MText(_))))
        .collect();
    let cells: Vec<_> = table
        .rows
        .iter()
        .enumerate()
        .flat_map(|(r, row)| {
            row.cells
                .iter()
                .enumerate()
                .filter(|(_, c)| {
                    c.contents
                        .first()
                        .is_some_and(|ct| !ct.value.display().is_empty())
                })
                .map(move |(c, _)| (r, c))
        })
        .collect();
    if texts.len() != cells.len() {
        return;
    }
    for (text, (row, col)) in texts.into_iter().zip(cells) {
        let Some(center) = anchors.get(&(row, col)) else {
            continue;
        };
        let Some(EntityType::MText(t)) = doc.get_entity(text) else {
            continue;
        };
        if !super::is_generated_picture_text(t, doc)
            || t.value != table.cell_text(row, col).unwrap_or("")
        {
            continue;
        }
        let position = Vector3::new(
            table.columns[..col].iter().map(|c| c.width).sum::<f64>() + center.x,
            -table.rows[..row].iter().map(|r| r.height).sum::<f64>() + center.y,
            center.z,
        );
        if let Some(EntityType::MText(t)) = doc.get_entity_mut(text) {
            t.insertion_point = position;
            t.attachment_point = AttachmentPoint::MiddleCenter;
        }
    }
}

/// Narrow compatibility discriminator. A current or resource-stale owned
/// picture with the same authoring recipe is never a routine writer target.
pub(super) enum CaptureState {
    Unregistered,
    Fresh,
    Unavailable(String),
    Known { same_recipe: bool, current: bool, member_effects_current: bool },
}
pub(super) fn capture_state(
    doc: &Document, h: Handle, context: Option<&mut Context>,
) -> Result<CaptureState, TablePlacementError> {
    let p = match read_record(doc,h)? {
        PlacementRecord::Absent => return Ok(CaptureState::Unregistered),
        PlacementRecord::Known(_,p) => p,
        PlacementRecord::Unsupported { version } => return Ok(CaptureState::Unavailable(
            error(h, &format!("unsupported placement schema {version}, payload retained")).to_string()
        )),
    };
    let Some(proof)=p.picture.as_ref() else {return Ok(CaptureState::Fresh);};
    let Some(EntityType::Table(t))=doc.get_entity(h) else {return Err(error(h,"TABLE is missing"));};
    if !members_unchanged(doc,t,proof) {
        return Err(error(h,"known picture membership, owner, order or member was changed"));
    }
    let Some(ctx)=context else {return Err(error(h,"known picture context is invalid"));};
    let projected=proof_for(ctx,doc,t,&p);
    Ok(CaptureState::Known {
        same_recipe: recipe_for(ctx,doc,t,&p).as_deref()==Some(proof.recipe.as_str()),
        current: projected.as_ref()==Some(proof),
        // This projection depends on the existing members and their resources,
        // independently of TABLE authoring/anchor eligibility. Thus a font
        // change cannot masquerade as new authoring when anchors become stale.
        member_effects_current: projected.as_ref().is_some_and(|p|p.members==proof.members),
    })
}

/// Re-attest effects only when a previous complete proof still owns the exact
/// ordered raw picture and generation recipe. Native key equality alone is not
/// evidence: its comparison omits attributes and sorts/filters members.
/// Unknown/no prior proof, foreign ownership or any raw mutation stays stale.
pub(super) fn renew_unchanged_picture_proof(
    doc: &mut Document, h: Handle, context: Option<&mut Context>,
) -> bool {
    let Some(ctx) = context else { return false; };
    let Some((_, p)) = record(doc, h).ok().flatten() else { return false; };
    let Some(previous) = p.picture.as_ref() else { return false; };
    let Some(EntityType::Table(t)) = doc.get_entity(h) else { return false; };
    if !members_unchanged(doc, t, previous)
        || recipe_for(ctx, doc, t, &p).as_deref() != Some(previous.recipe.as_str()) {
        return false;
    }
    stamp_picture_proof(doc, h, Some(ctx))
}

/// The new proof is only for staged mechanical opt-in records. Generic TABLE
/// generation keeps the pre-existing GENERATED_TEXT_APP behavior unchanged.
/// This write is persistent and must finish inside the generation snapshot.
pub(super) fn stamp_picture_proof(doc: &mut Document, h: Handle, context: Option<&mut Context>) -> bool {
    let Some(ctx) = context else {
        return false;
    };
    let Some((_, mut p)) = record(doc, h).ok().flatten() else {
        return false;
    };
    let Some(EntityType::Table(t)) = doc.get_entity(h) else {
        return false;
    };
    let Some(proof) = proof_for(ctx, doc, t, &p) else {
        return false;
    };
    if p.picture.as_ref() == Some(&proof) {
        return false;
    }
    p.picture = Some(proof);
    // Staging reserved space and validated the known record before publication.
    // Unknown/future data is never interpreted or replaced by this writer.
    match write_payload(doc, p) {
        Ok(()) => true,
        Err(error) => { log::warn!("{error}"); false }
    }
}
pub fn prepare_copied_table(doc: &mut Document, new: Handle) -> Result<(), TablePlacementError> {
    if record(doc, new)?.is_some() {
        return Err(error(
            new,
            "new copied TABLE collides with placement provenance",
        ));
    }
    let Some(EntityType::Table(t)) = doc.get_entity_mut(new) else {
        return Err(error(new, "copied TABLE is missing"));
    };
    t.block_record_handle = None;
    t.block_name.clear();
    register_table_placement_target(doc, new)
}

#[cfg(test)]
fn picture_text_handles(doc: &Document, t: &Table) -> Vec<Handle> {
    picture_record(doc, t)
        .map(|b| {
            b.entity_handles
                .iter()
                .copied()
                .filter(|h| matches!(doc.get_entity(*h), Some(EntityType::MText(_))))
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;

// Test-only observation of the exact values passed to digest. This does not
// change projection, validation, persistence or any digest bytes.
#[cfg(any(test, feature = "test-hooks"))]
std::thread_local! {
    static PROJECTION_INPUTS: std::cell::RefCell<Option<Vec<Value>>> = const { std::cell::RefCell::new(None) };
}

#[cfg(any(test, feature = "test-hooks"))]
pub fn table_placement_diagnostic(doc: &Document, h: Handle) -> Value {
    if PROJECTION_INPUTS.with(|t| t.borrow().is_some()) {
        return json!({"error":"nested diagnostic refused"});
    }
    PROJECTION_INPUTS.with(|t| {t.replace(Some(Vec::new()));});
    let evaluated=std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let Some(EntityType::Table(table))=doc.get_entity(h) else {return json!({"error":"missing TABLE"});};
        let (record_handle,payload)=match record(doc,h) {
            Ok(Some(p))=>p,
            Ok(None)=>return json!({"record":"absent"}),
            Err(e)=>return json!({"record_error":e.to_string()}),
        };
        let Some(mut ctx)=Context::new(doc,table) else {return json!({"error":"invalid context","payload":payload});};
        let member_checks:Vec<_>=picture_record(doc,table).map(|b|b.entity_handles.iter().map(|member|{
            match doc.get_entity(*member) {
                Some(entity)=>json!({"handle":member,"owner":entity.common().owner_handle,
                    "raw":entity,"shape":member_shape(doc,entity,h),"effect":member_image(&mut ctx,doc,entity,h)}),
                None=>json!({"handle":member,"missing":true}),
            }
        }).collect()).unwrap_or_default();
        let integrity=payload.picture.as_ref().map(|p|members_unchanged(doc,table,p));
        let recipe=recipe_for(&mut ctx,doc,table,&payload);
        let calculated=proof_for(&mut ctx,doc,table,&payload);
        json!({"source":h,"record_handle":record_handle,"payload":payload,
            "member_integrity":integrity,"calculated_recipe":recipe,"calculated_proof":calculated,"member_checks":member_checks})
    })).unwrap_or_else(|_|json!({"error":"diagnostic projection unwound; source retained unchanged"}));
    let inputs=PROJECTION_INPUTS.with(|t|t.replace(None)).unwrap_or_default();
    json!({"evaluated":evaluated,"hash_inputs":inputs})
}

pub(super) fn uses_legacy_projection(doc:&Document,h:Handle)->bool {
    matches!(read_record(doc,h),Ok(PlacementRecord::Known(_,p)) if p.schema_version==LEGACY_VERSION)
}
// Includes nested foreign data in otherwise-known scalar structs (Vector3
// derives do not deny extra fields). No value/float spelling comparison.
fn uninterpreted_payload_field(input:&Value,typed:&Value)->bool {
    match (input,typed) {
        (Value::Object(a),Value::Object(b))=>a.iter().any(|(k,v)|b.get(k).is_none_or(|known|uninterpreted_payload_field(v,known))),
        (Value::Array(a),Value::Array(b))=>a.iter().enumerate().any(|(i,v)|b.get(i).is_none_or(|known|uninterpreted_payload_field(v,known))),
        (Value::Object(_)|Value::Array(_),_)=>true,
        _=>false,
    }
}
/// The caller already owns an unpublished candidate/full structural capture.
/// A3 is never interpreted as4: its exact old proof must validate first.
pub(super) fn migrate_projection_in_candidate(doc:&mut Document,h:Handle)->Result<bool,TablePlacementError> {
    let mut p=match read_record(doc,h)? {
        PlacementRecord::Known(_,p)=>p,
        PlacementRecord::Absent|PlacementRecord::Unsupported{..}=>return Ok(false),
    };
    if p.schema_version!=LEGACY_VERSION {return Ok(false);}
    let Some(EntityType::Table(t))=doc.get_entity(h) else {return Err(error(h,"legacy TABLE missing"));};
    let t=(**t).clone();
    let mut legacy=Context::legacy_new(doc,&t).ok_or_else(||error(h,"invalid legacy context"))?;
    if let Some(proof)=p.picture.as_ref() {
        if proof_for(&mut legacy,doc,&t,&p).as_ref()!=Some(proof) {
            return Err(error(h,"legacy projection3 is stale or foreign; exact original baseline required before captured migration"));
        }
    } else if picture_record(doc,&t).is_some_and(|b|!b.entity_handles.is_empty()) {
        return Err(error(h,"unproved legacy picture cannot migrate"));
    }
    let mut current=Context::new(doc,&t).ok_or_else(||error(h,"invalid effective migration context"))?;
    for anchor in &mut p.anchors {
        if matching(&mut legacy,doc,&t,anchor).is_none() {
            return Err(error(h,"legacy anchor is stale; candidate migration cancelled"));
        }
        anchor.inputs=current.cell(doc,&t,anchor.row,anchor.col).ok_or_else(||error(h,"effective migrated anchor unavailable"))?;
    }
    p.schema_version=VERSION;p.picture=None;
    write_payload(doc,p)?;
    Ok(true)
}
