// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

pub mod agent;
pub mod application;
pub mod collect;
pub mod invoke;
pub mod script;
pub mod structure;

pub use agent::{
    AgentCreateRequest, AgentUpdateRequest, agent_create, agent_delete, agent_list, agent_update,
};
pub use application::{
    ApplicationCreateRequest, ApplicationUpdateRequest, application_create, application_delete,
    application_list, application_update,
};
pub use invoke::{
    InvokeCreateRequest, InvokeUpdateRequest, invoke_create, invoke_delete, invoke_list,
    invoke_update,
};
pub use script::{
    ScriptCreateRequest, ScriptUpdateRequest, script_create, script_delete, script_list,
    script_update,
};
pub use structure::{
    StructureCreateRequest, StructureUpdateRequest, structure_create, structure_delete,
    structure_list, structure_update,
};
