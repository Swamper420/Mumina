//! Screen-share quality: the table of qualities, the setup that decides which are offered, and
//! what keeps a running share within its budget.

pub mod adapt;
pub mod device;
pub mod eligible;
pub mod measure;
pub mod pacer;
pub mod quality;
pub(crate) mod results;
pub(crate) mod route;
pub mod setup;
pub mod upload_test;

pub use quality::{Quality, Resolution};
pub use setup::{
    LocalShareStatus, QualityChoice, QualityLimit, ReducedBy, ShareSetup, SourceState, TestFailure,
    TestState, ViewerProblem,
};
