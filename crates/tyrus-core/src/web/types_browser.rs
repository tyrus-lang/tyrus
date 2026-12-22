use super::*;

pub fn get_element_rect_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Named("DomRect".to_string())),
    }
}

/// The `currentDate` function type: `() -> WebDate`.
pub fn current_date_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Named("WebDate".to_string())),
    }
}

/// The `queryElement` function type: `(selector: string) -> EventTarget?`.
pub fn query_element_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Optional(Box::new(Type::Named(
            "EventTarget".to_string(),
        )))),
    }
}

/// The type of `readFileAsText` and `readFileAsDataUrl`:
/// `(file: WebFile) -> Promise<Result<string, WebError>>`.
pub fn read_file_type() -> Type {
    Type::Function {
        params: vec![Type::Named("WebFile".to_string())],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Result {
                success: Box::new(Type::Str),
                error: Box::new(Type::Named("WebError".to_string())),
            }],
        }),
    }
}

/// The `animateElement` function type: `(selector: string, keyframesJson: string, optionsJson?: string) -> () => void`.
pub fn animate_element_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// The `getSpeechVoices` function type: `() -> string[]`.
pub fn get_speech_voices_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Array(Box::new(Type::Str))),
    }
}

/// The `getScreenOrientation` function type: `() -> string`.
pub fn get_screen_orientation_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Str),
    }
}

/// Helper for `(selector: string) -> Promise<Result<bool, WebError>>`.
pub fn str_to_promise_result_bool_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(promise_result_web_error_type(Type::Bool)),
    }
}

/// Helper for `(data: string) -> Promise<Result<string, WebError>>`.
pub fn str_to_promise_result_str_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(promise_result_web_error_type(Type::Str)),
    }
}

/// Helper for `() -> Promise<Result<string, WebError>>`.
pub fn promise_result_str_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(promise_result_web_error_type(Type::Str)),
    }
}

/// The orientation lock function type: `(orientation: string) -> Promise<Result<bool, WebError>>`.
pub fn orientation_lock_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(promise_result_web_error_type(Type::Bool)),
    }
}

/// The `copyToClipboard` function type: `(text: string) -> Promise<Result<bool, WebError>>`.
pub fn copy_to_clipboard_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Result {
                success: Box::new(Type::Bool),
                error: Box::new(Type::Named("WebError".to_string())),
            }],
        }),
    }
}

/// The `copyElementText` function type: `(selector: string) -> Promise<Result<bool, WebError>>`.
pub fn copy_element_text_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Result {
                success: Box::new(Type::Bool),
                error: Box::new(Type::Named("WebError".to_string())),
            }],
        }),
    }
}

/// The `unlockScreenOrientation` function type: `() -> void`.
pub fn unlock_screen_orientation_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Void),
    }
}

/// The `readFromClipboard` function type: `() -> Promise<Result<string, WebError>>`.
pub fn read_from_clipboard_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Result {
                success: Box::new(Type::Str),
                error: Box::new(Type::Named("WebError".to_string())),
            }],
        }),
    }
}

/// The `transition` function type: `() -> [() => bool, (fn: () => unknown) => Promise<void>]`.
pub fn transition_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Tuple(vec![
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Bool),
            },
            Type::Function {
                params: vec![Type::Function {
                    params: Vec::new(),
                    ret: Box::new(Type::Unknown),
                }],
                ret: Box::new(Type::Apply {
                    name: "Promise".to_string(),
                    args: vec![Type::Void],
                }),
            },
        ])),
    }
}

/// The `startTransition` function type: `(fn: () => unknown) => Promise<void>`.
pub fn start_transition_type() -> Type {
    Type::Function {
        params: vec![Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Unknown),
        }],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Void],
        }),
    }
}

/// The `renderToString` function type: `(vnode: VNode) -> string`.
pub fn render_to_string_type() -> Type {
    Type::Function {
        params: vec![Type::Named("VNode".to_string())],
        ret: Box::new(Type::Str),
    }
}

