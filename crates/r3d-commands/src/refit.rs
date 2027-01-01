//! `garment.refit` (`docs/specs/54-pattern-refit.md`): alter a garment for
//! a body given by its measurements or by a file.

use r3d_core::{Avatar, Body, GarmentId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::actions::{ActionSpec, AvatarImport};
use crate::commands::GarmentFitTo;
use crate::error::{CommandError, Invalid};
use crate::registry::Command;
use crate::session::Session;
use crate::spec::Described;
use crate::workspace::{Workspace, WorkspaceError};

/// Alter a garment for another body.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GarmentRefit {
    pub garment: GarmentId,
    /// The body to alter it for, as in `avatar.set`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<Body>,
    /// Name of the preset `body` comes from, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    /// Instead of `body`: a body in a file of the project folder, as in
    /// `avatar.import`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

impl Described for GarmentRefit {
    const SUMMARY: &'static str = "Alter a garment that fits the project's body for another one, which becomes the project's, keeping the ease of its flat pattern at the chest, waist, hips and upper arm: a dress validated on one body, cut for a client. Give `body` (with `preset`, its name) or `path`, a scan in the project folder. One undo step (`garment.fit_to`). Made for garments drawn by hand or changed after drafting; a template or a parametric pattern left as drafted is better drafted again (`avatar.set`, `garment.redraft`). Patterns imported from a file may need corrections: short tops and bodices with large darts come out less well. Returns `levels`: at each, the ease before, by the grade alone and after (mm; null where the garment no longer goes around), and whether adding ease was `refused`; `differences`: the seams whose sides now differ (mm); `others`: the project's other garments, left as they were. Drape it (`simulate`) and read `fit.report` to check.";
}

/// The body asked for, with the measurements typed for the present one
/// moved by as much as the estimates.
fn target(refit: &GarmentRefit, ws: &Workspace) -> Result<Avatar, WorkspaceError> {
    let project = ws.session().project();
    let now = project
        .avatar()
        .cloned()
        .ok_or_else(|| CommandError::invalid("garment", Invalid::NoBody))?;
    let to = match (&refit.body, &refit.path) {
        (Some(body), None) => Avatar {
            body: *body,
            preset: refit.preset.clone(),
            mesh: None,
            ..now.clone()
        },
        (None, Some(path)) => {
            let import = AvatarImport {
                path: path.clone(),
                scale: None,
                up: None,
                turn_deg: None,
            };
            let mut scratch = Session::new(project.clone());
            scratch.execute(&import.command(ws)?)?;
            let imported = scratch.project().avatar().cloned();
            imported.ok_or_else(|| CommandError::invalid("path", Invalid::NoBody))?
        }
        _ => return Err(CommandError::invalid("body", Invalid::BodyOrFile).into()),
    };
    Ok(Avatar {
        measures: r3d_core::body::regraded(&now.measures, &now.body, &to.body),
        ..to
    })
}

impl ActionSpec for GarmentRefit {
    fn run(&self, ws: &mut Workspace) -> Result<Value, WorkspaceError> {
        let command = Command::GarmentFitTo(GarmentFitTo {
            garment: self.garment,
            avatar: Box::new(target(self, ws)?),
        });
        let out = ws.session_mut().execute(&command)?;
        let garments = ws.session().project().garments().keys();
        let others: Vec<GarmentId> = garments
            .filter(|id| **id != self.garment)
            .copied()
            .collect();
        let mut report = out.report.unwrap_or_default();
        report["others"] = json!(others);
        Ok(report)
    }
}
