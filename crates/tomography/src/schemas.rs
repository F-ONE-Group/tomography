//! The JSON Schemas of what Tomography reads and writes, as this version understands them.

/// The map a project keeps as tomography.yaml.
pub const MAP: &str = include_str!("../../../spec/schema/map.schema.json");
/// The facts document `tomography facts` writes and `--facts` reads.
pub const FACTS: &str = include_str!("../../../spec/schema/facts.schema.json");
/// The result document `check --format json` and `export` write, and the board draws.
pub const RESULT: &str = include_str!("../../../spec/schema/result.schema.json");
/// A file of measurements, named under `measurements` in a map.
pub const MEASUREMENTS: &str = include_str!("../../../spec/schema/measurements.schema.json");