/// The `watch` function type: `<T>(accessor: () => T, callback: (current: T, prev: T) => void) -> () => void`.
pub fn watch_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Generic("T".to_string())),
            },
            Type::Function {
                params: vec![
                    Type::Generic("T".to_string()),
                    Type::Generic("T".to_string()),
                ],
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// The `createPrevious` function type: `<T>(accessor: () => T) -> () => T?`.
pub fn create_previous_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Generic("T".to_string())),
        }],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Optional(Box::new(Type::Generic("T".to_string())))),
        }),
    }
}

/// Helper for `(s1: string, s2: string) -> void`.
pub fn two_str_to_void_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// Helper for `(s1: string, s2: string) -> bool`.
pub fn two_str_to_bool_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(Type::Bool),
    }
}

/// Helper for `(s: string) -> string`.
pub fn str_to_str_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Str),
    }
}

/// Helper for `(s1: string, s2: string) -> string?`.
pub fn two_str_to_opt_str_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(Type::Optional(Box::new(Type::Str))),
    }
}

/// Helper for `(s1: string, s2: string, s3: string) -> void`.
pub fn three_str_to_void_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str, Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// Helper for `(s1: string, s2: string) -> string`.
pub fn two_str_to_str_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(Type::Str),
    }
}

/// The `playTone` function type: `(freq: f64, durationMs: f64, typeName?: string) -> void`.
pub fn play_tone_type() -> Type {
    Type::Function {
        params: vec![Type::F64, Type::F64, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Void),
    }
}

/// The `performanceMeasure` function type: `(measureName: string, startMark?: string, endMark?: string) -> f64`.
pub fn perf_measure_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Optional(Box::new(Type::Str)),
            Type::Optional(Box::new(Type::Str)),
        ],
        ret: Box::new(Type::F64),
    }
}

/// Helper for `(name?: string) -> void`.
pub fn opt_str_to_void_type() -> Type {
    Type::Function {
        params: vec![Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Void),
    }
}

/// The `calculateVirtualWindow` function type:
/// `(totalItems: i32, itemHeight: i32, viewportHeight: i32, scrollTop: i32, overscan?: i32) -> VirtualWindow`.
pub fn calculate_virtual_window_type() -> Type {
    Type::Function {
        params: vec![
            Type::I32,
            Type::I32,
            Type::I32,
            Type::I32,
            Type::Optional(Box::new(Type::I32)),
        ],
        ret: Box::new(Type::Named("VirtualWindow".to_string())),
    }
}

/// Helper for `(first: string, second: string) -> Promise<Result<string, WebError>>`.
pub fn two_str_to_promise_result_str_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(promise_result_web_error_type(Type::Str)),
    }
}

/// Helper for `(n: i32) -> string`.
pub fn i32_to_str_type() -> Type {
    Type::Function {
        params: vec![Type::I32],
        ret: Box::new(Type::Str),
    }
}

/// Helper for `(val: f64, opt1?: string, opt2?: string) -> string`.
pub fn f64_two_opt_str_to_str_type() -> Type {
    Type::Function {
        params: vec![
            Type::F64,
            Type::Optional(Box::new(Type::Str)),
            Type::Optional(Box::new(Type::Str)),
        ],
        ret: Box::new(Type::Str),
    }
}

/// Helper for `(val: f64, unit: string, locale?: string) -> string`.
pub fn f64_str_opt_str_to_str_type() -> Type {
    Type::Function {
        params: vec![Type::F64, Type::Str, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Str),
    }
}

/// Helper for `() -> Promise<string[]>`.
pub fn promise_str_array_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Array(Box::new(Type::Str))],
        }),
    }
}

/// Helper for `() -> Promise<i32>`.
pub fn promise_i32_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::I32],
        }),
    }
}

/// Helper for `(data: string, format?: string) -> Promise<string>`.
pub fn str_opt_str_to_promise_str_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Str],
        }),
    }
}

