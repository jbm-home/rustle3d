//! What the marketplace asks of a pattern file (`.r3dp`) when a product's
//! page is created (spec 92): what the pattern is, its picture, the
//! garment in 3D and the PDF its buyers will get. WebAssembly, the same
//! file in the maker's browser and on the marketplace's server; it needs
//! no folder, no network and no graphics card.

use std::io::Cursor;

use r3d_commands::WorkspaceError;
use r3d_commands::actions::{PaperSpec, pdf};
use r3d_commands::error::{CommandError, Invalid};
use r3d_commands::pattern_file::{Listed, read};
use r3d_core::Localizable;
use wasm_bindgen::prelude::wasm_bindgen;

/// Why a file or a request is refused.
#[wasm_bindgen]
#[derive(Debug)]
pub struct Refusal {
    code: &'static str,
    message: String,
}

#[wasm_bindgen]
impl Refusal {
    /// The app's error code (`pattern_file.invalid`), to translate.
    #[wasm_bindgen(getter)]
    pub fn code(&self) -> String {
        self.code.to_owned()
    }

    /// In English.
    #[wasm_bindgen(getter)]
    pub fn message(&self) -> String {
        self.message.clone()
    }
}

impl From<WorkspaceError> for Refusal {
    fn from(e: WorkspaceError) -> Self {
        Self {
            code: e.message().code,
            message: e.to_string(),
        }
    }
}

impl From<CommandError> for Refusal {
    fn from(e: CommandError) -> Self {
        WorkspaceError::from(e).into()
    }
}

/// A pattern file, read and checked as the app's import checks it.
#[wasm_bindgen]
#[derive(Debug)]
pub struct PatternFile {
    listed: Listed,
}

#[wasm_bindgen]
impl PatternFile {
    /// The pattern file whose bytes are `bytes`.
    #[wasm_bindgen(constructor)]
    pub fn new(bytes: Vec<u8>) -> Result<PatternFile, Refusal> {
        Ok(Self {
            listed: read(Cursor::new(bytes))?,
        })
    }

    /// The manifest (spec 41), JSON.
    #[wasm_bindgen(getter)]
    pub fn manifest(&self) -> String {
        serde_json::json!(self.listed.manifest).to_string()
    }

    /// The pieces' picture, PNG.
    #[wasm_bindgen(getter)]
    pub fn picture(&self) -> Vec<u8> {
        self.listed.picture.clone()
    }

    /// The garment to turn around, GLB, if the file has it.
    #[wasm_bindgen(getter)]
    pub fn view(&self) -> Option<Vec<u8>> {
        self.listed.view.clone()
    }

    /// The pattern at 1:1, PDF: on `paper` (`a4`, `letter` or `single`),
    /// in `sizes` of its range, one alone or several nested, or as drawn
    /// without them.
    pub fn pdf(&self, paper: &str, sizes: Option<Vec<String>>) -> Result<Vec<u8>, Refusal> {
        let paper: PaperSpec = serde_json::from_value(serde_json::json!(paper))
            .map_err(|_| CommandError::invalid("paper", Invalid::Format))?;
        let (bytes, _) = pdf(&self.listed.project, paper, sizes.as_deref())?;
        Ok(bytes)
    }
}
