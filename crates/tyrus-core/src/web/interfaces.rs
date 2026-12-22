use super::*;

pub(super) fn web_field(name: &str, ty: Type) -> Field {
    Field {
        name: name.to_string(),
        ty,
        readonly: true,
        optional: false,
        decorators: Vec::new(),
        span: Span::DUMMY,
    }
}

pub(super) fn web_optional_field(name: &str, ty: Type) -> Field {
    Field {
        name: name.to_string(),
        ty,
        readonly: true,
        optional: true,
        decorators: Vec::new(),
        span: Span::DUMMY,
    }
}

/// Fields for the `WebError` interface: `{ code: string, message: string }`.
pub fn web_error_fields() -> Vec<Field> {
    vec![
        web_field("code", Type::Str),
        web_field("message", Type::Str),
    ]
}

fn event_target() -> Type {
    Type::Named("EventTarget".to_string())
}

fn web_method(name: &str, params: Vec<Type>, ret: Type) -> Field {
    web_field(
        name,
        Type::Function {
            params,
            ret: Box::new(ret),
        },
    )
}

fn event_method(name: &str) -> Field {
    web_method(name, Vec::new(), Type::Void)
}

/// What every event carries: where it was dispatched and where it is handled.
fn event_fields(own: Vec<Field>) -> Vec<Field> {
    let mut fields = vec![
        web_field("target", event_target()),
        web_field("currentTarget", event_target()),
    ];
    fields.extend(own);
    fields.push(event_method("preventDefault"));
    fields.push(event_method("stopPropagation"));
    fields
}

/// Fields for the `EventTarget` interface: an element of the page.
pub fn event_target_fields() -> Vec<Field> {
    let scroll = |name: &str| {
        let mut field = web_field(name, Type::F64);
        field.readonly = false;
        field
    };
    vec![
        web_field("id", Type::Str),
        web_field("value", Type::Str),
        web_optional_field("checked", Type::Bool),
        web_optional_field("name", Type::Str),
        web_optional_field("files", web_files()),
        scroll("scrollTop"),
        scroll("scrollLeft"),
        web_field("scrollHeight", Type::F64),
        web_field("scrollWidth", Type::F64),
        web_field("clientHeight", Type::F64),
        web_field("clientWidth", Type::F64),
        web_method("scrollBy", vec![Type::F64, Type::F64], Type::Void),
        web_method("scrollTo", vec![Type::F64, Type::F64], Type::Void),
        web_method(
            "contains",
            vec![Type::Optional(Box::new(event_target()))],
            Type::Bool,
        ),
        web_method(
            "closest",
            vec![Type::Str],
            Type::Optional(Box::new(event_target())),
        ),
        web_method("setPointerCapture", vec![Type::I32], Type::Void),
        web_method("releasePointerCapture", vec![Type::I32], Type::Void),
        web_method("hasPointerCapture", vec![Type::I32], Type::Bool),
    ]
}

fn web_files() -> Type {
    Type::Array(Box::new(Type::Named("WebFile".to_string())))
}

/// Fields for the `WebFile` interface: a file picked or dropped by the visitor.
pub fn web_file_fields() -> Vec<Field> {
    vec![
        web_field("name", Type::Str),
        web_field("type", Type::Str),
        web_field("size", Type::I64),
        web_field("lastModified", Type::I64),
    ]
}

/// Fields for the `WebDate` interface: a moment in the time zone of the visitor.
pub fn web_date_fields() -> Vec<Field> {
    vec![
        web_field("year", Type::I32),
        web_field("month", Type::I32),
        web_field("day", Type::I32),
        web_field("weekday", Type::I32),
        web_field("hour", Type::I32),
        web_field("minute", Type::I32),
        web_field("second", Type::I32),
        web_field("isoDate", Type::Str),
        web_field("epochMs", Type::F64),
    ]
}

/// Fields for the `FormEvent` interface.
pub fn form_event_fields() -> Vec<Field> {
    event_fields(Vec::new())
}

fn pointer_position() -> Vec<Field> {
    vec![
        web_field("clientX", Type::I32),
        web_field("clientY", Type::I32),
        web_field("button", Type::I32),
        web_optional_field("relatedTarget", event_target()),
    ]
}

/// Fields for the `MouseEvent` interface.
pub fn mouse_event_fields() -> Vec<Field> {
    event_fields(pointer_position())
}

/// Fields for the `PointerEvent` interface: a `MouseEvent` that also says which
/// pointer it came from.
pub fn pointer_event_fields() -> Vec<Field> {
    let mut own = pointer_position();
    own.extend([
        web_field("pointerId", Type::I32),
        web_field("pointerType", Type::Str),
        web_field("isPrimary", Type::Bool),
        web_field("pressure", Type::F64),
    ]);
    event_fields(own)
}

/// Fields for the `KeyboardEvent` interface.
pub fn keyboard_event_fields() -> Vec<Field> {
    event_fields(vec![
        web_field("key", Type::Str),
        web_field("code", Type::Str),
    ])
}