/// Helper for `(data: string, format?: string) -> Promise<Result<string, WebError>>`.
pub fn str_opt_str_to_promise_result_str_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(promise_result_web_error_type(Type::Str)),
    }
}

/// Helper for `(selector: string, behavior?: string) -> void`.
pub fn str_opt_str_to_void_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Void),
    }
}

/// Helper for `(ms: i32) -> Promise<void>`.
pub fn i32_to_promise_void_type() -> Type {
    Type::Function {
        params: vec![Type::I32],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Void],
        }),
    }
}

/// Helper for `(url: string) -> Promise<Result<void, WebError>>`.
pub fn str_to_promise_result_void_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(promise_result_web_error_type(Type::Void)),
    }
}

/// Helper for `(selector: string, handler: () => void) -> () => void`.
pub fn on_click_outside_type() -> Type {
    on_shortcut_type()
}

/// Helper for `(selector: string, onEnter: () => void, onLeave: () => void) -> () => void`.
pub fn on_hover_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(selector: string, onLoadMore: () => void, distance?: i32) -> () => void`.
pub fn infinite_scroll_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
            Type::Optional(Box::new(Type::I32)),
        ],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(val: string) -> bool`.
pub fn str_to_bool_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Bool),
    }
}

/// Helper for `(val: string, maxLen: i32, suffix?: string) -> string`.
pub fn truncate_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::I32, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Str),
    }
}

/// Helper for `(r: i32, g: i32, b: i32) -> string`.
pub fn three_i32_to_str_type() -> Type {
    Type::Function {
        params: vec![Type::I32, Type::I32, Type::I32],
        ret: Box::new(Type::Str),
    }
}

/// Helper for `(val: string, percent: i32) -> string`.
pub fn str_i32_to_str_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::I32],
        ret: Box::new(Type::Str),
    }
}

/// Helper for `(content: string, filename: string, mimeType?: string) -> void`.
pub fn download_blob_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Void),
    }
}

/// Helper for `(selector: string, x: i32, y: i32, behavior?: string) -> void`.
pub fn set_element_scroll_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::I32,
            Type::I32,
            Type::Optional(Box::new(Type::Str)),
        ],
        ret: Box::new(Type::Void),
    }
}

/// Helper for `(initial: f64, stiffness?: f64, damping?: f64) -> [f64, (target: f64) -> void]`.
pub fn spring_type() -> Type {
    Type::Function {
        params: vec![
            Type::F64,
            Type::Optional(Box::new(Type::F64)),
            Type::Optional(Box::new(Type::F64)),
        ],
        ret: Box::new(Type::Tuple(vec![
            Type::F64,
            Type::Function {
                params: vec![Type::F64],
                ret: Box::new(Type::Void),
            },
        ])),
    }
}

/// Helper for `(initial: f64, durationMs?: f64, easing?: string) -> [f64, (target: f64) -> void]`.
pub fn tween_type() -> Type {
    Type::Function {
        params: vec![
            Type::F64,
            Type::Optional(Box::new(Type::F64)),
            Type::Optional(Box::new(Type::Str)),
        ],
        ret: Box::new(Type::Tuple(vec![
            Type::F64,
            Type::Function {
                params: vec![Type::F64],
                ret: Box::new(Type::Void),
            },
        ])),
    }
}

