use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn status_message() -> String {
    budget_core::status_message().to_string()
}
