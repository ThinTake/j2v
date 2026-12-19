//! Reusable Node Templates & Rhai Plugin System for J2V.
//!
//! Load-time template expansion (custom tags -> primitive nodes with slots,
//! `{{ }}` expressions, Rhai loops via `fragment()`) plus node-scoped
//! frame pre-baking (`={{ }}` / `onFrame` -> per-frame override tables).
//!
//! The parallel Skia render loop never executes scripts: it performs an O(1)
//! lookup into [`j2v_types::BakedNodeFrames`] stored on each dynamic node.

pub mod engine;
pub mod error;
pub mod expander;
pub mod frame_baker;
pub mod hoist;
pub mod loader;
pub mod namespace;
pub mod registry;
pub mod runtime_tls;
pub mod schema;
pub mod slots;
pub mod stdlib;
pub mod validate;

pub use engine::{create_engine, create_engine_with_op_budget, create_frame_engine};
pub use error::{TemplateError, TemplateResult};
pub use expander::{escape_template_braces, ExpandStats, TemplateWarning};
pub use frame_baker::{
    bake_resolved_project, bake_resolved_project_up_to, is_paint_only_anim_attr,
    node_has_dynamic_runtime_css, BakeStats, FrameBakeLayout,
};
pub use loader::{expand_project_value_full, load_project_with_templates, parse_project_with_templates, TemplateLoadStats};
pub use registry::{
    category_counts, category_description, normalize_category, standard_template_search_dirs,
    LoadedTemplate, TemplateDiscoveryInfo, TemplatePropInfo, TemplateRegistry, TemplateSourceKind,
    BUILTIN_TEMPLATES, TEMPLATE_CATEGORIES,
};
pub use schema::{PropSpec, PropType, TemplateDefinition};
pub use validate::check_template_usage;