/// Helper for `(selector: string, onDrag: (x: f64, y: f64) -> void) -> () -> void`.
pub fn draggable_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Function {
                params: vec![Type::F64, Type::F64],
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(selector: string, threshold: f64, onSwipe: (direction: string) -> void) -> () -> void`.
pub fn swipe_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::F64,
            Type::Function {
                params: vec![Type::Str],
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(selector: string) -> () -> void`.
pub fn focus_trap_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(refSelector: string, floatSelector: string, placement?: string) -> void`.
pub fn floating_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Void),
    }
}

/// Helper for `(fftSize?: i32) -> string`.
pub fn audio_frequency_type() -> Type {
    Type::Function {
        params: vec![Type::Optional(Box::new(Type::I32))],
        ret: Box::new(Type::Str),
    }
}

/// Helper for `(selector: string, onScale: (scale: f64) -> void) -> () -> void`.
pub fn pinch_zoom_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Function {
                params: vec![Type::F64],
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(combo: string, handler: () -> void) -> () -> void`.
pub fn hotkeys_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(onFps: (fps: i32) -> void) -> () -> void`.
pub fn fps_type() -> Type {
    Type::Function {
        params: vec![Type::Function {
            params: vec![Type::I32],
            ret: Box::new(Type::Void),
        }],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(timeoutMs: i32, onIdle: () => void, onActive?: () => void) -> () => void`.
pub fn idle_timer_type() -> Type {
    Type::Function {
        params: vec![
            Type::I32,
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
            Type::Optional(Box::new(Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            })),
        ],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(selector: string, delayMs: i32, onLongPress: () => void) -> () => void`.
pub fn long_press_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::I32,
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(onLeave: () => void) -> () => void`.
pub fn page_leave_type() -> Type {
    Type::Function {
        params: vec![Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(freq: f64, durationMs: f64, waveType?: string) -> void`.
pub fn sound_type() -> Type {
    Type::Function {
        params: vec![Type::F64, Type::F64, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Void),
    }
}

/// Helper for `createSignalHistory<T>(initial: T, capacity?: i32) -> [T, (T) -> void, () -> void, () -> void, () -> bool, () -> bool]`.
pub fn signal_history_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![
            Type::Generic("T".to_string()),
            Type::Optional(Box::new(Type::I32)),
        ],
        ret: Box::new(Type::Tuple(vec![
            Type::Generic("T".to_string()),
            Type::Function {
                params: vec![Type::Generic("T".to_string())],
                ret: Box::new(Type::Void),
            },
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Bool),
            },
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Bool),
            },
        ])),
    }
}

/// Helper for `(selector: string, maxAngle?: f64) -> () => void`.
pub fn tilt_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Optional(Box::new(Type::F64))],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(selector: string, color?: string) -> () => void`.
pub fn ripple_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(freq: f64, waveType?: string) -> (newFreq: f64) => void`.
pub fn audio_oscillator_type() -> Type {
    Type::Function {
        params: vec![Type::F64, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Function {
            params: vec![Type::F64],
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(selector: string, url: string, delayMs?: i32) -> () => void`.
pub fn prefetch_hover_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str, Type::Optional(Box::new(Type::I32))],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(componentName: string, onSample: (metricJson: string) => void) -> () => void`.
pub fn interaction_telemetry_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Function {
                params: vec![Type::Str],
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(canvasSelector: string, mimeType?: string) -> (action: string) => Promise<Result<string, WebError>>`.
pub fn canvas_recorder_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(promise_result_web_error_type(Type::Str)),
        }),
    }
}

