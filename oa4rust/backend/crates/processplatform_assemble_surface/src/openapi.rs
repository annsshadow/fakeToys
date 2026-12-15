// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;

#[allow(non_snake_case)]
pub async fn openapi_get() -> Result<Json<ActionResult<Value>>, AppError> {
    let routes = u2_collect_routes(include_str!("routes.rs"));
    let mut path_items = serde_json::Map::new();
    for (path, methods) in routes {
        let mut item = serde_json::Map::new();
        for m in methods {
            item.insert(m, Value::Object(serde_json::Map::new()));
        }
        path_items.insert(path, Value::Object(item));
    }
    Ok(Json(ActionResult::success(serde_json::json!({
        "openapi": "3.0.3",
        "info": {
            "title": "x_processplatform_assemble_surface",
            "version": env!("CARGO_PKG_VERSION"),
        },
        "paths": Value::Object(path_items),
    }))))
}
