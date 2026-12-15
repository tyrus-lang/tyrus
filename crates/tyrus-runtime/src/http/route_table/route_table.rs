use std::collections::{HashMap, HashSet};

pub(crate) const ROUTE_CONFLICT: &str = "ERR_HTTP_ROUTE_CONFLICT";

pub(crate) const DUPLICATE_ROUTE: &str =
    "two routes use the same method and path; remove one of them or give it another path";

pub(crate) const CATCH_ALL_CONFLICT: &str = "a route captures the rest of a path where another route has a path parameter; give one of them another path";

pub(crate) const PARAMETER_NAME_CONFLICT: &str = "two routes name the same path parameter differently; use one parameter name at each position of a path";

/// The routes a router holds, and the first registration it refused.
///
/// The router serving the requests panics when two routes overlap, which in a
/// native program aborts the process before `listen` can report anything. The
/// table refuses such a route up front, and the refusal is kept here because
/// generated code does not inspect the status a route registration returns:
/// `listen` reads it and fails with it.
#[derive(Default)]
pub(crate) struct RouteTable {
    first_error: Option<(&'static str, &'static str)>,
    endpoints: HashSet<(String, String)>,
    shapes: HashMap<String, String>,
    parameter_kinds: HashMap<String, bool>,
}

impl RouteTable {
    pub(crate) fn reserve(&mut self, method: &str, axum_path: &str) -> Result<(), &'static str> {
        let endpoint = (method.to_string(), axum_path.to_string());
        if self.endpoints.contains(&endpoint) {
            return Err(DUPLICATE_ROUTE);
        }
        let shape = route_shape(axum_path);
        if self
            .shapes
            .get(&shape)
            .is_some_and(|existing| existing != axum_path)
        {
            return Err(PARAMETER_NAME_CONFLICT);
        }
        let kinds = parameter_kinds(&shape);
        if kinds.iter().any(|(prefix, catch_all)| {
            self.parameter_kinds
                .get(prefix)
                .is_some_and(|existing| existing != catch_all)
        }) {
            return Err(CATCH_ALL_CONFLICT);
        }
        self.parameter_kinds.extend(kinds);
        self.shapes.insert(shape, axum_path.to_string());
        self.endpoints.insert(endpoint);
        Ok(())
    }

    pub(crate) fn record_error(&mut self, code: &'static str, message: &'static str) {
        self.first_error.get_or_insert((code, message));
    }

    pub(crate) fn first_error(&self) -> Option<(&'static str, &'static str)> {
        self.first_error
    }
}

/// Reduces every parameter of `axum_path` to its kind: two paths with one
/// shape and different parameter names cannot both be routed.
fn route_shape(axum_path: &str) -> String {
    axum_path
        .split('/')
        .map(|segment| {
            match segment
                .strip_prefix('{')
                .and_then(|rest| rest.strip_suffix('}'))
            {
                Some(name) if name.starts_with('*') => "{*}",
                Some(_) => "{}",
                None => segment,
            }
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// Keys each parameter of a route shape by the shape before it, telling
/// whether it is a catch-all: one position cannot hold both kinds.
fn parameter_kinds(shape: &str) -> Vec<(String, bool)> {
    let mut kinds = Vec::new();
    let mut prefix = String::new();
    for segment in shape.split('/') {
        if segment == "{}" || segment == "{*}" {
            kinds.push((prefix.clone(), segment == "{*}"));
        }
        prefix.push_str(segment);
        prefix.push('/');
    }
    kinds
}

#[cfg(test)]
#[path = "../../../tests/unit/http_route_table.rs"]
mod tests;