/// Helper for `(baseIntervalMs: i32, onTick: () => void) -> () => void`.
pub fn adaptive_rate_type() -> Type {
    Type::Function {
        params: vec![
            Type::I32,
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(key: string, initialJson: string, onSync: (data: string) => void) -> (data: string) => void`.
pub fn synced_store_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Str,
            Type::Function {
                params: vec![Type::Str],
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(onProgress: (percent: f64) => void, selector?: string) -> () => void`.
pub fn scroll_progress_type() -> Type {
    Type::Function {
        params: vec![
            Type::Function {
                params: vec![Type::F64],
                ret: Box::new(Type::Void),
            },
            Type::Optional(Box::new(Type::Str)),
        ],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(configJson: string) -> (event: string) => string`.
pub fn create_machine_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Str),
        }),
    }
}

/// Helper for `(initialValuesJson: string) -> (action: string, payload?: string) => string`.
pub fn create_form_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Function {
            params: vec![Type::Str, Type::Optional(Box::new(Type::Str))],
            ret: Box::new(Type::Str),
        }),
    }
}

/// Helper for `(ruleName: string, param?: string) -> (val: string) => string`.
pub fn create_field_validator_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Str),
        }),
    }
}

/// Helper for `(containerSelector: string, onReorder: (from: i32, to: i32) => void) -> () => void`.
pub fn create_sortable_list_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Function {
                params: vec![Type::I32, Type::I32],
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(selector: string, keyframesJson: string, optionsJson?: string) -> (cmd: string) => void`.
pub fn create_keyframe_animation_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(containerSelector: string, optionsJson?: string) -> () => void`.
pub fn create_pan_zoom_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(configJson: string, onIceCandidate: (c: string) => void, onTrack: (t: string) => void) -> (action: string, payload?: string) => Promise<Result<string, WebError>>`.
pub fn create_peer_connection_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Function {
                params: vec![Type::Str],
                ret: Box::new(Type::Void),
            },
            Type::Function {
                params: vec![Type::Str],
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: vec![Type::Str, Type::Optional(Box::new(Type::Str))],
            ret: Box::new(promise_result_web_error_type(Type::Str)),
        }),
    }
}

/// Helper for `() -> f64`.
pub fn browser_f64_getter_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::F64),
    }
}

/// Helper for `(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64`.
pub fn calculate_geo_distance_type() -> Type {
    Type::Function {
        params: vec![Type::F64, Type::F64, Type::F64, Type::F64],
        ret: Box::new(Type::F64),
    }
}

/// Helper for `(selector: string, onFiles: (manifestJson: string) => void) -> () => void`.
pub fn create_file_drop_zone_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Function {
                params: vec![Type::Str],
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(blobData: string, mimeType: string) -> Promise<Result<bool, WebError>>`.
pub fn clipboard_write_blob_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Result {
                success: Box::new(Type::Bool),
                error: Box::new(Type::Named("WebError".to_string())),
            }],
        }),
    }
}

/// Helper for `(videoSelector: string) -> string`.
pub fn take_photo_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Str),
    }
}

/// Helper for `(streamSelector?: string) -> f64`.
pub fn get_audio_input_volume_type() -> Type {
    Type::Function {
        params: vec![Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::F64),
    }
}

/// Helper for `() -> Promise<i32>`.
pub fn get_display_refresh_rate_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::I32],
        }),
    }
}

/// Helper for `(dataUrl: string, maxW: i32, maxH: i32, quality?: f64) -> Promise<Result<string, WebError>>`.
pub fn resize_image_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::I32,
            Type::I32,
            Type::Optional(Box::new(Type::F64)),
        ],
        ret: Box::new(promise_result_web_error_type(Type::Str)),
    }
}

/// Helper for `(dataUrl: string, x: i32, y: i32, w: i32, h: i32) -> Promise<Result<string, WebError>>`.
pub fn crop_image_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::I32, Type::I32, Type::I32, Type::I32],
        ret: Box::new(promise_result_web_error_type(Type::Str)),
    }
}

/// Helper for `(selector: string, onResize: (w: f64, h: f64) => void) -> () => void`.
pub fn observe_element_size_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Function {
                params: vec![Type::F64, Type::F64],
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(selector: string, onVisibility: (visible: bool) => void) -> () => void`.
pub fn observe_element_visibility_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Function {
                params: vec![Type::Bool],
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(containerSelector: string, totalCount: i32, itemHeight: i32, onRangeChange: (start: i32, end: i32) => void) -> () => void`.
pub fn create_virtual_list_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::I32,
            Type::I32,
            Type::Function {
                params: vec![Type::I32, Type::I32],
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(selector: string, placeholderUrl?: string) -> () => void`.
pub fn create_lazy_image_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(workerScriptUrl: string, poolSize?: i32) -> (taskPayload: string) => Promise<Result<string, WebError>>`.
pub fn create_worker_pool_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Optional(Box::new(Type::I32))],
        ret: Box::new(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(promise_result_web_error_type(Type::Str)),
        }),
    }
}

/// Helper for `(lang: string, onResult: (text: string, isFinal: bool) => void) -> (cmd: string) => void`.
pub fn create_speech_recognizer_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Function {
                params: vec![Type::Str, Type::Bool],
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(text: string, lang?: string, pitch?: f64, rate?: f64) -> void`.
pub fn speak_text_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Optional(Box::new(Type::Str)),
            Type::Optional(Box::new(Type::F64)),
            Type::Optional(Box::new(Type::F64)),
        ],
        ret: Box::new(Type::Void),
    }
}

