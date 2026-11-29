//! rubik-core: every rule of the app (data, cube, pieces, solvers, photo reading, interaction) with no browser dependency.
//! The shell sends messages (JSON) and gets back the view model and the effects to run (TEA: update / view).

pub mod data;
pub mod cube;
pub mod algtext;
pub mod motor;

pub mod grabcut;
pub mod photo;
pub mod pose;
pub mod view;
pub mod app;

pub use app::App;