/// Fields for the `DragEvent` interface: a `MouseEvent` with the data dragged.
pub fn drag_event_fields() -> Vec<Field> {
    let mut own = pointer_position();
    own.push(web_field(
        "dataTransfer",
        Type::Named("DataTransfer".to_string()),
    ));
    event_fields(own)
}

/// Fields for the `DataTransfer` interface carried by drag events.
pub fn data_transfer_fields() -> Vec<Field> {
    let mut drop_effect = web_field("dropEffect", Type::Str);
    drop_effect.readonly = false;
    let mut effect_allowed = web_field("effectAllowed", Type::Str);
    effect_allowed.readonly = false;
    vec![
        drop_effect,
        effect_allowed,
        web_field("types", Type::Array(Box::new(Type::Str))),
        web_field("files", web_files()),
        web_method(
            "setDragImage",
            vec![event_target(), Type::I32, Type::I32],
            Type::Void,
        ),
        web_field(
            "getData",
            Type::Function {
                params: vec![Type::Str],
                ret: Box::new(Type::Str),
            },
        ),
        web_field(
            "setData",
            Type::Function {
                params: vec![Type::Str, Type::Str],
                ret: Box::new(Type::Void),
            },
        ),
        web_field(
            "clearData",
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
        ),
    ]
}

/// Fields for the `TouchEvent` interface.
pub fn touch_event_fields() -> Vec<Field> {
    event_fields(vec![web_field("touchesCount", Type::I32)])
}

/// Fields for the `FocusEvent` interface.
pub fn focus_event_fields() -> Vec<Field> {
    event_fields(vec![
        web_field("isFocused", Type::Bool),
        web_optional_field("relatedTarget", event_target()),
    ])
}

/// Fields for the `GeoPosition` interface: `{ latitude: f64, longitude: f64, accuracy: f64 }`.
pub fn geo_position_fields() -> Vec<Field> {
    vec![
        web_field("latitude", Type::F64),
        web_field("longitude", Type::F64),
        web_field("accuracy", Type::F64),
    ]
}

/// Fields for the `BatteryInfo` interface: `{ level: f64, charging: bool, chargingTime: f64 }`.
pub fn battery_info_fields() -> Vec<Field> {
    vec![
        web_field("level", Type::F64),
        web_field("charging", Type::Bool),
        web_field("chargingTime", Type::F64),
    ]
}

/// Fields for the `ScreenInfo` interface: `{ width: i32, height: i32, availWidth: i32, availHeight: i32, colorDepth: i32 }`.
pub fn screen_info_fields() -> Vec<Field> {
    vec![
        web_field("width", Type::I32),
        web_field("height", Type::I32),
        web_field("availWidth", Type::I32),
        web_field("availHeight", Type::I32),
        web_field("colorDepth", Type::I32),
    ]
}

/// Fields for the `NetworkInfo` interface: `{ effectiveType: string, downlink: f64, rtt: i32, saveData: bool }`.
pub fn network_info_fields() -> Vec<Field> {
    vec![
        web_field("effectiveType", Type::Str),
        web_field("downlink", Type::F64),
        web_field("rtt", Type::I32),
        web_field("saveData", Type::Bool),
    ]
}

/// Fields for the `StorageEstimate` interface: `{ quota: f64, usage: f64 }`.
pub fn storage_estimate_fields() -> Vec<Field> {
    vec![web_field("quota", Type::F64), web_field("usage", Type::F64)]
}

/// Fields for the `DomRect` interface: `{ x: f64, y: f64, width: f64, height: f64, top: f64, right: f64, bottom: f64, left: f64 }`.
pub fn dom_rect_fields() -> Vec<Field> {
    vec![
        web_field("x", Type::F64),
        web_field("y", Type::F64),
        web_field("width", Type::F64),
        web_field("height", Type::F64),
        web_field("top", Type::F64),
        web_field("right", Type::F64),
        web_field("bottom", Type::F64),
        web_field("left", Type::F64),
    ]
}

/// Fields for the `VirtualWindow` interface: `{ startIndex: i32, endIndex: i32, offsetY: i32, totalHeight: i32 }`.
pub fn virtual_window_fields() -> Vec<Field> {
    vec![
        web_field("startIndex", Type::I32),
        web_field("endIndex", Type::I32),
        web_field("offsetY", Type::I32),
        web_field("totalHeight", Type::I32),
    ]
}

/// Fields for the `VNode` interface (opaque virtual DOM node).
///
/// `VNode` is intentionally opaque to user code: the fields listed here
/// are internal handles consumed by `mount`, the reconciler and SSR.
/// User code never reads or writes them directly.
pub fn vnode_fields() -> Vec<Field> {
    vec![
        web_field("tag", Type::Str),
        web_optional_field(
            "children",
            Type::Array(Box::new(Type::Named("VNode".to_string()))),
        ),
    ]
}