/// Helper for `(audioSelector: string, x: f64, y: f64, z: f64) -> (newX: f64, newY: f64, newZ: f64) => void`.
pub fn create_spatial_audio_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::F64, Type::F64, Type::F64],
        ret: Box::new(Type::Function {
            params: vec![Type::F64, Type::F64, Type::F64],
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(gamepadIndex?: i32) -> () => string`.
pub fn create_gamepad_type() -> Type {
    Type::Function {
        params: vec![Type::Optional(Box::new(Type::I32))],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Str),
        }),
    }
}

/// Helper for `(channelName: string, onMessage: (msg: string) => void) -> (msg: string) => void`.
pub fn create_broadcast_channel_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Function {
                params: vec![Type::Str],
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `() -> Promise<Result<string, WebError>>`.
pub fn get_battery_status_type() -> Type {
    promise_result_str_type()
}

/// Helper for `() -> i32`.
pub fn browser_i32_getter_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::I32),
    }
}

/// Helper for `() -> (message: string, politeness?: string) => void`.
pub fn create_a11y_announcer_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Function {
            params: vec![Type::Str, Type::Optional(Box::new(Type::Str))],
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(i32, i32, i32, i32) -> string`.
pub fn four_i32_to_str_type() -> Type {
    Type::Function {
        params: vec![Type::I32, Type::I32, Type::I32, Type::I32],
        ret: Box::new(Type::Str),
    }
}

/// Helper for `(string, (bool) => void) -> () => void`.
pub fn create_media_query_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Function {
                params: vec![Type::Bool],
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(string, string, string?) -> () => void`.
pub fn str_str_opt_str_to_void_closure_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(bool) -> Promise<Result<bool, WebError>>`.
pub fn bool_to_promise_bool_type() -> Type {
    Type::Function {
        params: vec![Type::Bool],
        ret: Box::new(promise_result_web_error_type(Type::Bool)),
    }
}

/// Helper for `(string, string?, string?) -> Promise<Result<bool, WebError>>`.
pub fn system_notification_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Optional(Box::new(Type::Str)),
            Type::Optional(Box::new(Type::Str)),
        ],
        ret: Box::new(promise_result_web_error_type(Type::Bool)),
    }
}

/// Helper for `(string, string, string?) -> void`.
pub fn two_str_opt_str_to_void_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Void),
    }
}

