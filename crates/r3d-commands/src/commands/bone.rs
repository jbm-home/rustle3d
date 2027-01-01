//! Bones (`docs/specs/82-bustier.md`).

use r3d_core::bone::BONE_END_MM;
use r3d_core::seam::Span;
use r3d_core::{Bone, BoneMaterial, Detail, DetailId, Project, SeamSide, Transaction};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::seam::SeamSideSpec;
use crate::error::{CommandError, Invalid, finite};
use crate::spec::{CommandOutput, CommandSpec, Described};

/// How far a bone stops from its side's ends when not given (mm).
pub const DEFAULT_BONE_END_MM: f64 = 10.0;
/// The shortest bone (mm).
const MIN_BONE_MM: f64 = 10.0;

fn get_bone(p: &Project, id: DetailId) -> Result<Bone, CommandError> {
    match p.details().get(&id) {
        Some(Detail::Bone(b)) => Ok(b.clone()),
        Some(_) => Err(CommandError::invalid("bone", Invalid::OtherKind)),
        None => Err(CommandError::not_found(id)),
    }
}

/// `b` with its values in range and some length.
fn checked(p: &Project, b: Bone) -> Result<Bone, CommandError> {
    finite("end_mm", &[b.end_mm])?;
    if !b.valid() {
        let range = Invalid::Range(BONE_END_MM.0, BONE_END_MM.1);
        return Err(CommandError::invalid("end_mm", range));
    }
    if p.bone_length(&b).unwrap_or_default() < MIN_BONE_MM {
        return Err(CommandError::invalid("side", Invalid::TooShortForBone));
    }
    Ok(b)
}

/// Whether two sides run along the same stretch.
pub(super) fn overlap(p: &Project, a: &SeamSide, b: &SeamSide) -> bool {
    let spans = |s: &SeamSide| p.side_spans(s).unwrap_or_default();
    let on = |a: &Span, b: &Span| a.track == b.track && a.from < b.to && b.from < a.to;
    let b = spans(b);
    spans(a).iter().any(|a| b.iter().any(|b| on(a, b)))
}

/// Whether there is a bone along `side`, or on the other side of a seam
/// it is sewn by.
fn has_bone(p: &Project, side: &SeamSide) -> bool {
    let across = p.seams().values().filter_map(|s| {
        if overlap(p, &s.a, side) {
            Some(&s.b)
        } else if overlap(p, &s.b, side) {
            Some(&s.a)
        } else {
            None
        }
    });
    let taken: Vec<&SeamSide> = std::iter::once(side).chain(across).collect();
    p.bones()
        .any(|(_, b)| taken.iter().any(|s| overlap(p, &b.side, s)))
}

/// Sew a bone along a side.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BoneAdd {
    /// Where it runs, as a seam's side.
    pub side: SeamSideSpec,
    /// `plastic` (supple) or `steel` (firm). Omitted: plastic.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<BoneMaterial>,
    /// How far it stops from each end of the side (0–100 mm). Omitted:
    /// 10.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_mm: Option<f64>,
}

impl Described for BoneAdd {
    const SUMMARY: &'static str = "Sew a bone along a side (given as a seam's: a whole `edge`, consecutive outline `edges` or an internal `line`, maybe only `from_mm`/`to_mm` along it): a narrow strip, `plastic` (supple, the default) or `steel` (firm), that keeps its length and does not fold, in a stitched channel, `end_mm` short of each end (default 10). On an edge sewn to another it is the seam's: one bone, on either piece (`invalid.has_bone` for a second). What holds a strapless bodice up, with a waist that fits. Returns the bone (a detail).";
}

impl CommandSpec for BoneAdd {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let p = tx.project();
        let side = self.side.side("side", p)?;
        if has_bone(p, &side) {
            return Err(CommandError::invalid("side", Invalid::HasBone));
        }
        let bone = checked(
            p,
            Bone {
                side,
                material: self.material.unwrap_or_default(),
                end_mm: self.end_mm.unwrap_or(DEFAULT_BONE_END_MM),
            },
        )?;
        let id = tx.new_detail_id();
        tx.put_detail(id, Detail::Bone(bone));
        Ok(CommandOutput::created(vec![id.into()]))
    }
}

/// Change a bone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BoneSet {
    pub bone: DetailId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<BoneMaterial>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_mm: Option<f64>,
}

impl Described for BoneSet {
    const SUMMARY: &'static str = "Change a bone: its `material` (plastic, steel) or how far it stops from each end of its side (`end_mm`); what is omitted stays.";
}

impl CommandSpec for BoneSet {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        let p = tx.project();
        let b = get_bone(p, self.bone)?;
        let b = checked(
            p,
            Bone {
                material: self.material.unwrap_or(b.material),
                end_mm: self.end_mm.unwrap_or(b.end_mm),
                side: b.side,
            },
        )?;
        tx.put_detail(self.bone, Detail::Bone(b));
        Ok(CommandOutput::default())
    }

    fn merge_key(&self) -> Option<String> {
        Some(format!("bone.set:{}", self.bone))
    }
}

/// Remove a bone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BoneRemove {
    pub bone: DetailId,
}

impl Described for BoneRemove {
    const SUMMARY: &'static str = "Remove a bone.";
}

impl CommandSpec for BoneRemove {
    fn apply(&self, tx: &mut Transaction<'_>) -> Result<CommandOutput, CommandError> {
        get_bone(tx.project(), self.bone)?;
        tx.remove_detail(self.bone);
        Ok(CommandOutput::default())
    }
}
