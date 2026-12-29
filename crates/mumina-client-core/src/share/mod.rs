//! Screen-share quality: the table of qualities, and the setup that decides which are offered.

pub mod quality;
pub mod setup;

pub use quality::{Quality, Resolution};
pub use setup::{
    LocalShareStatus, QualityChoice, QualityLimit, ReducedBy, ShareSetup, SourceState, TestFailure,
    TestState, ViewerProblem,
};