/// Helper for `(i32, (string) => void) -> (string) => void`.
pub fn create_str_dispatcher_type() -> Type {
    Type::Function {
        params: vec![
            Type::I32,
            Type::Function {
                params: vec![Type::Str],
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(string, () => void, (string) => void, () => void) -> (string) => void`.
pub fn create_websocket_client_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
            Type::Function {
                params: vec![Type::Str],
                ret: Box::new(Type::Void),
            },
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(string, string) -> (action: string, key?: string, value?: string) => Promise<Result<string, WebError>>`.
pub fn create_idb_client_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(Type::Function {
            params: vec![
                Type::Str,
                Type::Optional(Box::new(Type::Str)),
                Type::Optional(Box::new(Type::Str)),
            ],
            ret: Box::new(promise_result_web_error_type(Type::Str)),
        }),
    }
}

/// Helper for `(string, (f64, f64) => void) -> () => void`.
pub fn create_pointer_lock_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Function {
                params: vec![Type::F64, Type::F64],
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `((f64) => void, i32?) -> () => void`.
pub fn create_idle_callback_type() -> Type {
    Type::Function {
        params: vec![
            Type::Function {
                params: vec![Type::F64],
                ret: Box::new(Type::Void),
            },
            Type::Optional(Box::new(Type::I32)),
        ],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `((f64) => void) -> () => void`.
pub fn create_f64_sampler_type() -> Type {
    Type::Function {
        params: vec![Type::Function {
            params: vec![Type::F64],
            ret: Box::new(Type::Void),
        }],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(string) -> (action: string, key?: string, value?: string) => string`.
pub fn create_url_search_params_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Function {
            params: vec![
                Type::Str,
                Type::Optional(Box::new(Type::Str)),
                Type::Optional(Box::new(Type::Str)),
            ],
            ret: Box::new(Type::Str),
        }),
    }
}

/// Helper for `(string, i32, i32?, bool?) -> void`.
pub fn create_scroll_to_offset_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::I32,
            Type::Optional(Box::new(Type::I32)),
            Type::Optional(Box::new(Type::Bool)),
        ],
        ret: Box::new(Type::Void),
    }
}

/// Helper for `(string, (f64) => void) -> () => void`.
pub fn create_str_f64_to_void_closure_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Function {
                params: vec![Type::F64],
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// The `(meterId, onVolume, onError?) -> () => void` microphone meter function type.
pub fn create_audio_input_meter_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Function {
                params: vec![Type::F64],
                ret: Box::new(Type::Void),
            },
            Type::Optional(Box::new(Type::Function {
                params: vec![Type::Str],
                ret: Box::new(Type::Void),
            })),
        ],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `((string) => void) -> () => void`.
pub fn create_str_closure_to_void_closure_type() -> Type {
    Type::Function {
        params: vec![Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Void),
        }],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(string, (string, string) => void) -> () => void`.
pub fn create_file_drop_reader_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Function {
                params: vec![Type::Str, Type::Str],
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(string, () => bool) -> () => void`.
pub fn create_before_unload_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Bool),
            },
        ],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(string) -> (action: string, value?: string, maxAgeSecs?: i32) => string`.
pub fn create_cookie_store_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Function {
            params: vec![
                Type::Str,
                Type::Optional(Box::new(Type::Str)),
                Type::Optional(Box::new(Type::I32)),
            ],
            ret: Box::new(Type::Str),
        }),
    }
}

/// Helper for `(string, (i32) => void) -> () => void`.
pub fn create_dom_mutation_watcher_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Function {
                params: vec![Type::I32],
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(() => void, () => void) -> () => void`.
pub fn create_page_visibility_tracker_type() -> Type {
    Type::Function {
        params: vec![
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(string, string, bool) -> void`.
pub fn two_str_bool_to_void_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str, Type::Bool],
        ret: Box::new(Type::Void),
    }
}

/// Helper for `(string, string, i32?) -> () => void`.
pub fn two_str_opt_i32_to_void_closure_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str, Type::Optional(Box::new(Type::I32))],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(string, i32, () => void) -> () => void`.
pub fn str_i32_closure_to_void_closure_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::I32,
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(string, string) -> (action: string, val?: string) => string`.
pub fn storage_store_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(Type::Function {
            params: vec![Type::Str, Type::Optional(Box::new(Type::Str))],
            ret: Box::new(Type::Str),
        }),
    }
}

/// Helper for `((i32) => void) -> () => void`.
pub fn create_fps_meter_type() -> Type {
    Type::Function {
        params: vec![Type::Function {
            params: vec![Type::I32],
            ret: Box::new(Type::Void),
        }],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(bool?) -> void`.
pub fn opt_bool_to_void_type() -> Type {
    Type::Function {
        params: vec![Type::Optional(Box::new(Type::Bool))],
        ret: Box::new(Type::Void),
    }
}
