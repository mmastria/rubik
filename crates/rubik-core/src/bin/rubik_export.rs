//! What the methodology PDFs print, taken from the same core as the app: for one method, each stage's list in the
//! app's order (bands, titles), the picture of each case with its final colours, and the algorithm lines already
//! laid out (PRE / moves / POST columns, repetitions, trigger names).
//!   rubik_export data.json            -> the method ids
//!   rubik_export data.json METHOD_ID  -> JSON on stdout
use rubik_core::app::{App, Msg};
use serde_json::json;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let Some(path) = args.get(1) else { eprintln!("uso: rubik_export data.json [METODO]"); std::process::exit(2) };
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| { eprintln!("{path}: {e}"); std::process::exit(1) });
    let mut app = App::new(&text).unwrap_or_else(|e| { eprintln!("data.json: {e}"); std::process::exit(1) });
    let Some(id) = args.get(2) else {
        for m in &app.data.methods { println!("{}", m.id); }
        return;
    };
    let Some(mi) = app.data.methods.iter().position(|m| &m.id == id) else {
        eprintln!("metodologia desconhecida: {id} (use {})", app.data.methods.iter().map(|m| m.id.as_str()).collect::<Vec<_>>().join(", "));
        std::process::exit(1)
    };
    app.update(Msg::Restore { method: Some(id.clone()), tab: None, speed: None, main: Some(false) });   // the PDF has every case
    // the PDF has every case: open every group the list shows closed, then read the list again
    let mut r = app.response_value();
    let bands: Vec<(String, i64)> = r["vm"]["lists"]["panes"].as_array().into_iter().flatten()
        .flat_map(|p| p["items"].as_array().into_iter().flatten())
        .filter_map(|i| Some((i["stage"].as_str()?.to_string(), i["group"].as_i64()?))).collect();
    if !bands.is_empty() {
        for (stage, group) in bands { app.update(Msg::GroupOpen { stage, group, open: true }); }
        r = app.response_value();
    }
    let lists = &r["vm"]["lists"];
    let out = json!({ "id": id, "name": app.data.methods[mi].name, "stages": lists["panes"] });
    println!("{}", serde_json::to_string(&out).unwrap());
}
