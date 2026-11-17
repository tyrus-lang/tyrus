use crate::ast::*;
use crate::collections::HashMap;
use crate::module_loader::ExportInfo;
use crate::span::Span;

// Runtime function targets for the signal engine.
pub const SIGNAL_NEW_TARGET: &str = "__tyrus_web_signal_new";
pub const SIGNAL_GET_TARGET: &str = "__tyrus_web_signal_get";
pub const SIGNAL_SET_TARGET: &str = "__tyrus_web_signal_set";
pub const SET_SIGNAL_VALUE_TARGET: &str = "__tyrus_web_set_signal_value";
pub const COMPUTED_TARGET: &str = "__tyrus_web_computed";
pub const EFFECT_TARGET: &str = "__tyrus_web_effect";
pub const ON_MOUNT_TARGET: &str = "__tyrus_web_on_mount";
pub const ON_CLEANUP_TARGET: &str = "__tyrus_web_on_cleanup";
pub const MOUNT_TARGET: &str = "__tyrus_web_mount";
pub const RAW_HTML_TARGET: &str = "__tyrus_web_raw_html";
pub const SANITIZE_HTML_TARGET: &str = "__tyrus_web_sanitize_html";
pub const CREATE_ELEMENT_TARGET: &str = "__tyrus_web_create_element";
pub const CREATE_TEXT_TARGET: &str = "__tyrus_web_create_text";
pub const CREATE_FRAGMENT_TARGET: &str = "__tyrus_web_create_fragment";
pub const LOAD_WASM_TARGET: &str = "__tyrus_web_load_wasm";
pub const SET_INTERVAL_TARGET: &str = "__tyrus_web_set_interval";
pub const CLEAR_INTERVAL_TARGET: &str = "__tyrus_web_clear_interval";
pub const SET_TIMEOUT_TARGET: &str = "__tyrus_web_set_timeout";
pub const CLEAR_TIMEOUT_TARGET: &str = "__tyrus_web_clear_timeout";
pub const SET_TITLE_TARGET: &str = "__tyrus_web_set_title";
pub const BATCH_TARGET: &str = "__tyrus_web_batch";
pub const GET_STORAGE_ITEM_TARGET: &str = "__tyrus_web_get_storage_item";
pub const SET_STORAGE_ITEM_TARGET: &str = "__tyrus_web_set_storage_item";
pub const REMOVE_STORAGE_ITEM_TARGET: &str = "__tyrus_web_remove_storage_item";
pub const CLEAR_STORAGE_TARGET: &str = "__tyrus_web_clear_storage";
pub const FETCH_JSON_TARGET: &str = "__tyrus_web_fetch_json";
pub const POST_JSON_TARGET: &str = "__tyrus_web_post_json";
pub const SUSPENSE_TARGET: &str = "__tyrus_web_Suspense";
pub const RESOURCE_TARGET: &str = "__tyrus_web_resource";
pub const TRANSITION_TARGET: &str = "__tyrus_web_transition";
pub const START_TRANSITION_TARGET: &str = "__tyrus_web_start_transition";
pub const RENDER_TO_STRING_TARGET: &str = "__tyrus_web_render_to_string";
pub const UNTRACK_TARGET: &str = "__tyrus_web_untrack";
pub const PORTAL_TARGET: &str = "__tyrus_web_Portal";
pub const DYNAMIC_TARGET: &str = "__tyrus_web_Dynamic";
pub const CREATE_ROOT_TARGET: &str = "__tyrus_web_create_root";
pub const GET_SESSION_ITEM_TARGET: &str = "__tyrus_web_get_session_item";
pub const SET_SESSION_ITEM_TARGET: &str = "__tyrus_web_set_session_item";
pub const REMOVE_SESSION_ITEM_TARGET: &str = "__tyrus_web_remove_session_item";
pub const CLEAR_SESSION_TARGET: &str = "__tyrus_web_clear_session";
pub const SET_META_TARGET: &str = "__tyrus_web_set_meta";
pub const GET_COOKIE_TARGET: &str = "__tyrus_web_get_cookie";
pub const SET_COOKIE_TARGET: &str = "__tyrus_web_set_cookie";
pub const REMOVE_COOKIE_TARGET: &str = "__tyrus_web_remove_cookie";
pub const CLIPBOARD_WRITE_TEXT_TARGET: &str = "__tyrus_web_clipboard_write_text";
pub const CLIPBOARD_READ_TEXT_TARGET: &str = "__tyrus_web_clipboard_read_text";
pub const REQUEST_ANIMATION_FRAME_TARGET: &str = "__tyrus_web_request_animation_frame";
pub const CANCEL_ANIMATION_FRAME_TARGET: &str = "__tyrus_web_cancel_animation_frame";
pub const PERFORMANCE_NOW_TARGET: &str = "__tyrus_web_performance_now";
pub const SCROLL_TO_TARGET: &str = "__tyrus_web_scroll_to";
pub const SCROLL_BY_TARGET: &str = "__tyrus_web_scroll_by";
pub const IS_ONLINE_TARGET: &str = "__tyrus_web_is_online";
pub const VIBRATE_TARGET: &str = "__tyrus_web_vibrate";
pub const PREFERS_COLOR_SCHEME_TARGET: &str = "__tyrus_web_prefers_color_scheme";
pub const PREFERS_REDUCED_MOTION_TARGET: &str = "__tyrus_web_prefers_reduced_motion";
pub const SET_CSS_VARIABLE_TARGET: &str = "__tyrus_web_set_css_variable";
pub const GET_CSS_VARIABLE_TARGET: &str = "__tyrus_web_get_css_variable";
pub const REQUEST_FULLSCREEN_TARGET: &str = "__tyrus_web_request_fullscreen";
pub const EXIT_FULLSCREEN_TARGET: &str = "__tyrus_web_exit_fullscreen";
pub const IS_FULLSCREEN_TARGET: &str = "__tyrus_web_is_fullscreen";
pub const REQUEST_IDLE_CALLBACK_TARGET: &str = "__tyrus_web_request_idle_callback";
pub const CANCEL_IDLE_CALLBACK_TARGET: &str = "__tyrus_web_cancel_idle_callback";
pub const SPEAK_TARGET: &str = "__tyrus_web_speak";
pub const CANCEL_SPEECH_TARGET: &str = "__tyrus_web_cancel_speech";
pub const SHARE_TARGET: &str = "__tyrus_web_share";
pub const CAN_SHARE_TARGET: &str = "__tyrus_web_can_share";
pub const REQUEST_NOTIFICATION_PERMISSION_TARGET: &str =
    "__tyrus_web_request_notification_permission";
pub const SHOW_NOTIFICATION_TARGET: &str = "__tyrus_web_show_notification";
pub const SET_APP_BADGE_TARGET: &str = "__tyrus_web_set_app_badge";
pub const CLEAR_APP_BADGE_TARGET: &str = "__tyrus_web_clear_app_badge";
pub const WINDOW_WIDTH_TARGET: &str = "__tyrus_web_window_width";
pub const WINDOW_HEIGHT_TARGET: &str = "__tyrus_web_window_height";
pub const WINDOW_SCROLL_X_TARGET: &str = "__tyrus_web_window_scroll_x";
pub const WINDOW_SCROLL_Y_TARGET: &str = "__tyrus_web_window_scroll_y";
pub const GET_CURRENT_POSITION_TARGET: &str = "__tyrus_web_get_current_position";
pub const GET_BATTERY_TARGET: &str = "__tyrus_web_get_battery";
pub const REQUEST_WAKE_LOCK_TARGET: &str = "__tyrus_web_request_wake_lock";
pub const RELEASE_WAKE_LOCK_TARGET: &str = "__tyrus_web_release_wake_lock";
pub const BROADCAST_POST_TARGET: &str = "__tyrus_web_broadcast_post";
pub const BROADCAST_SUBSCRIBE_TARGET: &str = "__tyrus_web_broadcast_subscribe";
pub const REGISTER_SERVICE_WORKER_TARGET: &str = "__tyrus_web_register_service_worker";
pub const UNREGISTER_SERVICE_WORKER_TARGET: &str = "__tyrus_web_unregister_service_worker";
pub const ANNOUNCE_TARGET: &str = "__tyrus_web_announce";
pub const CREATE_INTERSECTION_OBSERVER_TARGET: &str = "__tyrus_web_create_intersection_observer";
pub const CREATE_RESIZE_OBSERVER_TARGET: &str = "__tyrus_web_create_resize_observer";
pub const GET_SCREEN_INFO_TARGET: &str = "__tyrus_web_get_screen_info";
pub const GET_NETWORK_INFO_TARGET: &str = "__tyrus_web_get_network_info";
pub const GET_USER_AGENT_TARGET: &str = "__tyrus_web_get_user_agent";
pub const GET_LANGUAGE_TARGET: &str = "__tyrus_web_get_language";
pub const IS_DOCUMENT_VISIBLE_TARGET: &str = "__tyrus_web_is_document_visible";
pub const IS_DOCUMENT_FOCUSED_TARGET: &str = "__tyrus_web_is_document_focused";
pub const HISTORY_BACK_TARGET: &str = "__tyrus_web_history_back";
pub const HISTORY_FORWARD_TARGET: &str = "__tyrus_web_history_forward";
pub const HISTORY_GO_TARGET: &str = "__tyrus_web_history_go";
pub const RELOAD_PAGE_TARGET: &str = "__tyrus_web_reload_page";
pub const FOCUS_TARGET: &str = "__tyrus_web_focus";
pub const BLUR_TARGET: &str = "__tyrus_web_blur";
pub const DOWNLOAD_FILE_TARGET: &str = "__tyrus_web_download_file";
pub const PRINT_PAGE_TARGET: &str = "__tyrus_web_print_page";
pub const BEEP_TARGET: &str = "__tyrus_web_beep";
pub const ON_SHORTCUT_TARGET: &str = "__tyrus_web_on_shortcut";
pub const IDB_SET_TARGET: &str = "__tyrus_web_idb_set";
pub const IDB_GET_TARGET: &str = "__tyrus_web_idb_get";
pub const IDB_DELETE_TARGET: &str = "__tyrus_web_idb_delete";
pub const IDB_CLEAR_TARGET: &str = "__tyrus_web_idb_clear";
pub const WATCH_POSITION_TARGET: &str = "__tyrus_web_watch_position";
pub const CLEAR_WATCH_TARGET: &str = "__tyrus_web_clear_watch";
pub const CREATE_WEBSOCKET_TARGET: &str = "__tyrus_web_create_websocket";
pub const CREATE_EVENT_SOURCE_TARGET: &str = "__tyrus_web_create_event_source";
pub const CREATE_WORKER_TARGET: &str = "__tyrus_web_create_worker";
pub const CREATE_MUTATION_OBSERVER_TARGET: &str = "__tyrus_web_create_mutation_observer";
pub const GET_USER_MEDIA_TARGET: &str = "__tyrus_web_get_user_media";
pub const GET_DISPLAY_MEDIA_TARGET: &str = "__tyrus_web_get_display_media";
pub const CACHE_PUT_TARGET: &str = "__tyrus_web_cache_put";
pub const CACHE_MATCH_TARGET: &str = "__tyrus_web_cache_match";
pub const CACHE_DELETE_TARGET: &str = "__tyrus_web_cache_delete";
pub const CREATE_CONTEXT_TARGET: &str = "__tyrus_web_create_context";
pub const CREATE_STORE_TARGET: &str = "__tyrus_web_create_store";
pub const WINDOW_SIZE_TARGET: &str = "__tyrus_web_window_size";
pub const WINDOW_SCROLL_TARGET: &str = "__tyrus_web_window_scroll";
pub const IN_VIEWPORT_TARGET: &str = "__tyrus_web_in_viewport";
pub const SCROLL_INTO_VIEW_TARGET: &str = "__tyrus_web_scroll_into_view";
pub const CRYPTO_RANDOM_UUID_TARGET: &str = "__tyrus_web_crypto_random_uuid";
pub const QUERY_PERMISSION_TARGET: &str = "__tyrus_web_query_permission";
pub const DEVICE_ORIENTATION_TARGET: &str = "__tyrus_web_device_orientation";
pub const DEVICE_MOTION_TARGET: &str = "__tyrus_web_device_motion";
pub const GET_SEARCH_PARAM_TARGET: &str = "__tyrus_web_get_search_param";
pub const SET_SEARCH_PARAM_TARGET: &str = "__tyrus_web_set_search_param";
pub const GET_HASH_TARGET: &str = "__tyrus_web_get_hash";
pub const SET_HASH_TARGET: &str = "__tyrus_web_set_hash";
pub const MEASURE_TEXT_TARGET: &str = "__tyrus_web_measure_text";
pub const FETCH_TEXT_TARGET: &str = "__tyrus_web_fetch_text";
pub const PUT_JSON_TARGET: &str = "__tyrus_web_put_json";
pub const PATCH_JSON_TARGET: &str = "__tyrus_web_patch_json";
pub const DELETE_JSON_TARGET: &str = "__tyrus_web_delete_json";
pub const BASE64_ENCODE_TARGET: &str = "__tyrus_web_base64_encode";
pub const BASE64_DECODE_TARGET: &str = "__tyrus_web_base64_decode";
pub const ENCODE_URI_TARGET: &str = "__tyrus_web_encode_uri";
pub const DECODE_URI_TARGET: &str = "__tyrus_web_decode_uri";
pub const CREATE_BLOB_URL_TARGET: &str = "__tyrus_web_create_blob_url";
pub const REVOKE_BLOB_URL_TARGET: &str = "__tyrus_web_revoke_blob_url";
pub const ON_VISIBILITY_CHANGE_TARGET: &str = "__tyrus_web_on_visibility_change";
pub const ON_ONLINE_CHANGE_TARGET: &str = "__tyrus_web_on_online_change";
pub const CANVAS_TO_DATA_URL_TARGET: &str = "__tyrus_web_canvas_to_data_url";
pub const GET_SELECTION_TEXT_TARGET: &str = "__tyrus_web_get_selection_text";
pub const CLEAR_SELECTION_TARGET: &str = "__tyrus_web_clear_selection";
pub const RESET_FORM_TARGET: &str = "__tyrus_web_reset_form";
pub const GET_HARDWARE_CONCURRENCY_TARGET: &str = "__tyrus_web_get_hardware_concurrency";
pub const GET_DEVICE_MEMORY_TARGET: &str = "__tyrus_web_get_device_memory";
pub const SUPPORTS_CSS_TARGET: &str = "__tyrus_web_supports_css";
pub const GET_STORAGE_ESTIMATE_TARGET: &str = "__tyrus_web_get_storage_estimate";
pub const IS_STORAGE_PERSISTED_TARGET: &str = "__tyrus_web_is_storage_persisted";
pub const REQUEST_STORAGE_PERSISTENCE_TARGET: &str = "__tyrus_web_request_storage_persistence";
pub const GET_ELEMENT_RECT_TARGET: &str = "__tyrus_web_get_element_rect";
pub const ANIMATE_ELEMENT_TARGET: &str = "__tyrus_web_animate_element";
pub const GET_SPEECH_VOICES_TARGET: &str = "__tyrus_web_get_speech_voices";
pub const GET_SCREEN_ORIENTATION_TARGET: &str = "__tyrus_web_get_screen_orientation";
pub const LOCK_SCREEN_ORIENTATION_TARGET: &str = "__tyrus_web_lock_screen_orientation";
pub const UNLOCK_SCREEN_ORIENTATION_TARGET: &str = "__tyrus_web_unlock_screen_orientation";
pub const COPY_TO_CLIPBOARD_TARGET: &str = "__tyrus_web_copy_to_clipboard";
pub const READ_FROM_CLIPBOARD_TARGET: &str = "__tyrus_web_read_from_clipboard";
pub const WATCH_TARGET: &str = "__tyrus_web_watch";
pub const CREATE_PREVIOUS_TARGET: &str = "__tyrus_web_create_previous";
pub const ADD_CLASS_TARGET: &str = "__tyrus_web_add_class";
pub const REMOVE_CLASS_TARGET: &str = "__tyrus_web_remove_class";
pub const TOGGLE_CLASS_TARGET: &str = "__tyrus_web_toggle_class";
pub const HAS_CLASS_TARGET: &str = "__tyrus_web_has_class";
pub const GET_ELEMENT_TEXT_TARGET: &str = "__tyrus_web_get_element_text";
pub const SET_ELEMENT_TEXT_TARGET: &str = "__tyrus_web_set_element_text";
pub const GET_ELEMENT_VALUE_TARGET: &str = "__tyrus_web_get_element_value";
pub const SET_ELEMENT_VALUE_TARGET: &str = "__tyrus_web_set_element_value";
pub const GET_ELEMENT_ATTRIBUTE_TARGET: &str = "__tyrus_web_get_element_attribute";
pub const SET_ELEMENT_ATTRIBUTE_TARGET: &str = "__tyrus_web_set_element_attribute";
pub const REMOVE_ELEMENT_ATTRIBUTE_TARGET: &str = "__tyrus_web_remove_element_attribute";
pub const HAS_ELEMENT_ATTRIBUTE_TARGET: &str = "__tyrus_web_has_element_attribute";
pub const GET_FORM_DATA_TARGET: &str = "__tyrus_web_get_form_data";
pub const SERIALIZE_FORM_TARGET: &str = "__tyrus_web_serialize_form";
pub const PLAY_TONE_TARGET: &str = "__tyrus_web_play_tone";
pub const PERFORMANCE_MARK_TARGET: &str = "__tyrus_web_performance_mark";
pub const PERFORMANCE_MEASURE_TARGET: &str = "__tyrus_web_performance_measure";
pub const CLEAR_PERFORMANCE_MARKS_TARGET: &str = "__tyrus_web_clear_performance_marks";
pub const CLEAR_PERFORMANCE_MEASURES_TARGET: &str = "__tyrus_web_clear_performance_measures";
pub const CALCULATE_VIRTUAL_WINDOW_TARGET: &str = "__tyrus_web_calculate_virtual_window";
pub const BUILD_URL_TARGET: &str = "__tyrus_web_build_url";
pub const MATCH_ROUTE_TARGET: &str = "__tyrus_web_match_route";
pub const SET_ELEMENT_STYLE_TARGET: &str = "__tyrus_web_set_element_style";
pub const GET_ELEMENT_STYLE_TARGET: &str = "__tyrus_web_get_element_style";
pub const INSERT_HTML_TARGET: &str = "__tyrus_web_insert_html";
pub const REMOVE_ELEMENT_TARGET: &str = "__tyrus_web_remove_element";
pub const CRYPTO_DIGEST_TARGET: &str = "__tyrus_web_crypto_digest";
pub const CRYPTO_RANDOM_BYTES_TARGET: &str = "__tyrus_web_crypto_random_bytes";
pub const FORMAT_NUMBER_TARGET: &str = "__tyrus_web_format_number";
pub const FORMAT_DATE_TIME_TARGET: &str = "__tyrus_web_format_date_time";
pub const FORMAT_RELATIVE_TIME_TARGET: &str = "__tyrus_web_format_relative_time";
pub const GET_DEVICE_PIXEL_RATIO_TARGET: &str = "__tyrus_web_get_device_pixel_ratio";
pub const IS_TOUCH_DEVICE_TARGET: &str = "__tyrus_web_is_touch_device";
pub const IDB_GET_ALL_KEYS_TARGET: &str = "__tyrus_web_idb_get_all_keys";
pub const IDB_COUNT_TARGET: &str = "__tyrus_web_idb_count";
pub const COMPRESS_STRING_TARGET: &str = "__tyrus_web_compress_string";
pub const DECOMPRESS_STRING_TARGET: &str = "__tyrus_web_decompress_string";
pub const REQUEST_POINTER_LOCK_TARGET: &str = "__tyrus_web_request_pointer_lock";
pub const EXIT_POINTER_LOCK_TARGET: &str = "__tyrus_web_exit_pointer_lock";
pub const IS_POINTER_LOCKED_TARGET: &str = "__tyrus_web_is_pointer_locked";
pub const GET_GAMEPAD_COUNT_TARGET: &str = "__tyrus_web_get_gamepad_count";
pub const SCROLL_TO_ELEMENT_TARGET: &str = "__tyrus_web_scroll_to_element";
pub const ENCODE_URI_COMPONENT_TARGET: &str = "__tyrus_web_encode_uri_component";
pub const DECODE_URI_COMPONENT_TARGET: &str = "__tyrus_web_decode_uri_component";
pub const GET_REFERRER_TARGET: &str = "__tyrus_web_get_referrer";
pub const SLEEP_TARGET: &str = "__tyrus_web_sleep";
pub const PLAY_AUDIO_TARGET: &str = "__tyrus_web_play_audio";
pub const SCROLL_TO_TOP_TARGET: &str = "__tyrus_web_scroll_to_top";
pub const SCROLL_TO_BOTTOM_TARGET: &str = "__tyrus_web_scroll_to_bottom";
pub const SET_DOCUMENT_FAVICON_TARGET: &str = "__tyrus_web_set_document_favicon";
pub const GET_CONNECTION_EFFECTIVE_TYPE_TARGET: &str = "__tyrus_web_get_connection_effective_type";
pub const GET_CONNECTION_SAVE_DATA_TARGET: &str = "__tyrus_web_get_connection_save_data";
pub const IS_WEBGL_SUPPORTED_TARGET: &str = "__tyrus_web_is_webgl_supported";
pub const IS_WEBGPU_SUPPORTED_TARGET: &str = "__tyrus_web_is_webgpu_supported";
pub const IS_WASM_SUPPORTED_TARGET: &str = "__tyrus_web_is_wasm_supported";
pub const IS_SERVICE_WORKER_SUPPORTED_TARGET: &str = "__tyrus_web_is_service_worker_supported";
pub const IS_WEB_AUDIO_SUPPORTED_TARGET: &str = "__tyrus_web_is_web_audio_supported";
pub const IS_INDEXED_DB_SUPPORTED_TARGET: &str = "__tyrus_web_is_indexed_db_supported";
pub const IS_LOCAL_STORAGE_SUPPORTED_TARGET: &str = "__tyrus_web_is_local_storage_supported";
pub const IS_SESSION_STORAGE_SUPPORTED_TARGET: &str = "__tyrus_web_is_session_storage_supported";
pub const IS_NOTIFICATIONS_SUPPORTED_TARGET: &str = "__tyrus_web_is_notifications_supported";
pub const IS_GEOLOCATION_SUPPORTED_TARGET: &str = "__tyrus_web_is_geolocation_supported";
pub const ON_CLICK_OUTSIDE_TARGET: &str = "__tyrus_web_on_click_outside";
pub const ON_HOVER_TARGET: &str = "__tyrus_web_on_hover";
pub const CREATE_INFINITE_SCROLL_TARGET: &str = "__tyrus_web_create_infinite_scroll";
pub const ESCAPE_HTML_TARGET: &str = "__tyrus_web_escape_html";
pub const UNESCAPE_HTML_TARGET: &str = "__tyrus_web_unescape_html";
pub const STRIP_HTML_TARGET: &str = "__tyrus_web_strip_html";
pub const TRUNCATE_TARGET: &str = "__tyrus_web_truncate";
pub const SLUGIFY_TARGET: &str = "__tyrus_web_slugify";
pub const HEX_TO_RGB_TARGET: &str = "__tyrus_web_hex_to_rgb";
pub const RGB_TO_HEX_TARGET: &str = "__tyrus_web_rgb_to_hex";
pub const IS_DARK_COLOR_TARGET: &str = "__tyrus_web_is_dark_color";
pub const ADJUST_BRIGHTNESS_TARGET: &str = "__tyrus_web_adjust_brightness";
pub const DOWNLOAD_BLOB_TARGET: &str = "__tyrus_web_download_blob";
pub const SET_ELEMENT_STYLES_TARGET: &str = "__tyrus_web_set_element_styles";
pub const GET_ELEMENT_SCROLL_TARGET: &str = "__tyrus_web_get_element_scroll";
pub const SET_ELEMENT_SCROLL_TARGET: &str = "__tyrus_web_set_element_scroll";
pub const IS_PICTURE_IN_PICTURE_SUPPORTED_TARGET: &str =
    "__tyrus_web_is_picture_in_picture_supported";
pub const IS_PICTURE_IN_PICTURE_ACTIVE_TARGET: &str = "__tyrus_web_is_picture_in_picture_active";
pub const COPY_ELEMENT_TEXT_TARGET: &str = "__tyrus_web_copy_element_text";
pub const STOP_ALL_AUDIO_TARGET: &str = "__tyrus_web_stop_all_audio";
pub const CREATE_SPRING_TARGET: &str = "__tyrus_web_create_spring";
pub const CREATE_TWEEN_TARGET: &str = "__tyrus_web_create_tween";
pub const CREATE_DRAGGABLE_TARGET: &str = "__tyrus_web_create_draggable";
pub const CREATE_SWIPE_TARGET: &str = "__tyrus_web_create_swipe";
pub const CREATE_FOCUS_TRAP_TARGET: &str = "__tyrus_web_create_focus_trap";
pub const CREATE_FLOATING_TARGET: &str = "__tyrus_web_create_floating";
pub const LOCK_SCROLL_TARGET: &str = "__tyrus_web_lock_scroll";
pub const UNLOCK_SCROLL_TARGET: &str = "__tyrus_web_unlock_scroll";
pub const MEASURE_ELEMENT_TARGET: &str = "__tyrus_web_measure_element";
pub const GET_AUDIO_FREQUENCY_DATA_TARGET: &str = "__tyrus_web_get_audio_frequency_data";
pub const CREATE_AUDIO_INPUT_METER_TARGET: &str = "__tyrus_web_create_audio_input_meter";
pub const STOP_AUDIO_INPUT_METER_TARGET: &str = "__tyrus_web_stop_audio_input_meter";
pub const GET_NETWORK_TYPE_TARGET: &str = "__tyrus_web_get_network_type";
pub const CREATE_HISTORY_STATE_TARGET: &str = "__tyrus_web_create_history_state";
pub const CREATE_PINCH_ZOOM_TARGET: &str = "__tyrus_web_create_pinch_zoom";
pub const CREATE_HOTKEYS_TARGET: &str = "__tyrus_web_create_hotkeys";
pub const CREATE_FPS_TARGET: &str = "__tyrus_web_create_fps";
pub const CREATE_IDLE_TIMER_TARGET: &str = "__tyrus_web_create_idle_timer";
pub const CREATE_LONG_PRESS_TARGET: &str = "__tyrus_web_create_long_press";
pub const CREATE_PAGE_LEAVE_TARGET: &str = "__tyrus_web_create_page_leave";
pub const CREATE_SOUND_TARGET: &str = "__tyrus_web_create_sound";
pub const IS_PRERENDER_TARGET: &str = "__tyrus_web_is_prerender";
pub const GET_PREFERRED_LANGUAGES_TARGET: &str = "__tyrus_web_get_preferred_languages";
pub const CREATE_SIGNAL_HISTORY_TARGET: &str = "__tyrus_web_create_signal_history";
pub const CREATE_TILT_TARGET: &str = "__tyrus_web_create_tilt";
pub const CREATE_RIPPLE_TARGET: &str = "__tyrus_web_create_ripple";
pub const CREATE_AUDIO_OSCILLATOR_TARGET: &str = "__tyrus_web_create_audio_oscillator";
pub const PREFETCH_ON_HOVER_TARGET: &str = "__tyrus_web_prefetch_on_hover";
pub const CREATE_INTERACTION_TELEMETRY_TARGET: &str = "__tyrus_web_create_interaction_telemetry";
pub const CREATE_CANVAS_RECORDER_TARGET: &str = "__tyrus_web_create_canvas_recorder";
pub const CREATE_ADAPTIVE_RATE_TARGET: &str = "__tyrus_web_create_adaptive_rate";
pub const IS_LOW_POWER_MODE_TARGET: &str = "__tyrus_web_is_low_power_mode";
pub const CRYPTO_HMAC_SHA256_TARGET: &str = "__tyrus_web_crypto_hmac_sha256";
pub const SECURE_ERASE_TARGET: &str = "__tyrus_web_secure_erase";
pub const COMPUTE_METRICS_TARGET: &str = "__tyrus_web_compute_metrics";
pub const CREATE_SYNCED_STORE_TARGET: &str = "__tyrus_web_create_synced_store";
pub const SERIALIZE_SIGNAL_SNAPSHOT_TARGET: &str = "__tyrus_web_serialize_signal_snapshot";
pub const RESTORE_SIGNAL_SNAPSHOT_TARGET: &str = "__tyrus_web_restore_signal_snapshot";
pub const CREATE_SCROLL_PROGRESS_TARGET: &str = "__tyrus_web_create_scroll_progress";
pub const CREATE_MACHINE_TARGET: &str = "__tyrus_web_create_machine";
pub const CREATE_FORM_TARGET: &str = "__tyrus_web_create_form";
pub const CREATE_FIELD_VALIDATOR_TARGET: &str = "__tyrus_web_create_field_validator";
pub const CREATE_SORTABLE_LIST_TARGET: &str = "__tyrus_web_create_sortable_list";
pub const CREATE_KEYFRAME_ANIMATION_TARGET: &str = "__tyrus_web_create_keyframe_animation";
pub const CREATE_PAN_ZOOM_TARGET: &str = "__tyrus_web_create_pan_zoom";
pub const CREATE_PEER_CONNECTION_TARGET: &str = "__tyrus_web_create_peer_connection";
pub const GET_DEVICE_HEADING_TARGET: &str = "__tyrus_web_get_device_heading";
pub const CALCULATE_GEO_DISTANCE_TARGET: &str = "__tyrus_web_calculate_geo_distance";
pub const CREATE_FILE_DROP_ZONE_TARGET: &str = "__tyrus_web_create_file_drop_zone";
pub const CLIPBOARD_WRITE_BLOB_TARGET: &str = "__tyrus_web_clipboard_write_blob";
pub const TAKE_PHOTO_TARGET: &str = "__tyrus_web_take_photo";
pub const GET_AUDIO_INPUT_VOLUME_TARGET: &str = "__tyrus_web_get_audio_input_volume";
pub const IS_FOLDABLE_DEVICE_TARGET: &str = "__tyrus_web_is_foldable_device";
pub const IS_HDR_SUPPORTED_TARGET: &str = "__tyrus_web_is_hdr_supported";
pub const GET_DISPLAY_REFRESH_RATE_TARGET: &str = "__tyrus_web_get_display_refresh_rate";
pub const RESIZE_IMAGE_TARGET: &str = "__tyrus_web_resize_image";
pub const CROP_IMAGE_TARGET: &str = "__tyrus_web_crop_image";
pub const GET_VISUAL_VIEWPORT_HEIGHT_TARGET: &str = "__tyrus_web_get_visual_viewport_height";
pub const IS_VIRTUAL_KEYBOARD_OPEN_TARGET: &str = "__tyrus_web_is_virtual_keyboard_open";
pub const OBSERVE_ELEMENT_SIZE_TARGET: &str = "__tyrus_web_observe_element_size";
pub const OBSERVE_ELEMENT_VISIBILITY_TARGET: &str = "__tyrus_web_observe_element_visibility";
pub const GET_MEMORY_USAGE_INFO_TARGET: &str = "__tyrus_web_get_memory_usage_info";
pub const SHOW_MODAL_DIALOG_TARGET: &str = "__tyrus_web_show_modal_dialog";
pub const CLOSE_MODAL_DIALOG_TARGET: &str = "__tyrus_web_close_modal_dialog";
pub const IS_MODAL_DIALOG_OPEN_TARGET: &str = "__tyrus_web_is_modal_dialog_open";
pub const CREATE_VIRTUAL_LIST_TARGET: &str = "__tyrus_web_create_virtual_list";
pub const CREATE_LAZY_IMAGE_TARGET: &str = "__tyrus_web_create_lazy_image";
pub const CREATE_SKELETON_TARGET: &str = "__tyrus_web_create_skeleton";
pub const RUN_WORKER_TASK_TARGET: &str = "__tyrus_web_run_worker_task";
pub const CREATE_WORKER_POOL_TARGET: &str = "__tyrus_web_create_worker_pool";
pub const CREATE_SPEECH_RECOGNIZER_TARGET: &str = "__tyrus_web_create_speech_recognizer";
pub const SPEAK_TEXT_TARGET: &str = "__tyrus_web_speak_text";
pub const CREATE_SPATIAL_AUDIO_TARGET: &str = "__tyrus_web_create_spatial_audio";
pub const CREATE_BARCODE_SCANNER_TARGET: &str = "__tyrus_web_create_barcode_scanner";
pub const EXTRACT_DOMINANT_COLOR_TARGET: &str = "__tyrus_web_extract_dominant_color";
pub const CREATE_GAMEPAD_TARGET: &str = "__tyrus_web_create_gamepad";
pub const VIBRATE_DEVICE_PATTERN_TARGET: &str = "__tyrus_web_vibrate_device_pattern";
pub const CREATE_WHEEL_ZOOM_TARGET: &str = "__tyrus_web_create_wheel_zoom";
pub const CREATE_BROADCAST_CHANNEL_TARGET: &str = "__tyrus_web_create_broadcast_channel";
pub const CREATE_SHARED_WORKER_TARGET: &str = "__tyrus_web_create_shared_worker";
pub const GET_BATTERY_STATUS_TARGET: &str = "__tyrus_web_get_battery_status";
pub const GET_EFFECTIVE_BANDWIDTH_TARGET: &str = "__tyrus_web_get_effective_bandwidth";
pub const GET_ROUND_TRIP_TIME_TARGET: &str = "__tyrus_web_get_round_trip_time";
pub const CREATE_A11Y_ANNOUNCER_TARGET: &str = "__tyrus_web_create_a11y_announcer";
pub const TRAP_FOCUS_WITHIN_TARGET: &str = "__tyrus_web_trap_focus_within";
pub const CREATE_CLICK_RIPPLE_TARGET: &str = "__tyrus_web_create_click_ripple";
pub const SUPPORTS_CSS_SELECTOR_TARGET: &str = "__tyrus_web_supports_css_selector";
pub const GET_SCROLLBAR_WIDTH_TARGET: &str = "__tyrus_web_get_scrollbar_width";
pub const SCROLL_INTO_VIEW_SMOOTH_TARGET: &str = "__tyrus_web_scroll_into_view_smooth";
pub const CREATE_SCROLL_SPY_TARGET: &str = "__tyrus_web_create_scroll_spy";
pub const CREATE_VIRTUAL_SCROLL_WINDOW_TARGET: &str = "__tyrus_web_create_virtual_scroll_window";
pub const CREATE_MEDIA_QUERY_LIST_TARGET: &str = "__tyrus_web_create_media_query_list";
pub const CREATE_EYE_DROPPER_PICKER_TARGET: &str = "__tyrus_web_create_eye_dropper_picker";
pub const IS_EYE_DROPPER_AVAILABLE_TARGET: &str = "__tyrus_web_is_eye_dropper_available";
pub const CREATE_AUDIO_VISUALIZER_TARGET: &str = "__tyrus_web_create_audio_visualizer";
pub const CAPTURE_ELEMENT_SCREENSHOT_TARGET: &str = "__tyrus_web_capture_element_screenshot";
pub const KEEP_SCREEN_AWAKE_TARGET: &str = "__tyrus_web_keep_screen_awake";
pub const IS_SCREEN_WAKE_LOCK_SUPPORTED_TARGET: &str = "__tyrus_web_is_screen_wake_lock_supported";
pub const SEND_BEACON_DATA_TARGET: &str = "__tyrus_web_send_beacon_data";
pub const CREATE_SYSTEM_NOTIFICATION_TARGET: &str = "__tyrus_web_create_system_notification";
pub const CREATE_WEB_SHARE_TARGET_TARGET: &str = "__tyrus_web_create_web_share_target";
pub const IS_WEB_SHARE_SUPPORTED_TARGET: &str = "__tyrus_web_is_web_share_supported";
pub const SET_DOCUMENT_CSS_VARIABLE_TARGET: &str = "__tyrus_web_set_document_css_variable";
pub const CREATE_DEBOUNCE_DISPATCHER_TARGET: &str = "__tyrus_web_create_debounce_dispatcher";
pub const CREATE_THROTTLE_DISPATCHER_TARGET: &str = "__tyrus_web_create_throttle_dispatcher";
pub const CREATE_WEB_SOCKET_CLIENT_TARGET: &str = "__tyrus_web_create_web_socket_client";
pub const IS_TOUCH_SCREEN_DEVICE_TARGET: &str = "__tyrus_web_is_touch_screen_device";
pub const CREATE_INDEXED_DB_CLIENT_TARGET: &str = "__tyrus_web_create_indexed_db_client";
pub const CREATE_POINTER_LOCK_TARGET: &str = "__tyrus_web_create_pointer_lock";
pub const IS_POINTER_LOCK_ACTIVE_TARGET: &str = "__tyrus_web_is_pointer_lock_active";
pub const CREATE_IDLE_CALLBACK_TARGET: &str = "__tyrus_web_create_idle_callback";
pub const CREATE_NETWORK_BANDWIDTH_SAMPLER_TARGET: &str =
    "__tyrus_web_create_network_bandwidth_sampler";
pub const CREATE_URL_SEARCH_PARAMS_TARGET: &str = "__tyrus_web_create_url_search_params";
pub const CREATE_SCROLL_TO_OFFSET_TARGET: &str = "__tyrus_web_create_scroll_to_offset";
pub const CREATE_HIGHLIGHT_SEARCH_TARGET: &str = "__tyrus_web_create_highlight_search";
pub const CREATE_INTERSECTION_OBSERVER_RATIO_TARGET: &str =
    "__tyrus_web_create_intersection_observer_ratio";
pub const CREATE_CLIPBOARD_LISTENER_TARGET: &str = "__tyrus_web_create_clipboard_listener";
pub const CREATE_FILE_DROP_READER_TARGET: &str = "__tyrus_web_create_file_drop_reader";
pub const CREATE_BEFORE_UNLOAD_PROMPT_TARGET: &str = "__tyrus_web_create_before_unload_prompt";
pub const IS_ONLINE_CONNECTION_TARGET: &str = "__tyrus_web_is_online_connection";
pub const CREATE_FONT_LOADER_TARGET: &str = "__tyrus_web_create_font_loader";
pub const IS_FONT_AVAILABLE_TARGET: &str = "__tyrus_web_is_font_available";
pub const CREATE_COOKIE_STORE_TARGET: &str = "__tyrus_web_create_cookie_store";
pub const CREATE_DOM_MUTATION_WATCHER_TARGET: &str = "__tyrus_web_create_dom_mutation_watcher";
pub const GET_DEVICE_CPU_CORES_TARGET: &str = "__tyrus_web_get_device_cpu_cores";
pub const CREATE_WORKER_TASK_QUEUE_TARGET: &str = "__tyrus_web_create_worker_task_queue";
pub const CREATE_PAGE_VISIBILITY_TRACKER_TARGET: &str =
    "__tyrus_web_create_page_visibility_tracker";
pub const CREATE_SCREEN_ORIENTATION_LOCK_TARGET: &str =
    "__tyrus_web_create_screen_orientation_lock";
pub const UNLOCK_SCREEN_ORIENTATION_LOCK_TARGET: &str =
    "__tyrus_web_unlock_screen_orientation_lock";
pub const CREATE_CSS_CLASS_TOGGLE_TARGET: &str = "__tyrus_web_create_css_class_toggle";
pub const CREATE_HOVER_CARD_TARGET: &str = "__tyrus_web_create_hover_card";
pub const CREATE_LONG_PRESS_LISTENER_TARGET: &str = "__tyrus_web_create_long_press_listener";
pub const CREATE_CLICK_AWAY_LISTENER_TARGET: &str = "__tyrus_web_create_click_away_listener";
pub const CREATE_SESSION_STORAGE_STORE_TARGET: &str = "__tyrus_web_create_session_storage_store";
pub const CREATE_LOCAL_STORAGE_STORE_TARGET: &str = "__tyrus_web_create_local_storage_store";
pub const CREATE_FPS_METER_TARGET: &str = "__tyrus_web_create_fps_meter";
pub const CREATE_FOCUS_TRAP_CONTAINER_TARGET: &str = "__tyrus_web_create_focus_trap_container";
pub const CREATE_SMOOTH_SCROLL_TOP_TARGET: &str = "__tyrus_web_create_smooth_scroll_top";
pub const CREATE_SMOOTH_SCROLL_BOTTOM_TARGET: &str = "__tyrus_web_create_smooth_scroll_bottom";
pub const CREATE_DYNAMIC_FAVICON_TARGET: &str = "__tyrus_web_create_dynamic_favicon";

fn web_field(name: &str, ty: Type) -> Field {
    Field {
        name: name.to_string(),
        ty,
        readonly: true,
        optional: false,
        decorators: Vec::new(),
        span: Span::DUMMY,
    }
}

fn web_optional_field(name: &str, ty: Type) -> Field {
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

/// Fields for the `EventTarget` interface: `{ value: string, checked?: bool, name?: string }`.
pub fn event_target_fields() -> Vec<Field> {
    vec![
        web_field("value", Type::Str),
        web_optional_field("checked", Type::Bool),
        web_optional_field("name", Type::Str),
    ]
}

/// Fields for the `FormEvent` interface: `{ target: EventTarget, preventDefault?: () -> void, stopPropagation?: () -> void }`.
pub fn form_event_fields() -> Vec<Field> {
    vec![
        web_field("target", Type::Named("EventTarget".to_string())),
        web_optional_field(
            "preventDefault",
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
        ),
        web_optional_field(
            "stopPropagation",
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
        ),
    ]
}

/// Fields for the `MouseEvent` interface: `{ target: EventTarget, clientX: i32, clientY: i32, preventDefault?: () -> void, stopPropagation?: () -> void }`.
pub fn mouse_event_fields() -> Vec<Field> {
    vec![
        web_field("target", Type::Named("EventTarget".to_string())),
        web_field("clientX", Type::I32),
        web_field("clientY", Type::I32),
        web_optional_field(
            "preventDefault",
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
        ),
        web_optional_field(
            "stopPropagation",
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
        ),
    ]
}

/// Fields for the `KeyboardEvent` interface: `{ target: EventTarget, key: string, code: string, preventDefault?: () -> void, stopPropagation?: () -> void }`.
pub fn keyboard_event_fields() -> Vec<Field> {
    vec![
        web_field("target", Type::Named("EventTarget".to_string())),
        web_field("key", Type::Str),
        web_field("code", Type::Str),
        web_optional_field(
            "preventDefault",
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
        ),
        web_optional_field(
            "stopPropagation",
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
        ),
    ]
}

/// Fields for the `DragEvent` interface: `{ clientX: i32, clientY: i32 }`.
pub fn drag_event_fields() -> Vec<Field> {
    vec![
        web_field("clientX", Type::I32),
        web_field("clientY", Type::I32),
    ]
}

/// Fields for the `TouchEvent` interface: `{ touchesCount: i32 }`.
pub fn touch_event_fields() -> Vec<Field> {
    vec![web_field("touchesCount", Type::I32)]
}

/// Fields for the `FocusEvent` interface: `{ isFocused: bool }`.
pub fn focus_event_fields() -> Vec<Field> {
    vec![web_field("isFocused", Type::Bool)]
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

/// The `signal` function type.
///
/// Signature: `signal<T>(initial: T) -> [T, (value: T) -> void]`
///
/// The compiler desugars the destructuring:
///   `const [count, setCount] = signal(0);`
/// so that `count` is typed `Signal<i32>` (direct reads auto-subscribe)
/// and `setCount` is typed `(i32) -> void`.
///
/// At the type-system level, `signal` returns a tuple `[Signal<T>, SetSignal<T>]`.
/// During code generation the compiler lowers reads of a `Signal<T>` binding
/// to `SIGNAL_GET_TARGET` calls and writes (including `count++`) to
/// `SIGNAL_SET_TARGET` calls.
fn signal_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![Type::Generic("T".to_string())],
        ret: Box::new(Type::Tuple(vec![
            Type::Generic("T".to_string()),
            Type::Function {
                params: vec![Type::Generic("T".to_string())],
                ret: Box::new(Type::Void),
            },
        ])),
    }
}

/// The `setSignalValue` function type: `<T>(setter: (T) -> void, value: T) -> void`.
fn set_signal_value_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![
            Type::Function {
                params: vec![Type::Generic("T".to_string())],
                ret: Box::new(Type::Void),
            },
            Type::Generic("T".to_string()),
        ],
        ret: Box::new(Type::Void),
    }
}

/// The `computed` function type.
///
/// Signature: `computed<T>(fn: () -> T) -> T`
fn computed_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Generic("T".to_string())),
        }],
        ret: Box::new(Type::Generic("T".to_string())),
    }
}

/// The `effect` function type.
///
/// Signature: `effect<T>(fn: () -> T) -> void`
fn effect_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Generic("T".to_string())),
        }],
        ret: Box::new(Type::Void),
    }
}

/// The `onMount` function type.
///
/// Signature: `onMount<T>(fn: () -> T) -> void`
fn on_mount_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Generic("T".to_string())),
        }],
        ret: Box::new(Type::Void),
    }
}

/// The `onCleanup` function type.
///
/// Signature: `onCleanup(fn: () -> void) -> void`
fn on_cleanup_type() -> Type {
    Type::Function {
        params: vec![Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }],
        ret: Box::new(Type::Void),
    }
}

/// The `mount` function type.
///
/// Signature: `mount(selector: string, root: VNode) -> (() -> void)`
fn mount_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Named("VNode".to_string())],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// The `rawHtml` function type.
///
/// Signature: `rawHtml(html: string) -> VNode`
///
/// Bypasses the auto-escaping that the compiler applies to `{expr}` in
/// HTML templates. The caller is responsible for ensuring the content is
/// safe; the name itself signals the danger.
fn raw_html_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Named("VNode".to_string())),
    }
}

/// The `createElement` function type (internal, used by the compiler).
///
/// Signature: `createElement(tag: string, props: any, ...children: VNode[]) -> VNode`
fn create_element_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Unknown,
            Type::Array(Box::new(Type::Named("VNode".to_string()))),
        ],
        ret: Box::new(Type::Named("VNode".to_string())),
    }
}

/// The `createText` function type (internal, used by the compiler).
///
/// Signature: `createText(value: string) -> VNode`
fn create_text_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Named("VNode".to_string())),
    }
}

/// The `createFragment` function type (internal, used by the compiler).
///
/// Signature: `createFragment(...children: VNode[]) -> VNode`
fn create_fragment_type() -> Type {
    Type::Function {
        params: vec![Type::Array(Box::new(Type::Named("VNode".to_string())))],
        ret: Box::new(Type::Named("VNode".to_string())),
    }
}

/// A generic component function type: `(props: unknown) -> VNode`.
fn component_type() -> Type {
    Type::Function {
        params: vec![Type::Unknown],
        ret: Box::new(Type::Named("VNode".to_string())),
    }
}

/// An optional or parameterless component function type: `() -> VNode`.
fn optional_component_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Named("VNode".to_string())),
    }
}

/// The `navigate` function type: `(to: string) -> void`.
fn navigate_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// The `params` (and alias `useParams`) function type: `() -> unknown`.
fn params_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Unknown),
    }
}

/// The `location` (and alias `useLocation`) function type: `() -> unknown`.
fn location_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Unknown),
    }
}

/// The `loadWasm` function type.
///
/// Signature: `loadWasm<T>(url: string) -> Promise<T>`
fn load_wasm_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![Type::Str],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Generic("T".to_string())],
        }),
    }
}

/// The `setInterval` and `setTimeout` function type: `(fn: () -> void, ms: i32) -> i32`.
fn timer_schedule_type() -> Type {
    Type::Function {
        params: vec![
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
            Type::I32,
        ],
        ret: Box::new(Type::I32),
    }
}

/// The `clearInterval` and `clearTimeout` function type: `(id: i32) -> void`.
fn timer_clear_type() -> Type {
    Type::Function {
        params: vec![Type::I32],
        ret: Box::new(Type::Void),
    }
}

/// The `setTitle` function type: `(title: string) -> void`.
fn set_title_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// Fields for the `RouteProps` interface: `{ path: string, component?: unknown, element?: unknown, params?: unknown }`.
pub fn route_props_fields() -> Vec<Field> {
    vec![
        web_field("path", Type::Str),
        web_optional_field("component", Type::Unknown),
        web_optional_field("element", Type::Unknown),
        web_optional_field("params", Type::Unknown),
    ]
}

/// Fields for the `LinkProps` interface, including attributes forwarded to the anchor.
pub fn link_props_fields() -> Vec<Field> {
    vec![
        web_field("to", Type::Str),
        web_optional_field("class", Type::Str),
        web_optional_field("className", Type::Str),
        web_optional_field("id", Type::Str),
        web_optional_field("title", Type::Str),
        web_optional_field("target", Type::Str),
        web_optional_field("rel", Type::Str),
        web_optional_field("download", Type::Union(vec![Type::Str, Type::Bool])),
        web_optional_field("aria-label", Type::Str),
        web_optional_field("onClick", Type::Unknown),
        web_optional_field("prefetch", Type::Bool),
    ]
}

/// Fields for the `NavLinkProps` interface, including active state and forwarded anchor attributes.
pub fn nav_link_props_fields() -> Vec<Field> {
    vec![
        web_field("to", Type::Str),
        web_optional_field("class", Type::Str),
        web_optional_field("className", Type::Str),
        web_optional_field("activeClass", Type::Str),
        web_optional_field("exact", Type::Bool),
        web_optional_field("id", Type::Str),
        web_optional_field("title", Type::Str),
        web_optional_field("target", Type::Str),
        web_optional_field("rel", Type::Str),
        web_optional_field("download", Type::Union(vec![Type::Str, Type::Bool])),
        web_optional_field("aria-label", Type::Str),
        web_optional_field("aria-current", Type::Str),
        web_optional_field("onClick", Type::Unknown),
        web_optional_field("prefetch", Type::Bool),
    ]
}

/// Fields for the `ShowProps` interface: `{ when: boolean, fallback?: unknown }`.
pub fn show_props_fields() -> Vec<Field> {
    vec![
        web_field("when", Type::Bool),
        web_optional_field("fallback", Type::Unknown),
    ]
}

/// Fields for the `ForProps` interface: `{ each: unknown, fallback?: unknown, keyBy?: string }`.
pub fn for_props_fields() -> Vec<Field> {
    vec![
        web_field("each", Type::Unknown),
        web_optional_field("fallback", Type::Unknown),
        web_optional_field("keyBy", Type::Str),
    ]
}

/// Fields for the `VirtualForProps` interface: fixed-height, keyed list virtualization.
pub fn virtual_for_props_fields() -> Vec<Field> {
    vec![
        web_field("each", Type::Unknown),
        web_field("itemHeight", Type::I32),
        web_field("height", Type::I32),
        web_field("keyBy", Type::Str),
        web_optional_field("overscan", Type::I32),
        web_optional_field("fallback", Type::Unknown),
        web_optional_field("className", Type::Str),
        web_optional_field("aria-label", Type::Str),
    ]
}

/// Fields for the `SwitchProps` interface: `{ fallback?: unknown }`.
pub fn switch_props_fields() -> Vec<Field> {
    vec![web_optional_field("fallback", Type::Unknown)]
}

/// Fields for the `MatchProps` interface: `{ when: boolean }`.
pub fn match_props_fields() -> Vec<Field> {
    vec![web_field("when", Type::Bool)]
}

/// Fields for the `ErrorBoundaryProps` interface: `{ fallback?: unknown }`.
pub fn error_boundary_props_fields() -> Vec<Field> {
    vec![web_optional_field("fallback", Type::Unknown)]
}

/// Fields for the `SuspenseProps` interface: `{ fallback?: unknown }`.
pub fn suspense_props_fields() -> Vec<Field> {
    vec![web_optional_field("fallback", Type::Unknown)]
}

/// Fields for the `PortalProps` interface: `{ mount?: unknown }`.
pub fn portal_props_fields() -> Vec<Field> {
    vec![web_optional_field("mount", Type::Unknown)]
}

/// Fields for the `DynamicProps` interface: `{ component: unknown }`.
pub fn dynamic_props_fields() -> Vec<Field> {
    vec![web_field("component", Type::Unknown)]
}

/// The `createRoot` function type: `<T>(fn: (dispose: () => void) => T) -> T`.
fn create_root_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![Type::Function {
            params: vec![Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            }],
            ret: Box::new(Type::Generic("T".to_string())),
        }],
        ret: Box::new(Type::Generic("T".to_string())),
    }
}

/// The `resource` function type: `<T>(fetcher: (signal: unknown) => Promise<T>) -> [T, () => void]`.
fn resource_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![Type::Function {
            params: vec![Type::Unknown],
            ret: Box::new(Type::Apply {
                name: "Promise".to_string(),
                args: vec![Type::Generic("T".to_string())],
            }),
        }],
        ret: Box::new(Type::Tuple(vec![
            Type::Apply {
                name: "__TyrusWebResource".to_string(),
                args: vec![Type::Generic("T".to_string())],
            },
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
        ])),
    }
}

/// The `fetchJson` function type: `<T>(url: string, signal?: unknown) -> Promise<Result<T, WebError>>`.
fn fetch_json_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![Type::Str, Type::Optional(Box::new(Type::Unknown))],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Result {
                success: Box::new(Type::Generic("T".to_string())),
                error: Box::new(Type::Named("WebError".to_string())),
            }],
        }),
    }
}

/// The `postJson` function type: `<T>(url: string, body: unknown, signal?: unknown) -> Promise<Result<T, WebError>>`.
fn post_json_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![
            Type::Str,
            Type::Unknown,
            Type::Optional(Box::new(Type::Unknown)),
        ],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Result {
                success: Box::new(Type::Generic("T".to_string())),
                error: Box::new(Type::Named("WebError".to_string())),
            }],
        }),
    }
}

/// The `batch` function type: `<T>(fn: () -> T) -> T`.
fn batch_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Generic("T".to_string())),
        }],
        ret: Box::new(Type::Generic("T".to_string())),
    }
}

/// The `untrack` function type: `<T>(fn: () -> T) -> T`.
fn untrack_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Generic("T".to_string())),
        }],
        ret: Box::new(Type::Generic("T".to_string())),
    }
}

/// The `getStorageItem` function type: `(key: string) -> string?`.
fn get_storage_item_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Optional(Box::new(Type::Str))),
    }
}

/// The `setStorageItem` function type: `(key: string, value: string) -> void`.
fn set_storage_item_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// The `removeStorageItem` function type: `(key: string) -> void`.
fn remove_storage_item_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// The `clearStorage` function type: `() -> void`.
fn clear_storage_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Void),
    }
}

/// The `clipboardWriteText` function type: `(text: string) -> Promise<void>`.
fn clipboard_write_text_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Void],
        }),
    }
}

/// The `clipboardReadText` function type: `() -> Promise<string>`.
fn clipboard_read_text_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Str],
        }),
    }
}

/// The `requestAnimationFrame` function type: `(fn: () => void) -> i32`.
fn request_animation_frame_type() -> Type {
    Type::Function {
        params: vec![Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }],
        ret: Box::new(Type::I32),
    }
}

/// The `performanceNow` function type: `() -> f64`.
fn performance_now_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::F64),
    }
}

/// The `scrollTo` and `scrollBy` function type: `(x: i32, y: i32) -> void`.
fn scroll_coord_type() -> Type {
    Type::Function {
        params: vec![Type::I32, Type::I32],
        ret: Box::new(Type::Void),
    }
}

/// The `isOnline` function type: `() -> bool`.
fn is_online_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Bool),
    }
}

/// The `vibrate` function type: `(durationMs: i32) -> bool`.
fn vibrate_type() -> Type {
    Type::Function {
        params: vec![Type::I32],
        ret: Box::new(Type::Bool),
    }
}

/// The `prefersColorScheme` function type: `() -> string`.
fn prefers_color_scheme_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Str),
    }
}

/// The `prefersReducedMotion` function type: `() -> bool`.
fn prefers_reduced_motion_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Bool),
    }
}

/// The `setCssVariable` function type: `(name: string, value: string) -> void`.
fn set_css_variable_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// The `getCssVariable` function type: `(name: string) -> string`.
fn get_css_variable_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Str),
    }
}

/// The `requestFullscreen` and `exitFullscreen` function type: `() -> Promise<void>`.
fn async_fullscreen_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Void],
        }),
    }
}

/// The `isFullscreen` function type: `() -> bool`.
fn is_fullscreen_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Bool),
    }
}

/// The `requestIdleCallback` function type: `(fn: () => void) -> i32`.
fn request_idle_callback_type() -> Type {
    Type::Function {
        params: vec![Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }],
        ret: Box::new(Type::I32),
    }
}

/// The `cancelIdleCallback` function type: `(id: i32) -> void`.
fn cancel_idle_callback_type() -> Type {
    Type::Function {
        params: vec![Type::I32],
        ret: Box::new(Type::Void),
    }
}

/// The `speak` function type: `(text: string) -> void`.
fn speak_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// The `cancelSpeech` function type: `() -> void`.
fn cancel_speech_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Void),
    }
}

/// The `share` function type: `(title: string, text: string, url: string) -> Promise<void>`.
fn share_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str, Type::Str],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Void],
        }),
    }
}

/// The `canShare` function type: `() -> bool`.
fn can_share_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Bool),
    }
}

/// The `requestNotificationPermission` function type: `() -> Promise<string>`.
fn request_notification_permission_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Str],
        }),
    }
}

/// The `showNotification` function type: `(title: string, body: string) -> void`.
fn show_notification_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// The `setAppBadge` function type: `(count: i32) -> Promise<void>`.
fn set_app_badge_type() -> Type {
    Type::Function {
        params: vec![Type::I32],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Void],
        }),
    }
}

/// The `clearAppBadge` function type: `() -> Promise<void>`.
fn clear_app_badge_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Void],
        }),
    }
}

/// The `windowWidth`, `windowHeight`, `windowScrollX`, and `windowScrollY` function type: `() -> i32`.
fn window_dim_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::I32),
    }
}

/// The `getCurrentPosition` function type: `() -> Promise<GeoPosition>`.
fn get_current_position_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Named("GeoPosition".to_string())],
        }),
    }
}

/// The `getBattery` function type: `() -> Promise<BatteryInfo>`.
fn get_battery_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Named("BatteryInfo".to_string())],
        }),
    }
}

/// The `requestWakeLock` function type: `() -> Promise<bool>`.
fn request_wake_lock_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Bool],
        }),
    }
}

/// The `releaseWakeLock` function type: `() -> Promise<void>`.
fn release_wake_lock_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Void],
        }),
    }
}

/// The `broadcastPost` function type: `(channel: string, message: string) -> void`.
fn broadcast_post_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// The `broadcastSubscribe` function type: `(channel: string, handler: (message: string) => void) -> () => void`.
fn broadcast_subscribe_type() -> Type {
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

/// The `registerServiceWorker` function type: `(scriptUrl: string) -> Promise<bool>`.
fn register_service_worker_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Bool],
        }),
    }
}

/// The `unregisterServiceWorker` function type: `() -> Promise<bool>`.
fn unregister_service_worker_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Bool],
        }),
    }
}

/// The `announce` function type: `(message: string) -> void`.
fn announce_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// The `createIntersectionObserver` function type: `(targetSelector: string, callback: (isIntersecting: bool) => void) -> () => void`.
fn create_intersection_observer_type() -> Type {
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

/// The `createResizeObserver` function type: `(targetSelector: string, callback: (width: i32, height: i32) => void) -> () => void`.
fn create_resize_observer_type() -> Type {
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

/// The `getScreenInfo` function type: `() -> ScreenInfo`.
fn get_screen_info_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Named("ScreenInfo".to_string())),
    }
}

/// The `getNetworkInfo` function type: `() -> NetworkInfo`.
fn get_network_info_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Named("NetworkInfo".to_string())),
    }
}

/// The `getUserAgent` and `getLanguage` function type: `() -> string`.
fn browser_str_getter_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Str),
    }
}

/// The `isDocumentVisible` and `isDocumentFocused` function type: `() -> bool`.
fn browser_bool_getter_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Bool),
    }
}

/// The `historyBack`, `historyForward`, `reloadPage`, and `printPage` function type: `() -> void`.
fn void_no_arg_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Void),
    }
}

/// The `historyGo` function type: `(delta: i32) -> void`.
fn history_go_type() -> Type {
    Type::Function {
        params: vec![Type::I32],
        ret: Box::new(Type::Void),
    }
}

/// The `focus` and `blur` function type: `(selector: string) -> void`.
fn element_selector_action_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// The `downloadFile` function type: `(filename: string, content: string, mimeType: string) -> void`.
fn download_file_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str, Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// The `beep` function type: `(freq: f64, durationMs: f64) -> void`.
fn beep_type() -> Type {
    Type::Function {
        params: vec![Type::F64, Type::F64],
        ret: Box::new(Type::Void),
    }
}

/// The `onShortcut` function type: `(keyCombo: string, handler: () => void) -> () => void`.
fn on_shortcut_type() -> Type {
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

/// The `idbSet` function type: `(key: string, value: string) -> Promise<bool>`.
fn idb_set_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Bool],
        }),
    }
}

/// The `idbGet` function type: `(key: string) -> Promise<string>`.
fn idb_get_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Str],
        }),
    }
}

/// The `idbDelete` function type: `(key: string) -> Promise<bool>`.
fn idb_delete_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Bool],
        }),
    }
}

/// The `idbClear` function type: `() -> Promise<bool>`.
fn idb_clear_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Bool],
        }),
    }
}

/// The `watchPosition` function type: `(callback: (pos: GeoPosition) => void) -> i32`.
fn watch_position_type() -> Type {
    Type::Function {
        params: vec![Type::Function {
            params: vec![Type::Named("GeoPosition".to_string())],
            ret: Box::new(Type::Void),
        }],
        ret: Box::new(Type::I32),
    }
}

/// The `clearWatch` function type: `(id: i32) -> void`.
fn clear_watch_type() -> Type {
    Type::Function {
        params: vec![Type::I32],
        ret: Box::new(Type::Void),
    }
}

/// The `createWebSocket` function type: `(url: string, onMessage: (msg: string) => void) -> (data: string) => void`.
fn create_websocket_type() -> Type {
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

/// The `createEventSource` function type: `(url: string, onMessage: (msg: string) => void) -> () => void`.
fn create_event_source_type() -> Type {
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

/// The `createWorker` function type: `(scriptUrl: string, onMessage: (msg: string) => void) -> (msg: string) => void`.
fn create_worker_type() -> Type {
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

/// The `createMutationObserver` function type: `(selector: string, callback: () => void) -> () => void`.
fn create_mutation_observer_type() -> Type {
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

/// The `getUserMedia` function type: `(video: bool, audio: bool) -> Promise<bool>`.
fn get_user_media_type() -> Type {
    Type::Function {
        params: vec![Type::Bool, Type::Bool],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Bool],
        }),
    }
}

/// The `getDisplayMedia` function type: `() -> Promise<bool>`.
fn get_display_media_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Bool],
        }),
    }
}

/// The `cachePut` function type: `(cacheName: string, url: string, content: string) -> Promise<bool>`.
fn cache_put_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str, Type::Str],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Bool],
        }),
    }
}

/// The `cacheMatch` function type: `(cacheName: string, url: string) -> Promise<string>`.
fn cache_match_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Str],
        }),
    }
}

/// The `cacheDelete` function type: `(cacheName: string, url: string) -> Promise<bool>`.
fn cache_delete_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Bool],
        }),
    }
}

/// The `createContext` function type: `<T>(defaultValue: T) -> [() => T, (value: T) => void]`.
fn create_context_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![Type::Generic("T".to_string())],
        ret: Box::new(Type::Tuple(vec![
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Generic("T".to_string())),
            },
            Type::Function {
                params: vec![Type::Generic("T".to_string())],
                ret: Box::new(Type::Void),
            },
        ])),
    }
}

/// The `createStore` function type: `<T>(initial: T) -> [T, (value: T) => void]`.
fn create_store_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: Some(Type::Union(vec![
                Type::Object(Vec::new()),
                Type::Array(Box::new(Type::Unknown)),
            ])),
        }],
        params: vec![Type::Generic("T".to_string())],
        ret: Box::new(Type::Tuple(vec![
            Type::Generic("T".to_string()),
            Type::Function {
                params: vec![Type::Generic("T".to_string())],
                ret: Box::new(Type::Void),
            },
        ])),
    }
}

/// The `windowSize` and `windowScroll` function type: `() -> [() => i32, () => i32]`.
fn window_pair_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Tuple(vec![
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::I32),
            },
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::I32),
            },
        ])),
    }
}

/// The `inViewport` function type: `(selector: string) -> () => bool`.
fn in_viewport_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Bool),
        }),
    }
}

/// The `scrollIntoView` function type: `(selector: string, smooth?: bool) -> void`.
fn scroll_into_view_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Optional(Box::new(Type::Bool))],
        ret: Box::new(Type::Void),
    }
}

/// The `cryptoRandomUUID` function type: `() -> string`.
fn crypto_random_uuid_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Str),
    }
}

/// The `queryPermission` function type: `(name: string) -> Promise<string>`.
fn query_permission_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Str],
        }),
    }
}

/// The `deviceOrientation` function type: `(callback: (alpha: f64, beta: f64, gamma: f64) => void) -> () => void`.
fn device_orientation_type() -> Type {
    Type::Function {
        params: vec![Type::Function {
            params: vec![Type::F64, Type::F64, Type::F64],
            ret: Box::new(Type::Void),
        }],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// The `deviceMotion` function type: `(callback: (accelX: f64, accelY: f64, accelZ: f64) => void) -> () => void`.
fn device_motion_type() -> Type {
    Type::Function {
        params: vec![Type::Function {
            params: vec![Type::F64, Type::F64, Type::F64],
            ret: Box::new(Type::Void),
        }],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// The `getSearchParam` function type: `(name: string) -> string?`.
fn get_search_param_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Optional(Box::new(Type::Str))),
    }
}

/// The `setSearchParam` function type: `(name: string, value: string) -> void`.
fn set_search_param_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// The `getHash` function type: `() -> string`.
fn get_hash_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Str),
    }
}

/// The `setHash` function type: `(hash: string) -> void`.
fn set_hash_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// The `measureText` function type: `(text: string, font: string) -> f64`.
fn measure_text_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(Type::F64),
    }
}

/// The `fetchText` function type: `(url: string, signal?: unknown) -> Promise<Result<string, WebError>>`.
fn fetch_text_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Optional(Box::new(Type::Unknown))],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Result {
                success: Box::new(Type::Str),
                error: Box::new(Type::Named("WebError".to_string())),
            }],
        }),
    }
}

/// The `base64Encode`, `base64Decode`, `encodeUri`, and `decodeUri` function type: `(s: string) -> string`.
fn string_transform_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Str),
    }
}

/// The `createBlobUrl` and `canvasToDataUrl` function type: `(first: string, mimeType?: string) -> string`.
fn str_opt_str_to_str_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Str),
    }
}

/// The `revokeBlobUrl` and `resetForm` function type: `(str: string) -> void`.
fn str_to_void_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// The `onVisibilityChange` and `onOnlineChange` function type: `(callback: (status: bool) => void) -> () => void`.
fn on_bool_change_type() -> Type {
    Type::Function {
        params: vec![Type::Function {
            params: vec![Type::Bool],
            ret: Box::new(Type::Void),
        }],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// The `getSelectionText` function type: `() -> string`.
fn get_selection_text_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Str),
    }
}

/// The `clearSelection` function type: `() -> void`.
fn clear_selection_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Void),
    }
}

/// The `getHardwareConcurrency` function type: `() -> i32`.
fn get_hardware_concurrency_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::I32),
    }
}

/// The `getDeviceMemory` function type: `() -> f64`.
fn get_device_memory_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::F64),
    }
}

/// The `supportsCss` function type: `(property: string, value: string) -> bool`.
fn supports_css_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(Type::Bool),
    }
}

/// The `getStorageEstimate` function type: `() -> Promise<StorageEstimate>`.
fn get_storage_estimate_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Named("StorageEstimate".to_string())],
        }),
    }
}

/// The `isStoragePersisted` and `requestStoragePersistence` function type: `() -> Promise<bool>`.
fn async_bool_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Bool],
        }),
    }
}

/// The `getElementRect` function type: `(selector: string) -> DomRect`.
fn get_element_rect_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Named("DomRect".to_string())),
    }
}

/// The `animateElement` function type: `(selector: string, keyframesJson: string, optionsJson?: string) -> () => void`.
fn animate_element_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// The `getSpeechVoices` function type: `() -> string[]`.
fn get_speech_voices_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Array(Box::new(Type::Str))),
    }
}

/// The `getScreenOrientation` function type: `() -> string`.
fn get_screen_orientation_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Str),
    }
}

/// The `lockScreenOrientation` and `copyToClipboard` function type: `(arg: string) -> Promise<bool>`.
fn str_to_promise_bool_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Bool],
        }),
    }
}

/// The `unlockScreenOrientation` function type: `() -> void`.
fn unlock_screen_orientation_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Void),
    }
}

/// The `readFromClipboard` function type: `() -> Promise<string>`.
fn read_from_clipboard_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Str],
        }),
    }
}

/// The `transition` function type: `() -> [() => bool, (fn: () => unknown) => Promise<void>]`.
fn transition_type() -> Type {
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
fn start_transition_type() -> Type {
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
fn render_to_string_type() -> Type {
    Type::Function {
        params: vec![Type::Named("VNode".to_string())],
        ret: Box::new(Type::Str),
    }
}

/// The `watch` function type: `<T>(accessor: () => T, callback: (current: T, prev: T) => void) -> () => void`.
fn watch_type() -> Type {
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
fn create_previous_type() -> Type {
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
fn two_str_to_void_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// Helper for `(s1: string, s2: string) -> bool`.
fn two_str_to_bool_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(Type::Bool),
    }
}

/// Helper for `(s: string) -> string`.
fn str_to_str_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Str),
    }
}

/// Helper for `(s1: string, s2: string) -> string?`.
fn two_str_to_opt_str_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(Type::Optional(Box::new(Type::Str))),
    }
}

/// Helper for `(s1: string, s2: string, s3: string) -> void`.
fn three_str_to_void_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str, Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// Helper for `(s1: string, s2: string) -> string`.
fn two_str_to_str_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(Type::Str),
    }
}

/// The `playTone` function type: `(freq: f64, durationMs: f64, typeName?: string) -> void`.
fn play_tone_type() -> Type {
    Type::Function {
        params: vec![Type::F64, Type::F64, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Void),
    }
}

/// The `performanceMeasure` function type: `(measureName: string, startMark?: string, endMark?: string) -> f64`.
fn perf_measure_type() -> Type {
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
fn opt_str_to_void_type() -> Type {
    Type::Function {
        params: vec![Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Void),
    }
}

/// The `calculateVirtualWindow` function type:
/// `(totalItems: i32, itemHeight: i32, viewportHeight: i32, scrollTop: i32, overscan?: i32) -> VirtualWindow`.
fn calculate_virtual_window_type() -> Type {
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

/// Helper for `(s1: string, s2: string) -> Promise<string>`.
fn two_str_to_promise_str_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Str],
        }),
    }
}

/// Helper for `(n: i32) -> string`.
fn i32_to_str_type() -> Type {
    Type::Function {
        params: vec![Type::I32],
        ret: Box::new(Type::Str),
    }
}

/// Helper for `(val: f64, opt1?: string, opt2?: string) -> string`.
fn f64_two_opt_str_to_str_type() -> Type {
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
fn f64_str_opt_str_to_str_type() -> Type {
    Type::Function {
        params: vec![Type::F64, Type::Str, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Str),
    }
}

/// Helper for `() -> Promise<string[]>`.
fn promise_str_array_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Array(Box::new(Type::Str))],
        }),
    }
}

/// Helper for `() -> Promise<i32>`.
fn promise_i32_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::I32],
        }),
    }
}

/// Helper for `(data: string, format?: string) -> Promise<string>`.
fn str_opt_str_to_promise_str_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Str],
        }),
    }
}

/// Helper for `(selector: string, behavior?: string) -> void`.
fn str_opt_str_to_void_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Void),
    }
}

/// Helper for `(ms: i32) -> Promise<void>`.
fn i32_to_promise_void_type() -> Type {
    Type::Function {
        params: vec![Type::I32],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Void],
        }),
    }
}

/// Helper for `(url: string) -> Promise<void>`.
fn str_to_promise_void_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Void],
        }),
    }
}

/// Helper for `(selector: string, handler: () => void) -> () => void`.
fn on_click_outside_type() -> Type {
    on_shortcut_type()
}

/// Helper for `(selector: string, onEnter: () => void, onLeave: () => void) -> () => void`.
fn on_hover_type() -> Type {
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
fn infinite_scroll_type() -> Type {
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
fn str_to_bool_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Bool),
    }
}

/// Helper for `(val: string, maxLen: i32, suffix?: string) -> string`.
fn truncate_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::I32, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Str),
    }
}

/// Helper for `(r: i32, g: i32, b: i32) -> string`.
fn three_i32_to_str_type() -> Type {
    Type::Function {
        params: vec![Type::I32, Type::I32, Type::I32],
        ret: Box::new(Type::Str),
    }
}

/// Helper for `(val: string, percent: i32) -> string`.
fn str_i32_to_str_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::I32],
        ret: Box::new(Type::Str),
    }
}

/// Helper for `(content: string, filename: string, mimeType?: string) -> void`.
fn download_blob_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Void),
    }
}

/// Helper for `(selector: string, x: i32, y: i32, behavior?: string) -> void`.
fn set_element_scroll_type() -> Type {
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
fn spring_type() -> Type {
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
fn tween_type() -> Type {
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
fn draggable_type() -> Type {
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
fn swipe_type() -> Type {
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
fn focus_trap_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(refSelector: string, floatSelector: string, placement?: string) -> void`.
fn floating_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Void),
    }
}

/// Helper for `(fftSize?: i32) -> string`.
fn audio_frequency_type() -> Type {
    Type::Function {
        params: vec![Type::Optional(Box::new(Type::I32))],
        ret: Box::new(Type::Str),
    }
}

/// Helper for `(selector: string, onScale: (scale: f64) -> void) -> () -> void`.
fn pinch_zoom_type() -> Type {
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
fn hotkeys_type() -> Type {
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
fn fps_type() -> Type {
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
fn idle_timer_type() -> Type {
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
fn long_press_type() -> Type {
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
fn page_leave_type() -> Type {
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
fn sound_type() -> Type {
    Type::Function {
        params: vec![Type::F64, Type::F64, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Void),
    }
}

/// Helper for `createSignalHistory<T>(initial: T, capacity?: i32) -> [T, (T) -> void, () -> void, () -> void, () -> bool, () -> bool]`.
fn signal_history_type() -> Type {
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
fn tilt_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Optional(Box::new(Type::F64))],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(selector: string, color?: string) -> () => void`.
fn ripple_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(freq: f64, waveType?: string) -> (newFreq: f64) => void`.
fn audio_oscillator_type() -> Type {
    Type::Function {
        params: vec![Type::F64, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Function {
            params: vec![Type::F64],
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(selector: string, url: string, delayMs?: i32) -> () => void`.
fn prefetch_hover_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str, Type::Optional(Box::new(Type::I32))],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(componentName: string, onSample: (metricJson: string) => void) -> () => void`.
fn interaction_telemetry_type() -> Type {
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

/// Helper for `(canvasSelector: string, mimeType?: string) -> (action: string) => Promise<string>`.
fn canvas_recorder_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Apply {
                name: "Promise".to_string(),
                args: vec![Type::Str],
            }),
        }),
    }
}

/// Helper for `(baseIntervalMs: i32, onTick: () => void) -> () => void`.
fn adaptive_rate_type() -> Type {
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
fn synced_store_type() -> Type {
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
fn scroll_progress_type() -> Type {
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
fn create_machine_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Str),
        }),
    }
}

/// Helper for `(initialValuesJson: string) -> (action: string, payload?: string) => string`.
fn create_form_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Function {
            params: vec![Type::Str, Type::Optional(Box::new(Type::Str))],
            ret: Box::new(Type::Str),
        }),
    }
}

/// Helper for `(ruleName: string, param?: string) -> (val: string) => string`.
fn create_field_validator_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Str),
        }),
    }
}

/// Helper for `(containerSelector: string, onReorder: (from: i32, to: i32) => void) -> () => void`.
fn create_sortable_list_type() -> Type {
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
fn create_keyframe_animation_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(containerSelector: string, optionsJson?: string) -> () => void`.
fn create_pan_zoom_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(configJson: string, onIceCandidate: (c: string) => void, onTrack: (t: string) => void) -> (action: string, payload?: string) => Promise<string>`.
fn create_peer_connection_type() -> Type {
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
            ret: Box::new(Type::Apply {
                name: "Promise".to_string(),
                args: vec![Type::Str],
            }),
        }),
    }
}

/// Helper for `() -> f64`.
fn browser_f64_getter_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::F64),
    }
}

/// Helper for `(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64`.
fn calculate_geo_distance_type() -> Type {
    Type::Function {
        params: vec![Type::F64, Type::F64, Type::F64, Type::F64],
        ret: Box::new(Type::F64),
    }
}

/// Helper for `(selector: string, onFiles: (manifestJson: string) => void) -> () => void`.
fn create_file_drop_zone_type() -> Type {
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

/// Helper for `(blobData: string, mimeType: string) -> Promise<bool>`.
fn clipboard_write_blob_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Bool],
        }),
    }
}

/// Helper for `(videoSelector: string) -> string`.
fn take_photo_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Str),
    }
}

/// Helper for `(streamSelector?: string) -> f64`.
fn get_audio_input_volume_type() -> Type {
    Type::Function {
        params: vec![Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::F64),
    }
}

/// Helper for `() -> Promise<i32>`.
fn get_display_refresh_rate_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::I32],
        }),
    }
}

/// Helper for `(dataUrl: string, maxW: i32, maxH: i32, quality?: f64) -> Promise<string>`.
fn resize_image_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::I32,
            Type::I32,
            Type::Optional(Box::new(Type::F64)),
        ],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Str],
        }),
    }
}

/// Helper for `(dataUrl: string, x: i32, y: i32, w: i32, h: i32) -> Promise<string>`.
fn crop_image_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::I32, Type::I32, Type::I32, Type::I32],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Str],
        }),
    }
}

/// Helper for `(selector: string, onResize: (w: f64, h: f64) => void) -> () => void`.
fn observe_element_size_type() -> Type {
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
fn observe_element_visibility_type() -> Type {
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
fn create_virtual_list_type() -> Type {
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
fn create_lazy_image_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(workerScriptUrl: string, poolSize?: i32) -> (taskPayload: string) => Promise<string>`.
fn create_worker_pool_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Optional(Box::new(Type::I32))],
        ret: Box::new(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Apply {
                name: "Promise".to_string(),
                args: vec![Type::Str],
            }),
        }),
    }
}

/// Helper for `(lang: string, onResult: (text: string, isFinal: bool) => void) -> (cmd: string) => void`.
fn create_speech_recognizer_type() -> Type {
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
fn speak_text_type() -> Type {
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
fn create_spatial_audio_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::F64, Type::F64, Type::F64],
        ret: Box::new(Type::Function {
            params: vec![Type::F64, Type::F64, Type::F64],
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(gamepadIndex?: i32) -> () => string`.
fn create_gamepad_type() -> Type {
    Type::Function {
        params: vec![Type::Optional(Box::new(Type::I32))],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Str),
        }),
    }
}

/// Helper for `(channelName: string, onMessage: (msg: string) => void) -> (msg: string) => void`.
fn create_broadcast_channel_type() -> Type {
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

/// Helper for `() -> Promise<string>`.
fn get_battery_status_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Str],
        }),
    }
}

/// Helper for `() -> i32`.
fn browser_i32_getter_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::I32),
    }
}

/// Helper for `() -> (message: string, politeness?: string) => void`.
fn create_a11y_announcer_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Function {
            params: vec![Type::Str, Type::Optional(Box::new(Type::Str))],
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(i32, i32, i32, i32) -> string`.
fn four_i32_to_str_type() -> Type {
    Type::Function {
        params: vec![Type::I32, Type::I32, Type::I32, Type::I32],
        ret: Box::new(Type::Str),
    }
}

/// Helper for `(string, (bool) => void) -> () => void`.
fn create_media_query_type() -> Type {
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
fn str_str_opt_str_to_void_closure_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(bool) -> Promise<bool>`.
fn bool_to_promise_bool_type() -> Type {
    Type::Function {
        params: vec![Type::Bool],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Bool],
        }),
    }
}

/// Helper for `(string, string?, string?) -> Promise<bool>`.
fn system_notification_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Optional(Box::new(Type::Str)),
            Type::Optional(Box::new(Type::Str)),
        ],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Bool],
        }),
    }
}

/// Helper for `(string, string, string?) -> void`.
fn two_str_opt_str_to_void_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Void),
    }
}

/// Helper for `(i32, (string) => void) -> (string) => void`.
fn create_str_dispatcher_type() -> Type {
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
fn create_websocket_client_type() -> Type {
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

/// Helper for `(string, string) -> (action: string, key?: string, value?: string) => Promise<string>`.
fn create_idb_client_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(Type::Function {
            params: vec![
                Type::Str,
                Type::Optional(Box::new(Type::Str)),
                Type::Optional(Box::new(Type::Str)),
            ],
            ret: Box::new(Type::Apply {
                name: "Promise".to_string(),
                args: vec![Type::Str],
            }),
        }),
    }
}

/// Helper for `(string, (f64, f64) => void) -> () => void`.
fn create_pointer_lock_type() -> Type {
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
fn create_idle_callback_type() -> Type {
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
fn create_f64_sampler_type() -> Type {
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
fn create_url_search_params_type() -> Type {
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
fn create_scroll_to_offset_type() -> Type {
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
fn create_str_f64_to_void_closure_type() -> Type {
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
fn create_audio_input_meter_type() -> Type {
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
fn create_str_closure_to_void_closure_type() -> Type {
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
fn create_file_drop_reader_type() -> Type {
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
fn create_before_unload_type() -> Type {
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
fn create_cookie_store_type() -> Type {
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
fn create_dom_mutation_watcher_type() -> Type {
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
fn create_page_visibility_tracker_type() -> Type {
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
fn two_str_bool_to_void_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str, Type::Bool],
        ret: Box::new(Type::Void),
    }
}

/// Helper for `(string, string, i32?) -> () => void`.
fn two_str_opt_i32_to_void_closure_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str, Type::Optional(Box::new(Type::I32))],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// Helper for `(string, i32, () => void) -> () => void`.
fn str_i32_closure_to_void_closure_type() -> Type {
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
fn storage_store_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(Type::Function {
            params: vec![Type::Str, Type::Optional(Box::new(Type::Str))],
            ret: Box::new(Type::Str),
        }),
    }
}

/// Helper for `((i32) => void) -> () => void`.
fn create_fps_meter_type() -> Type {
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
fn opt_bool_to_void_type() -> Type {
    Type::Function {
        params: vec![Type::Optional(Box::new(Type::Bool))],
        ret: Box::new(Type::Void),
    }
}

/// Export table for the `tyrus:web` module.
///
/// Public API:
///   - `signal<T>(initial: T) -> [Signal<T>, (T) -> void]`
///   - `computed<T>(fn: () -> T) -> Signal<T>`
///   - `effect(fn: () -> void) -> void`
///   - `mount(selector: string, root: VNode) -> void`
///   - `rawHtml(html: string) -> VNode`
///   - `sanitizeHtml(html: string) -> string`
///   - `VNode` (interface)
///   - `WebError` (interface: `{ code: string, message: string }`)
///
/// Internal (emitted by the compiler, not imported by user code):
///   - `createElement`, `createText`, `createFragment`
pub(crate) fn web_builtins() -> HashMap<String, ExportInfo> {
    let mut map = HashMap::default();
    populate_web_builtins_core(&mut map);
    populate_web_builtins_dom(&mut map);
    populate_web_builtins_components(&mut map);
    populate_web_builtins_utils(&mut map);
    populate_web_builtins_listeners(&mut map);
    populate_web_builtins_advanced(&mut map);
    map
}

fn populate_web_builtins_core(map: &mut HashMap<String, ExportInfo>) {
    map.extend([
        (
            "signal".to_string(),
            ExportInfo {
                target: SIGNAL_NEW_TARGET.to_string(),
                ty: signal_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "setSignalValue".to_string(),
            ExportInfo {
                target: SET_SIGNAL_VALUE_TARGET.to_string(),
                ty: set_signal_value_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "computed".to_string(),
            ExportInfo {
                target: COMPUTED_TARGET.to_string(),
                ty: computed_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "effect".to_string(),
            ExportInfo {
                target: EFFECT_TARGET.to_string(),
                ty: effect_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "onMount".to_string(),
            ExportInfo {
                target: ON_MOUNT_TARGET.to_string(),
                ty: on_mount_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "onCleanup".to_string(),
            ExportInfo {
                target: ON_CLEANUP_TARGET.to_string(),
                ty: on_cleanup_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "mount".to_string(),
            ExportInfo {
                target: MOUNT_TARGET.to_string(),
                ty: mount_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "rawHtml".to_string(),
            ExportInfo {
                target: RAW_HTML_TARGET.to_string(),
                ty: raw_html_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "sanitizeHtml".to_string(),
            ExportInfo {
                target: SANITIZE_HTML_TARGET.to_string(),
                ty: str_to_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "VNode".to_string(),
            ExportInfo {
                target: "VNode".to_string(),
                ty: Type::Named("VNode".to_string()),
                interface_fields: Some(vnode_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "Signal".to_string(),
            ExportInfo {
                target: "Signal".to_string(),
                ty: Type::Generic("T".to_string()),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: Some(Type::Apply {
                    name: "__TyrusWebResource".to_string(),
                    args: vec![Type::Generic("T".to_string())],
                }),
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "WebError".to_string(),
            ExportInfo {
                target: "WebError".to_string(),
                ty: Type::Named("WebError".to_string()),
                interface_fields: Some(web_error_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        // Internal functions emitted by the compiler for HTML template
        // desugaring.  User code never imports these directly.
        (
            "createElement".to_string(),
            ExportInfo {
                target: CREATE_ELEMENT_TARGET.to_string(),
                ty: create_element_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createText".to_string(),
            ExportInfo {
                target: CREATE_TEXT_TARGET.to_string(),
                ty: create_text_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createFragment".to_string(),
            ExportInfo {
                target: CREATE_FRAGMENT_TARGET.to_string(),
                ty: create_fragment_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        // SPA Declarative Router exports
        (
            "Router".to_string(),
            ExportInfo {
                target: "Router".to_string(),
                ty: component_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "Routes".to_string(),
            ExportInfo {
                target: "Routes".to_string(),
                ty: component_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "Route".to_string(),
            ExportInfo {
                target: "Route".to_string(),
                ty: component_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "Link".to_string(),
            ExportInfo {
                target: "Link".to_string(),
                ty: component_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "NavLink".to_string(),
            ExportInfo {
                target: "NavLink".to_string(),
                ty: component_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "Outlet".to_string(),
            ExportInfo {
                target: "Outlet".to_string(),
                ty: optional_component_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "navigate".to_string(),
            ExportInfo {
                target: "navigate".to_string(),
                ty: navigate_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "params".to_string(),
            ExportInfo {
                target: "params".to_string(),
                ty: params_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "location".to_string(),
            ExportInfo {
                target: "location".to_string(),
                ty: location_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "useParams".to_string(),
            ExportInfo {
                target: "useParams".to_string(),
                ty: params_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "useLocation".to_string(),
            ExportInfo {
                target: "useLocation".to_string(),
                ty: location_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "RouteProps".to_string(),
            ExportInfo {
                target: "RouteProps".to_string(),
                ty: Type::Named("RouteProps".to_string()),
                interface_fields: Some(route_props_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "LinkProps".to_string(),
            ExportInfo {
                target: "LinkProps".to_string(),
                ty: Type::Named("LinkProps".to_string()),
                interface_fields: Some(link_props_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "NavLinkProps".to_string(),
            ExportInfo {
                target: "NavLinkProps".to_string(),
                ty: Type::Named("NavLinkProps".to_string()),
                interface_fields: Some(nav_link_props_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "loadWasm".to_string(),
            ExportInfo {
                target: LOAD_WASM_TARGET.to_string(),
                ty: load_wasm_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "FormEvent".to_string(),
            ExportInfo {
                target: "FormEvent".to_string(),
                ty: Type::Named("FormEvent".to_string()),
                interface_fields: Some(form_event_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "EventTarget".to_string(),
            ExportInfo {
                target: "EventTarget".to_string(),
                ty: Type::Named("EventTarget".to_string()),
                interface_fields: Some(event_target_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "MouseEvent".to_string(),
            ExportInfo {
                target: "MouseEvent".to_string(),
                ty: Type::Named("MouseEvent".to_string()),
                interface_fields: Some(mouse_event_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "KeyboardEvent".to_string(),
            ExportInfo {
                target: "KeyboardEvent".to_string(),
                ty: Type::Named("KeyboardEvent".to_string()),
                interface_fields: Some(keyboard_event_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "setInterval".to_string(),
            ExportInfo {
                target: SET_INTERVAL_TARGET.to_string(),
                ty: timer_schedule_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "clearInterval".to_string(),
            ExportInfo {
                target: CLEAR_INTERVAL_TARGET.to_string(),
                ty: timer_clear_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "setTimeout".to_string(),
            ExportInfo {
                target: SET_TIMEOUT_TARGET.to_string(),
                ty: timer_schedule_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "clearTimeout".to_string(),
            ExportInfo {
                target: CLEAR_TIMEOUT_TARGET.to_string(),
                ty: timer_clear_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "setTitle".to_string(),
            ExportInfo {
                target: SET_TITLE_TARGET.to_string(),
                ty: set_title_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "batch".to_string(),
            ExportInfo {
                target: BATCH_TARGET.to_string(),
                ty: batch_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "Show".to_string(),
            ExportInfo {
                target: "Show".to_string(),
                ty: component_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "ShowProps".to_string(),
            ExportInfo {
                target: "ShowProps".to_string(),
                ty: Type::Named("ShowProps".to_string()),
                interface_fields: Some(show_props_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getStorageItem".to_string(),
            ExportInfo {
                target: GET_STORAGE_ITEM_TARGET.to_string(),
                ty: get_storage_item_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "setStorageItem".to_string(),
            ExportInfo {
                target: SET_STORAGE_ITEM_TARGET.to_string(),
                ty: set_storage_item_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "removeStorageItem".to_string(),
            ExportInfo {
                target: REMOVE_STORAGE_ITEM_TARGET.to_string(),
                ty: remove_storage_item_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "clearStorage".to_string(),
            ExportInfo {
                target: CLEAR_STORAGE_TARGET.to_string(),
                ty: clear_storage_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getSessionItem".to_string(),
            ExportInfo {
                target: GET_SESSION_ITEM_TARGET.to_string(),
                ty: get_storage_item_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "setSessionItem".to_string(),
            ExportInfo {
                target: SET_SESSION_ITEM_TARGET.to_string(),
                ty: set_storage_item_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "removeSessionItem".to_string(),
            ExportInfo {
                target: REMOVE_SESSION_ITEM_TARGET.to_string(),
                ty: remove_storage_item_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "clearSession".to_string(),
            ExportInfo {
                target: CLEAR_SESSION_TARGET.to_string(),
                ty: clear_storage_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "setMeta".to_string(),
            ExportInfo {
                target: SET_META_TARGET.to_string(),
                ty: set_storage_item_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getCookie".to_string(),
            ExportInfo {
                target: GET_COOKIE_TARGET.to_string(),
                ty: get_storage_item_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "setCookie".to_string(),
            ExportInfo {
                target: SET_COOKIE_TARGET.to_string(),
                ty: set_storage_item_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "removeCookie".to_string(),
            ExportInfo {
                target: REMOVE_COOKIE_TARGET.to_string(),
                ty: remove_storage_item_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "clipboardWriteText".to_string(),
            ExportInfo {
                target: CLIPBOARD_WRITE_TEXT_TARGET.to_string(),
                ty: clipboard_write_text_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "clipboardReadText".to_string(),
            ExportInfo {
                target: CLIPBOARD_READ_TEXT_TARGET.to_string(),
                ty: clipboard_read_text_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "requestAnimationFrame".to_string(),
            ExportInfo {
                target: REQUEST_ANIMATION_FRAME_TARGET.to_string(),
                ty: request_animation_frame_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "cancelAnimationFrame".to_string(),
            ExportInfo {
                target: CANCEL_ANIMATION_FRAME_TARGET.to_string(),
                ty: timer_clear_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "performanceNow".to_string(),
            ExportInfo {
                target: PERFORMANCE_NOW_TARGET.to_string(),
                ty: performance_now_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "scrollTo".to_string(),
            ExportInfo {
                target: SCROLL_TO_TARGET.to_string(),
                ty: scroll_coord_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "scrollBy".to_string(),
            ExportInfo {
                target: SCROLL_BY_TARGET.to_string(),
                ty: scroll_coord_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isOnline".to_string(),
            ExportInfo {
                target: IS_ONLINE_TARGET.to_string(),
                ty: is_online_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "vibrate".to_string(),
            ExportInfo {
                target: VIBRATE_TARGET.to_string(),
                ty: vibrate_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "prefersColorScheme".to_string(),
            ExportInfo {
                target: PREFERS_COLOR_SCHEME_TARGET.to_string(),
                ty: prefers_color_scheme_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "prefersReducedMotion".to_string(),
            ExportInfo {
                target: PREFERS_REDUCED_MOTION_TARGET.to_string(),
                ty: prefers_reduced_motion_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "setCssVariable".to_string(),
            ExportInfo {
                target: SET_CSS_VARIABLE_TARGET.to_string(),
                ty: set_css_variable_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getCssVariable".to_string(),
            ExportInfo {
                target: GET_CSS_VARIABLE_TARGET.to_string(),
                ty: get_css_variable_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "requestFullscreen".to_string(),
            ExportInfo {
                target: REQUEST_FULLSCREEN_TARGET.to_string(),
                ty: async_fullscreen_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "exitFullscreen".to_string(),
            ExportInfo {
                target: EXIT_FULLSCREEN_TARGET.to_string(),
                ty: async_fullscreen_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isFullscreen".to_string(),
            ExportInfo {
                target: IS_FULLSCREEN_TARGET.to_string(),
                ty: is_fullscreen_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "requestIdleCallback".to_string(),
            ExportInfo {
                target: REQUEST_IDLE_CALLBACK_TARGET.to_string(),
                ty: request_idle_callback_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "cancelIdleCallback".to_string(),
            ExportInfo {
                target: CANCEL_IDLE_CALLBACK_TARGET.to_string(),
                ty: cancel_idle_callback_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "speak".to_string(),
            ExportInfo {
                target: SPEAK_TARGET.to_string(),
                ty: speak_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "cancelSpeech".to_string(),
            ExportInfo {
                target: CANCEL_SPEECH_TARGET.to_string(),
                ty: cancel_speech_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "share".to_string(),
            ExportInfo {
                target: SHARE_TARGET.to_string(),
                ty: share_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
    ]);
}

fn populate_web_builtins_dom(map: &mut HashMap<String, ExportInfo>) {
    map.extend([
        (
            "canShare".to_string(),
            ExportInfo {
                target: CAN_SHARE_TARGET.to_string(),
                ty: can_share_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "requestNotificationPermission".to_string(),
            ExportInfo {
                target: REQUEST_NOTIFICATION_PERMISSION_TARGET.to_string(),
                ty: request_notification_permission_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "showNotification".to_string(),
            ExportInfo {
                target: SHOW_NOTIFICATION_TARGET.to_string(),
                ty: show_notification_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "setAppBadge".to_string(),
            ExportInfo {
                target: SET_APP_BADGE_TARGET.to_string(),
                ty: set_app_badge_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "clearAppBadge".to_string(),
            ExportInfo {
                target: CLEAR_APP_BADGE_TARGET.to_string(),
                ty: clear_app_badge_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "windowWidth".to_string(),
            ExportInfo {
                target: WINDOW_WIDTH_TARGET.to_string(),
                ty: window_dim_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "windowHeight".to_string(),
            ExportInfo {
                target: WINDOW_HEIGHT_TARGET.to_string(),
                ty: window_dim_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "windowScrollX".to_string(),
            ExportInfo {
                target: WINDOW_SCROLL_X_TARGET.to_string(),
                ty: window_dim_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "windowScrollY".to_string(),
            ExportInfo {
                target: WINDOW_SCROLL_Y_TARGET.to_string(),
                ty: window_dim_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "GeoPosition".to_string(),
            ExportInfo {
                target: "GeoPosition".to_string(),
                ty: Type::Named("GeoPosition".to_string()),
                interface_fields: Some(geo_position_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "BatteryInfo".to_string(),
            ExportInfo {
                target: "BatteryInfo".to_string(),
                ty: Type::Named("BatteryInfo".to_string()),
                interface_fields: Some(battery_info_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getCurrentPosition".to_string(),
            ExportInfo {
                target: GET_CURRENT_POSITION_TARGET.to_string(),
                ty: get_current_position_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getBattery".to_string(),
            ExportInfo {
                target: GET_BATTERY_TARGET.to_string(),
                ty: get_battery_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "requestWakeLock".to_string(),
            ExportInfo {
                target: REQUEST_WAKE_LOCK_TARGET.to_string(),
                ty: request_wake_lock_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "releaseWakeLock".to_string(),
            ExportInfo {
                target: RELEASE_WAKE_LOCK_TARGET.to_string(),
                ty: release_wake_lock_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "broadcastPost".to_string(),
            ExportInfo {
                target: BROADCAST_POST_TARGET.to_string(),
                ty: broadcast_post_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "broadcastSubscribe".to_string(),
            ExportInfo {
                target: BROADCAST_SUBSCRIBE_TARGET.to_string(),
                ty: broadcast_subscribe_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "registerServiceWorker".to_string(),
            ExportInfo {
                target: REGISTER_SERVICE_WORKER_TARGET.to_string(),
                ty: register_service_worker_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "unregisterServiceWorker".to_string(),
            ExportInfo {
                target: UNREGISTER_SERVICE_WORKER_TARGET.to_string(),
                ty: unregister_service_worker_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "announce".to_string(),
            ExportInfo {
                target: ANNOUNCE_TARGET.to_string(),
                ty: announce_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createIntersectionObserver".to_string(),
            ExportInfo {
                target: CREATE_INTERSECTION_OBSERVER_TARGET.to_string(),
                ty: create_intersection_observer_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createResizeObserver".to_string(),
            ExportInfo {
                target: CREATE_RESIZE_OBSERVER_TARGET.to_string(),
                ty: create_resize_observer_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "ScreenInfo".to_string(),
            ExportInfo {
                target: "ScreenInfo".to_string(),
                ty: Type::Named("ScreenInfo".to_string()),
                interface_fields: Some(screen_info_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "NetworkInfo".to_string(),
            ExportInfo {
                target: "NetworkInfo".to_string(),
                ty: Type::Named("NetworkInfo".to_string()),
                interface_fields: Some(network_info_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getScreenInfo".to_string(),
            ExportInfo {
                target: GET_SCREEN_INFO_TARGET.to_string(),
                ty: get_screen_info_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getNetworkInfo".to_string(),
            ExportInfo {
                target: GET_NETWORK_INFO_TARGET.to_string(),
                ty: get_network_info_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getUserAgent".to_string(),
            ExportInfo {
                target: GET_USER_AGENT_TARGET.to_string(),
                ty: browser_str_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getLanguage".to_string(),
            ExportInfo {
                target: GET_LANGUAGE_TARGET.to_string(),
                ty: browser_str_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isDocumentVisible".to_string(),
            ExportInfo {
                target: IS_DOCUMENT_VISIBLE_TARGET.to_string(),
                ty: browser_bool_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isDocumentFocused".to_string(),
            ExportInfo {
                target: IS_DOCUMENT_FOCUSED_TARGET.to_string(),
                ty: browser_bool_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "historyBack".to_string(),
            ExportInfo {
                target: HISTORY_BACK_TARGET.to_string(),
                ty: void_no_arg_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "historyForward".to_string(),
            ExportInfo {
                target: HISTORY_FORWARD_TARGET.to_string(),
                ty: void_no_arg_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "historyGo".to_string(),
            ExportInfo {
                target: HISTORY_GO_TARGET.to_string(),
                ty: history_go_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "reloadPage".to_string(),
            ExportInfo {
                target: RELOAD_PAGE_TARGET.to_string(),
                ty: void_no_arg_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "focus".to_string(),
            ExportInfo {
                target: FOCUS_TARGET.to_string(),
                ty: element_selector_action_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "blur".to_string(),
            ExportInfo {
                target: BLUR_TARGET.to_string(),
                ty: element_selector_action_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "downloadFile".to_string(),
            ExportInfo {
                target: DOWNLOAD_FILE_TARGET.to_string(),
                ty: download_file_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "printPage".to_string(),
            ExportInfo {
                target: PRINT_PAGE_TARGET.to_string(),
                ty: void_no_arg_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "beep".to_string(),
            ExportInfo {
                target: BEEP_TARGET.to_string(),
                ty: beep_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "onShortcut".to_string(),
            ExportInfo {
                target: ON_SHORTCUT_TARGET.to_string(),
                ty: on_shortcut_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "idbSet".to_string(),
            ExportInfo {
                target: IDB_SET_TARGET.to_string(),
                ty: idb_set_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "idbGet".to_string(),
            ExportInfo {
                target: IDB_GET_TARGET.to_string(),
                ty: idb_get_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "idbDelete".to_string(),
            ExportInfo {
                target: IDB_DELETE_TARGET.to_string(),
                ty: idb_delete_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "idbClear".to_string(),
            ExportInfo {
                target: IDB_CLEAR_TARGET.to_string(),
                ty: idb_clear_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "watchPosition".to_string(),
            ExportInfo {
                target: WATCH_POSITION_TARGET.to_string(),
                ty: watch_position_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "clearWatch".to_string(),
            ExportInfo {
                target: CLEAR_WATCH_TARGET.to_string(),
                ty: clear_watch_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createWebSocket".to_string(),
            ExportInfo {
                target: CREATE_WEBSOCKET_TARGET.to_string(),
                ty: create_websocket_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createEventSource".to_string(),
            ExportInfo {
                target: CREATE_EVENT_SOURCE_TARGET.to_string(),
                ty: create_event_source_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createWorker".to_string(),
            ExportInfo {
                target: CREATE_WORKER_TARGET.to_string(),
                ty: create_worker_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createMutationObserver".to_string(),
            ExportInfo {
                target: CREATE_MUTATION_OBSERVER_TARGET.to_string(),
                ty: create_mutation_observer_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getUserMedia".to_string(),
            ExportInfo {
                target: GET_USER_MEDIA_TARGET.to_string(),
                ty: get_user_media_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getDisplayMedia".to_string(),
            ExportInfo {
                target: GET_DISPLAY_MEDIA_TARGET.to_string(),
                ty: get_display_media_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "cachePut".to_string(),
            ExportInfo {
                target: CACHE_PUT_TARGET.to_string(),
                ty: cache_put_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "cacheMatch".to_string(),
            ExportInfo {
                target: CACHE_MATCH_TARGET.to_string(),
                ty: cache_match_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "cacheDelete".to_string(),
            ExportInfo {
                target: CACHE_DELETE_TARGET.to_string(),
                ty: cache_delete_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createContext".to_string(),
            ExportInfo {
                target: CREATE_CONTEXT_TARGET.to_string(),
                ty: create_context_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createStore".to_string(),
            ExportInfo {
                target: CREATE_STORE_TARGET.to_string(),
                ty: create_store_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "For".to_string(),
            ExportInfo {
                target: "For".to_string(),
                ty: component_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "ForProps".to_string(),
            ExportInfo {
                target: "ForProps".to_string(),
                ty: Type::Named("ForProps".to_string()),
                interface_fields: Some(for_props_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "VirtualFor".to_string(),
            ExportInfo {
                target: "VirtualFor".to_string(),
                ty: component_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "VirtualForProps".to_string(),
            ExportInfo {
                target: "VirtualForProps".to_string(),
                ty: Type::Named("VirtualForProps".to_string()),
                interface_fields: Some(virtual_for_props_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "fetchJson".to_string(),
            ExportInfo {
                target: FETCH_JSON_TARGET.to_string(),
                ty: fetch_json_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "postJson".to_string(),
            ExportInfo {
                target: POST_JSON_TARGET.to_string(),
                ty: post_json_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "Switch".to_string(),
            ExportInfo {
                target: "Switch".to_string(),
                ty: component_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "SwitchProps".to_string(),
            ExportInfo {
                target: "SwitchProps".to_string(),
                ty: Type::Named("SwitchProps".to_string()),
                interface_fields: Some(switch_props_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "Match".to_string(),
            ExportInfo {
                target: "Match".to_string(),
                ty: component_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "MatchProps".to_string(),
            ExportInfo {
                target: "MatchProps".to_string(),
                ty: Type::Named("MatchProps".to_string()),
                interface_fields: Some(match_props_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "ErrorBoundary".to_string(),
            ExportInfo {
                target: "ErrorBoundary".to_string(),
                ty: component_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "ErrorBoundaryProps".to_string(),
            ExportInfo {
                target: "ErrorBoundaryProps".to_string(),
                ty: Type::Named("ErrorBoundaryProps".to_string()),
                interface_fields: Some(error_boundary_props_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "Suspense".to_string(),
            ExportInfo {
                target: SUSPENSE_TARGET.to_string(),
                ty: component_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "SuspenseProps".to_string(),
            ExportInfo {
                target: "SuspenseProps".to_string(),
                ty: Type::Named("SuspenseProps".to_string()),
                interface_fields: Some(suspense_props_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "Resource".to_string(),
            ExportInfo {
                target: "Resource".to_string(),
                ty: Type::Generic("T".to_string()),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: Some(Type::Generic("T".to_string())),
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "resource".to_string(),
            ExportInfo {
                target: RESOURCE_TARGET.to_string(),
                ty: resource_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "transition".to_string(),
            ExportInfo {
                target: TRANSITION_TARGET.to_string(),
                ty: transition_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "startTransition".to_string(),
            ExportInfo {
                target: START_TRANSITION_TARGET.to_string(),
                ty: start_transition_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "renderToString".to_string(),
            ExportInfo {
                target: RENDER_TO_STRING_TARGET.to_string(),
                ty: render_to_string_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "Portal".to_string(),
            ExportInfo {
                target: PORTAL_TARGET.to_string(),
                ty: component_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "PortalProps".to_string(),
            ExportInfo {
                target: "PortalProps".to_string(),
                ty: Type::Named("PortalProps".to_string()),
                interface_fields: Some(portal_props_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "untrack".to_string(),
            ExportInfo {
                target: UNTRACK_TARGET.to_string(),
                ty: untrack_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
    ]);
}

fn populate_web_builtins_components(map: &mut HashMap<String, ExportInfo>) {
    map.extend([
        (
            "Dynamic".to_string(),
            ExportInfo {
                target: DYNAMIC_TARGET.to_string(),
                ty: component_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "DynamicProps".to_string(),
            ExportInfo {
                target: "DynamicProps".to_string(),
                ty: Type::Named("DynamicProps".to_string()),
                interface_fields: Some(dynamic_props_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createRoot".to_string(),
            ExportInfo {
                target: CREATE_ROOT_TARGET.to_string(),
                ty: create_root_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "windowSize".to_string(),
            ExportInfo {
                target: WINDOW_SIZE_TARGET.to_string(),
                ty: window_pair_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "windowScroll".to_string(),
            ExportInfo {
                target: WINDOW_SCROLL_TARGET.to_string(),
                ty: window_pair_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "inViewport".to_string(),
            ExportInfo {
                target: IN_VIEWPORT_TARGET.to_string(),
                ty: in_viewport_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "scrollIntoView".to_string(),
            ExportInfo {
                target: SCROLL_INTO_VIEW_TARGET.to_string(),
                ty: scroll_into_view_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "cryptoRandomUUID".to_string(),
            ExportInfo {
                target: CRYPTO_RANDOM_UUID_TARGET.to_string(),
                ty: crypto_random_uuid_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "queryPermission".to_string(),
            ExportInfo {
                target: QUERY_PERMISSION_TARGET.to_string(),
                ty: query_permission_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "deviceOrientation".to_string(),
            ExportInfo {
                target: DEVICE_ORIENTATION_TARGET.to_string(),
                ty: device_orientation_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "deviceMotion".to_string(),
            ExportInfo {
                target: DEVICE_MOTION_TARGET.to_string(),
                ty: device_motion_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getSearchParam".to_string(),
            ExportInfo {
                target: GET_SEARCH_PARAM_TARGET.to_string(),
                ty: get_search_param_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "setSearchParam".to_string(),
            ExportInfo {
                target: SET_SEARCH_PARAM_TARGET.to_string(),
                ty: set_search_param_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getHash".to_string(),
            ExportInfo {
                target: GET_HASH_TARGET.to_string(),
                ty: get_hash_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "setHash".to_string(),
            ExportInfo {
                target: SET_HASH_TARGET.to_string(),
                ty: set_hash_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "measureText".to_string(),
            ExportInfo {
                target: MEASURE_TEXT_TARGET.to_string(),
                ty: measure_text_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createSignal".to_string(),
            ExportInfo {
                target: SIGNAL_NEW_TARGET.to_string(),
                ty: signal_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createEffect".to_string(),
            ExportInfo {
                target: EFFECT_TARGET.to_string(),
                ty: effect_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createMemo".to_string(),
            ExportInfo {
                target: COMPUTED_TARGET.to_string(),
                ty: computed_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "DragEvent".to_string(),
            ExportInfo {
                target: "DragEvent".to_string(),
                ty: Type::Named("DragEvent".to_string()),
                interface_fields: Some(drag_event_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "TouchEvent".to_string(),
            ExportInfo {
                target: "TouchEvent".to_string(),
                ty: Type::Named("TouchEvent".to_string()),
                interface_fields: Some(touch_event_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "FocusEvent".to_string(),
            ExportInfo {
                target: "FocusEvent".to_string(),
                ty: Type::Named("FocusEvent".to_string()),
                interface_fields: Some(focus_event_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "fetchText".to_string(),
            ExportInfo {
                target: FETCH_TEXT_TARGET.to_string(),
                ty: fetch_text_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "putJson".to_string(),
            ExportInfo {
                target: PUT_JSON_TARGET.to_string(),
                ty: post_json_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "patchJson".to_string(),
            ExportInfo {
                target: PATCH_JSON_TARGET.to_string(),
                ty: post_json_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "deleteJson".to_string(),
            ExportInfo {
                target: DELETE_JSON_TARGET.to_string(),
                ty: fetch_json_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "base64Encode".to_string(),
            ExportInfo {
                target: BASE64_ENCODE_TARGET.to_string(),
                ty: string_transform_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "base64Decode".to_string(),
            ExportInfo {
                target: BASE64_DECODE_TARGET.to_string(),
                ty: string_transform_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "encodeUri".to_string(),
            ExportInfo {
                target: ENCODE_URI_TARGET.to_string(),
                ty: string_transform_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "decodeUri".to_string(),
            ExportInfo {
                target: DECODE_URI_TARGET.to_string(),
                ty: string_transform_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createBlobUrl".to_string(),
            ExportInfo {
                target: CREATE_BLOB_URL_TARGET.to_string(),
                ty: str_opt_str_to_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "revokeBlobUrl".to_string(),
            ExportInfo {
                target: REVOKE_BLOB_URL_TARGET.to_string(),
                ty: str_to_void_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "onVisibilityChange".to_string(),
            ExportInfo {
                target: ON_VISIBILITY_CHANGE_TARGET.to_string(),
                ty: on_bool_change_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "onOnlineChange".to_string(),
            ExportInfo {
                target: ON_ONLINE_CHANGE_TARGET.to_string(),
                ty: on_bool_change_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "canvasToDataUrl".to_string(),
            ExportInfo {
                target: CANVAS_TO_DATA_URL_TARGET.to_string(),
                ty: str_opt_str_to_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getSelectionText".to_string(),
            ExportInfo {
                target: GET_SELECTION_TEXT_TARGET.to_string(),
                ty: get_selection_text_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "clearSelection".to_string(),
            ExportInfo {
                target: CLEAR_SELECTION_TARGET.to_string(),
                ty: clear_selection_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "resetForm".to_string(),
            ExportInfo {
                target: RESET_FORM_TARGET.to_string(),
                ty: str_to_void_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "StorageEstimate".to_string(),
            ExportInfo {
                target: "StorageEstimate".to_string(),
                ty: Type::Named("StorageEstimate".to_string()),
                interface_fields: Some(storage_estimate_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "DomRect".to_string(),
            ExportInfo {
                target: "DomRect".to_string(),
                ty: Type::Named("DomRect".to_string()),
                interface_fields: Some(dom_rect_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getHardwareConcurrency".to_string(),
            ExportInfo {
                target: GET_HARDWARE_CONCURRENCY_TARGET.to_string(),
                ty: get_hardware_concurrency_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getDeviceMemory".to_string(),
            ExportInfo {
                target: GET_DEVICE_MEMORY_TARGET.to_string(),
                ty: get_device_memory_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "supportsCss".to_string(),
            ExportInfo {
                target: SUPPORTS_CSS_TARGET.to_string(),
                ty: supports_css_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getStorageEstimate".to_string(),
            ExportInfo {
                target: GET_STORAGE_ESTIMATE_TARGET.to_string(),
                ty: get_storage_estimate_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isStoragePersisted".to_string(),
            ExportInfo {
                target: IS_STORAGE_PERSISTED_TARGET.to_string(),
                ty: async_bool_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "requestStoragePersistence".to_string(),
            ExportInfo {
                target: REQUEST_STORAGE_PERSISTENCE_TARGET.to_string(),
                ty: async_bool_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getElementRect".to_string(),
            ExportInfo {
                target: GET_ELEMENT_RECT_TARGET.to_string(),
                ty: get_element_rect_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "animateElement".to_string(),
            ExportInfo {
                target: ANIMATE_ELEMENT_TARGET.to_string(),
                ty: animate_element_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getSpeechVoices".to_string(),
            ExportInfo {
                target: GET_SPEECH_VOICES_TARGET.to_string(),
                ty: get_speech_voices_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getScreenOrientation".to_string(),
            ExportInfo {
                target: GET_SCREEN_ORIENTATION_TARGET.to_string(),
                ty: get_screen_orientation_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "lockScreenOrientation".to_string(),
            ExportInfo {
                target: LOCK_SCREEN_ORIENTATION_TARGET.to_string(),
                ty: str_to_promise_bool_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "unlockScreenOrientation".to_string(),
            ExportInfo {
                target: UNLOCK_SCREEN_ORIENTATION_TARGET.to_string(),
                ty: unlock_screen_orientation_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "copyToClipboard".to_string(),
            ExportInfo {
                target: COPY_TO_CLIPBOARD_TARGET.to_string(),
                ty: str_to_promise_bool_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "readFromClipboard".to_string(),
            ExportInfo {
                target: READ_FROM_CLIPBOARD_TARGET.to_string(),
                ty: read_from_clipboard_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "VirtualWindow".to_string(),
            ExportInfo {
                target: "VirtualWindow".to_string(),
                ty: Type::Named("VirtualWindow".to_string()),
                interface_fields: Some(virtual_window_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "watch".to_string(),
            ExportInfo {
                target: WATCH_TARGET.to_string(),
                ty: watch_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createPrevious".to_string(),
            ExportInfo {
                target: CREATE_PREVIOUS_TARGET.to_string(),
                ty: create_previous_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "addClass".to_string(),
            ExportInfo {
                target: ADD_CLASS_TARGET.to_string(),
                ty: two_str_to_void_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "removeClass".to_string(),
            ExportInfo {
                target: REMOVE_CLASS_TARGET.to_string(),
                ty: two_str_to_void_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "toggleClass".to_string(),
            ExportInfo {
                target: TOGGLE_CLASS_TARGET.to_string(),
                ty: two_str_to_bool_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "hasClass".to_string(),
            ExportInfo {
                target: HAS_CLASS_TARGET.to_string(),
                ty: two_str_to_bool_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getElementText".to_string(),
            ExportInfo {
                target: GET_ELEMENT_TEXT_TARGET.to_string(),
                ty: str_to_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "setElementText".to_string(),
            ExportInfo {
                target: SET_ELEMENT_TEXT_TARGET.to_string(),
                ty: two_str_to_void_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getElementValue".to_string(),
            ExportInfo {
                target: GET_ELEMENT_VALUE_TARGET.to_string(),
                ty: str_to_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "setElementValue".to_string(),
            ExportInfo {
                target: SET_ELEMENT_VALUE_TARGET.to_string(),
                ty: two_str_to_void_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getElementAttribute".to_string(),
            ExportInfo {
                target: GET_ELEMENT_ATTRIBUTE_TARGET.to_string(),
                ty: two_str_to_opt_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "setElementAttribute".to_string(),
            ExportInfo {
                target: SET_ELEMENT_ATTRIBUTE_TARGET.to_string(),
                ty: three_str_to_void_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "removeElementAttribute".to_string(),
            ExportInfo {
                target: REMOVE_ELEMENT_ATTRIBUTE_TARGET.to_string(),
                ty: two_str_to_void_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "hasElementAttribute".to_string(),
            ExportInfo {
                target: HAS_ELEMENT_ATTRIBUTE_TARGET.to_string(),
                ty: two_str_to_bool_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getFormData".to_string(),
            ExportInfo {
                target: GET_FORM_DATA_TARGET.to_string(),
                ty: str_to_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "serializeForm".to_string(),
            ExportInfo {
                target: SERIALIZE_FORM_TARGET.to_string(),
                ty: str_to_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "playTone".to_string(),
            ExportInfo {
                target: PLAY_TONE_TARGET.to_string(),
                ty: play_tone_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "performanceMark".to_string(),
            ExportInfo {
                target: PERFORMANCE_MARK_TARGET.to_string(),
                ty: str_to_void_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "performanceMeasure".to_string(),
            ExportInfo {
                target: PERFORMANCE_MEASURE_TARGET.to_string(),
                ty: perf_measure_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "clearPerformanceMarks".to_string(),
            ExportInfo {
                target: CLEAR_PERFORMANCE_MARKS_TARGET.to_string(),
                ty: opt_str_to_void_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "clearPerformanceMeasures".to_string(),
            ExportInfo {
                target: CLEAR_PERFORMANCE_MEASURES_TARGET.to_string(),
                ty: opt_str_to_void_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "calculateVirtualWindow".to_string(),
            ExportInfo {
                target: CALCULATE_VIRTUAL_WINDOW_TARGET.to_string(),
                ty: calculate_virtual_window_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
    ]);
}

fn populate_web_builtins_utils(map: &mut HashMap<String, ExportInfo>) {
    map.extend([
        (
            "buildUrl".to_string(),
            ExportInfo {
                target: BUILD_URL_TARGET.to_string(),
                ty: two_str_to_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "matchRoute".to_string(),
            ExportInfo {
                target: MATCH_ROUTE_TARGET.to_string(),
                ty: two_str_to_opt_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "setElementStyle".to_string(),
            ExportInfo {
                target: SET_ELEMENT_STYLE_TARGET.to_string(),
                ty: three_str_to_void_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getElementStyle".to_string(),
            ExportInfo {
                target: GET_ELEMENT_STYLE_TARGET.to_string(),
                ty: two_str_to_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "insertHtml".to_string(),
            ExportInfo {
                target: INSERT_HTML_TARGET.to_string(),
                ty: three_str_to_void_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "removeElement".to_string(),
            ExportInfo {
                target: REMOVE_ELEMENT_TARGET.to_string(),
                ty: str_to_void_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "cryptoDigest".to_string(),
            ExportInfo {
                target: CRYPTO_DIGEST_TARGET.to_string(),
                ty: two_str_to_promise_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "cryptoRandomBytes".to_string(),
            ExportInfo {
                target: CRYPTO_RANDOM_BYTES_TARGET.to_string(),
                ty: i32_to_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "formatNumber".to_string(),
            ExportInfo {
                target: FORMAT_NUMBER_TARGET.to_string(),
                ty: f64_two_opt_str_to_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "formatDateTime".to_string(),
            ExportInfo {
                target: FORMAT_DATE_TIME_TARGET.to_string(),
                ty: f64_two_opt_str_to_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "formatRelativeTime".to_string(),
            ExportInfo {
                target: FORMAT_RELATIVE_TIME_TARGET.to_string(),
                ty: f64_str_opt_str_to_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getDevicePixelRatio".to_string(),
            ExportInfo {
                target: GET_DEVICE_PIXEL_RATIO_TARGET.to_string(),
                ty: performance_now_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isTouchDevice".to_string(),
            ExportInfo {
                target: IS_TOUCH_DEVICE_TARGET.to_string(),
                ty: browser_bool_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "idbGetAllKeys".to_string(),
            ExportInfo {
                target: IDB_GET_ALL_KEYS_TARGET.to_string(),
                ty: promise_str_array_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "idbCount".to_string(),
            ExportInfo {
                target: IDB_COUNT_TARGET.to_string(),
                ty: promise_i32_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "compressString".to_string(),
            ExportInfo {
                target: COMPRESS_STRING_TARGET.to_string(),
                ty: str_opt_str_to_promise_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "decompressString".to_string(),
            ExportInfo {
                target: DECOMPRESS_STRING_TARGET.to_string(),
                ty: str_opt_str_to_promise_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "requestPointerLock".to_string(),
            ExportInfo {
                target: REQUEST_POINTER_LOCK_TARGET.to_string(),
                ty: str_to_promise_bool_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "exitPointerLock".to_string(),
            ExportInfo {
                target: EXIT_POINTER_LOCK_TARGET.to_string(),
                ty: void_no_arg_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isPointerLocked".to_string(),
            ExportInfo {
                target: IS_POINTER_LOCKED_TARGET.to_string(),
                ty: browser_bool_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getGamepadCount".to_string(),
            ExportInfo {
                target: GET_GAMEPAD_COUNT_TARGET.to_string(),
                ty: get_hardware_concurrency_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "scrollToElement".to_string(),
            ExportInfo {
                target: SCROLL_TO_ELEMENT_TARGET.to_string(),
                ty: str_opt_str_to_void_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "encodeUriComponent".to_string(),
            ExportInfo {
                target: ENCODE_URI_COMPONENT_TARGET.to_string(),
                ty: str_to_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "decodeUriComponent".to_string(),
            ExportInfo {
                target: DECODE_URI_COMPONENT_TARGET.to_string(),
                ty: str_to_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getReferrer".to_string(),
            ExportInfo {
                target: GET_REFERRER_TARGET.to_string(),
                ty: browser_str_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "sleep".to_string(),
            ExportInfo {
                target: SLEEP_TARGET.to_string(),
                ty: i32_to_promise_void_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "playAudio".to_string(),
            ExportInfo {
                target: PLAY_AUDIO_TARGET.to_string(),
                ty: str_to_promise_void_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "scrollToTop".to_string(),
            ExportInfo {
                target: SCROLL_TO_TOP_TARGET.to_string(),
                ty: void_no_arg_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "scrollToBottom".to_string(),
            ExportInfo {
                target: SCROLL_TO_BOTTOM_TARGET.to_string(),
                ty: void_no_arg_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "setDocumentFavicon".to_string(),
            ExportInfo {
                target: SET_DOCUMENT_FAVICON_TARGET.to_string(),
                ty: str_to_void_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getConnectionEffectiveType".to_string(),
            ExportInfo {
                target: GET_CONNECTION_EFFECTIVE_TYPE_TARGET.to_string(),
                ty: browser_str_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getConnectionSaveData".to_string(),
            ExportInfo {
                target: GET_CONNECTION_SAVE_DATA_TARGET.to_string(),
                ty: browser_bool_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isWebGlSupported".to_string(),
            ExportInfo {
                target: IS_WEBGL_SUPPORTED_TARGET.to_string(),
                ty: browser_bool_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isWebGpuSupported".to_string(),
            ExportInfo {
                target: IS_WEBGPU_SUPPORTED_TARGET.to_string(),
                ty: browser_bool_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isWasmSupported".to_string(),
            ExportInfo {
                target: IS_WASM_SUPPORTED_TARGET.to_string(),
                ty: browser_bool_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isServiceWorkerSupported".to_string(),
            ExportInfo {
                target: IS_SERVICE_WORKER_SUPPORTED_TARGET.to_string(),
                ty: browser_bool_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isWebAudioSupported".to_string(),
            ExportInfo {
                target: IS_WEB_AUDIO_SUPPORTED_TARGET.to_string(),
                ty: browser_bool_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isIndexedDbSupported".to_string(),
            ExportInfo {
                target: IS_INDEXED_DB_SUPPORTED_TARGET.to_string(),
                ty: browser_bool_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isLocalStorageSupported".to_string(),
            ExportInfo {
                target: IS_LOCAL_STORAGE_SUPPORTED_TARGET.to_string(),
                ty: browser_bool_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isSessionStorageSupported".to_string(),
            ExportInfo {
                target: IS_SESSION_STORAGE_SUPPORTED_TARGET.to_string(),
                ty: browser_bool_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isNotificationsSupported".to_string(),
            ExportInfo {
                target: IS_NOTIFICATIONS_SUPPORTED_TARGET.to_string(),
                ty: browser_bool_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isGeolocationSupported".to_string(),
            ExportInfo {
                target: IS_GEOLOCATION_SUPPORTED_TARGET.to_string(),
                ty: browser_bool_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "onClickOutside".to_string(),
            ExportInfo {
                target: ON_CLICK_OUTSIDE_TARGET.to_string(),
                ty: on_click_outside_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "onHover".to_string(),
            ExportInfo {
                target: ON_HOVER_TARGET.to_string(),
                ty: on_hover_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createInfiniteScroll".to_string(),
            ExportInfo {
                target: CREATE_INFINITE_SCROLL_TARGET.to_string(),
                ty: infinite_scroll_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "escapeHtml".to_string(),
            ExportInfo {
                target: ESCAPE_HTML_TARGET.to_string(),
                ty: str_to_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "unescapeHtml".to_string(),
            ExportInfo {
                target: UNESCAPE_HTML_TARGET.to_string(),
                ty: str_to_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "stripHtml".to_string(),
            ExportInfo {
                target: STRIP_HTML_TARGET.to_string(),
                ty: str_to_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "truncate".to_string(),
            ExportInfo {
                target: TRUNCATE_TARGET.to_string(),
                ty: truncate_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "slugify".to_string(),
            ExportInfo {
                target: SLUGIFY_TARGET.to_string(),
                ty: str_to_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "hexToRgb".to_string(),
            ExportInfo {
                target: HEX_TO_RGB_TARGET.to_string(),
                ty: str_to_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "rgbToHex".to_string(),
            ExportInfo {
                target: RGB_TO_HEX_TARGET.to_string(),
                ty: three_i32_to_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isDarkColor".to_string(),
            ExportInfo {
                target: IS_DARK_COLOR_TARGET.to_string(),
                ty: str_to_bool_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "adjustBrightness".to_string(),
            ExportInfo {
                target: ADJUST_BRIGHTNESS_TARGET.to_string(),
                ty: str_i32_to_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "downloadBlob".to_string(),
            ExportInfo {
                target: DOWNLOAD_BLOB_TARGET.to_string(),
                ty: download_blob_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "setElementStyles".to_string(),
            ExportInfo {
                target: SET_ELEMENT_STYLES_TARGET.to_string(),
                ty: two_str_to_void_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getElementScroll".to_string(),
            ExportInfo {
                target: GET_ELEMENT_SCROLL_TARGET.to_string(),
                ty: str_to_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "setElementScroll".to_string(),
            ExportInfo {
                target: SET_ELEMENT_SCROLL_TARGET.to_string(),
                ty: set_element_scroll_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isPictureInPictureSupported".to_string(),
            ExportInfo {
                target: IS_PICTURE_IN_PICTURE_SUPPORTED_TARGET.to_string(),
                ty: browser_bool_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isPictureInPictureActive".to_string(),
            ExportInfo {
                target: IS_PICTURE_IN_PICTURE_ACTIVE_TARGET.to_string(),
                ty: browser_bool_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "copyElementText".to_string(),
            ExportInfo {
                target: COPY_ELEMENT_TEXT_TARGET.to_string(),
                ty: str_to_promise_bool_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "stopAllAudio".to_string(),
            ExportInfo {
                target: STOP_ALL_AUDIO_TARGET.to_string(),
                ty: void_no_arg_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createSpring".to_string(),
            ExportInfo {
                target: CREATE_SPRING_TARGET.to_string(),
                ty: spring_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createTween".to_string(),
            ExportInfo {
                target: CREATE_TWEEN_TARGET.to_string(),
                ty: tween_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createDraggable".to_string(),
            ExportInfo {
                target: CREATE_DRAGGABLE_TARGET.to_string(),
                ty: draggable_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createSwipe".to_string(),
            ExportInfo {
                target: CREATE_SWIPE_TARGET.to_string(),
                ty: swipe_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createFocusTrap".to_string(),
            ExportInfo {
                target: CREATE_FOCUS_TRAP_TARGET.to_string(),
                ty: focus_trap_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createFloating".to_string(),
            ExportInfo {
                target: CREATE_FLOATING_TARGET.to_string(),
                ty: floating_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "lockScroll".to_string(),
            ExportInfo {
                target: LOCK_SCROLL_TARGET.to_string(),
                ty: void_no_arg_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "unlockScroll".to_string(),
            ExportInfo {
                target: UNLOCK_SCROLL_TARGET.to_string(),
                ty: void_no_arg_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "measureElement".to_string(),
            ExportInfo {
                target: MEASURE_ELEMENT_TARGET.to_string(),
                ty: str_to_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getAudioFrequencyData".to_string(),
            ExportInfo {
                target: GET_AUDIO_FREQUENCY_DATA_TARGET.to_string(),
                ty: audio_frequency_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getNetworkType".to_string(),
            ExportInfo {
                target: GET_NETWORK_TYPE_TARGET.to_string(),
                ty: browser_str_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createHistoryState".to_string(),
            ExportInfo {
                target: CREATE_HISTORY_STATE_TARGET.to_string(),
                ty: two_str_to_void_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createPinchZoom".to_string(),
            ExportInfo {
                target: CREATE_PINCH_ZOOM_TARGET.to_string(),
                ty: pinch_zoom_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createHotkeys".to_string(),
            ExportInfo {
                target: CREATE_HOTKEYS_TARGET.to_string(),
                ty: hotkeys_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createFps".to_string(),
            ExportInfo {
                target: CREATE_FPS_TARGET.to_string(),
                ty: fps_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
    ]);
}

fn populate_web_builtins_listeners(map: &mut HashMap<String, ExportInfo>) {
    map.extend([
        (
            "createIdleTimer".to_string(),
            ExportInfo {
                target: CREATE_IDLE_TIMER_TARGET.to_string(),
                ty: idle_timer_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createLongPress".to_string(),
            ExportInfo {
                target: CREATE_LONG_PRESS_TARGET.to_string(),
                ty: long_press_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createPageLeave".to_string(),
            ExportInfo {
                target: CREATE_PAGE_LEAVE_TARGET.to_string(),
                ty: page_leave_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createSound".to_string(),
            ExportInfo {
                target: CREATE_SOUND_TARGET.to_string(),
                ty: sound_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isPrerender".to_string(),
            ExportInfo {
                target: IS_PRERENDER_TARGET.to_string(),
                ty: browser_bool_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getPreferredLanguages".to_string(),
            ExportInfo {
                target: GET_PREFERRED_LANGUAGES_TARGET.to_string(),
                ty: get_speech_voices_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createSignalHistory".to_string(),
            ExportInfo {
                target: CREATE_SIGNAL_HISTORY_TARGET.to_string(),
                ty: signal_history_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createTilt".to_string(),
            ExportInfo {
                target: CREATE_TILT_TARGET.to_string(),
                ty: tilt_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createRipple".to_string(),
            ExportInfo {
                target: CREATE_RIPPLE_TARGET.to_string(),
                ty: ripple_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createAudioOscillator".to_string(),
            ExportInfo {
                target: CREATE_AUDIO_OSCILLATOR_TARGET.to_string(),
                ty: audio_oscillator_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "prefetchOnHover".to_string(),
            ExportInfo {
                target: PREFETCH_ON_HOVER_TARGET.to_string(),
                ty: prefetch_hover_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createInteractionTelemetry".to_string(),
            ExportInfo {
                target: CREATE_INTERACTION_TELEMETRY_TARGET.to_string(),
                ty: interaction_telemetry_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createCanvasRecorder".to_string(),
            ExportInfo {
                target: CREATE_CANVAS_RECORDER_TARGET.to_string(),
                ty: canvas_recorder_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createAdaptiveRate".to_string(),
            ExportInfo {
                target: CREATE_ADAPTIVE_RATE_TARGET.to_string(),
                ty: adaptive_rate_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isLowPowerMode".to_string(),
            ExportInfo {
                target: IS_LOW_POWER_MODE_TARGET.to_string(),
                ty: browser_bool_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "cryptoHmacSha256".to_string(),
            ExportInfo {
                target: CRYPTO_HMAC_SHA256_TARGET.to_string(),
                ty: two_str_to_promise_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "secureErase".to_string(),
            ExportInfo {
                target: SECURE_ERASE_TARGET.to_string(),
                ty: str_to_void_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "computeMetrics".to_string(),
            ExportInfo {
                target: COMPUTE_METRICS_TARGET.to_string(),
                ty: str_to_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createSyncedStore".to_string(),
            ExportInfo {
                target: CREATE_SYNCED_STORE_TARGET.to_string(),
                ty: synced_store_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "serializeSignalSnapshot".to_string(),
            ExportInfo {
                target: SERIALIZE_SIGNAL_SNAPSHOT_TARGET.to_string(),
                ty: browser_str_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "restoreSignalSnapshot".to_string(),
            ExportInfo {
                target: RESTORE_SIGNAL_SNAPSHOT_TARGET.to_string(),
                ty: str_to_void_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createScrollProgress".to_string(),
            ExportInfo {
                target: CREATE_SCROLL_PROGRESS_TARGET.to_string(),
                ty: scroll_progress_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createMachine".to_string(),
            ExportInfo {
                target: CREATE_MACHINE_TARGET.to_string(),
                ty: create_machine_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createForm".to_string(),
            ExportInfo {
                target: CREATE_FORM_TARGET.to_string(),
                ty: create_form_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createFieldValidator".to_string(),
            ExportInfo {
                target: CREATE_FIELD_VALIDATOR_TARGET.to_string(),
                ty: create_field_validator_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createSortableList".to_string(),
            ExportInfo {
                target: CREATE_SORTABLE_LIST_TARGET.to_string(),
                ty: create_sortable_list_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createKeyframeAnimation".to_string(),
            ExportInfo {
                target: CREATE_KEYFRAME_ANIMATION_TARGET.to_string(),
                ty: create_keyframe_animation_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createPanZoom".to_string(),
            ExportInfo {
                target: CREATE_PAN_ZOOM_TARGET.to_string(),
                ty: create_pan_zoom_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createPeerConnection".to_string(),
            ExportInfo {
                target: CREATE_PEER_CONNECTION_TARGET.to_string(),
                ty: create_peer_connection_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getDeviceHeading".to_string(),
            ExportInfo {
                target: GET_DEVICE_HEADING_TARGET.to_string(),
                ty: browser_f64_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "calculateGeoDistance".to_string(),
            ExportInfo {
                target: CALCULATE_GEO_DISTANCE_TARGET.to_string(),
                ty: calculate_geo_distance_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createFileDropZone".to_string(),
            ExportInfo {
                target: CREATE_FILE_DROP_ZONE_TARGET.to_string(),
                ty: create_file_drop_zone_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "clipboardWriteBlob".to_string(),
            ExportInfo {
                target: CLIPBOARD_WRITE_BLOB_TARGET.to_string(),
                ty: clipboard_write_blob_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "takePhoto".to_string(),
            ExportInfo {
                target: TAKE_PHOTO_TARGET.to_string(),
                ty: take_photo_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getAudioInputVolume".to_string(),
            ExportInfo {
                target: GET_AUDIO_INPUT_VOLUME_TARGET.to_string(),
                ty: get_audio_input_volume_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createAudioInputMeter".to_string(),
            ExportInfo {
                target: CREATE_AUDIO_INPUT_METER_TARGET.to_string(),
                ty: create_audio_input_meter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "stopAudioInputMeter".to_string(),
            ExportInfo {
                target: STOP_AUDIO_INPUT_METER_TARGET.to_string(),
                ty: str_to_void_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isFoldableDevice".to_string(),
            ExportInfo {
                target: IS_FOLDABLE_DEVICE_TARGET.to_string(),
                ty: browser_bool_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isHdrSupported".to_string(),
            ExportInfo {
                target: IS_HDR_SUPPORTED_TARGET.to_string(),
                ty: browser_bool_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getDisplayRefreshRate".to_string(),
            ExportInfo {
                target: GET_DISPLAY_REFRESH_RATE_TARGET.to_string(),
                ty: get_display_refresh_rate_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "resizeImage".to_string(),
            ExportInfo {
                target: RESIZE_IMAGE_TARGET.to_string(),
                ty: resize_image_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "cropImage".to_string(),
            ExportInfo {
                target: CROP_IMAGE_TARGET.to_string(),
                ty: crop_image_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getVisualViewportHeight".to_string(),
            ExportInfo {
                target: GET_VISUAL_VIEWPORT_HEIGHT_TARGET.to_string(),
                ty: browser_f64_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isVirtualKeyboardOpen".to_string(),
            ExportInfo {
                target: IS_VIRTUAL_KEYBOARD_OPEN_TARGET.to_string(),
                ty: browser_bool_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "observeElementSize".to_string(),
            ExportInfo {
                target: OBSERVE_ELEMENT_SIZE_TARGET.to_string(),
                ty: observe_element_size_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "observeElementVisibility".to_string(),
            ExportInfo {
                target: OBSERVE_ELEMENT_VISIBILITY_TARGET.to_string(),
                ty: observe_element_visibility_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getMemoryUsageInfo".to_string(),
            ExportInfo {
                target: GET_MEMORY_USAGE_INFO_TARGET.to_string(),
                ty: browser_str_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "showModalDialog".to_string(),
            ExportInfo {
                target: SHOW_MODAL_DIALOG_TARGET.to_string(),
                ty: str_to_void_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "closeModalDialog".to_string(),
            ExportInfo {
                target: CLOSE_MODAL_DIALOG_TARGET.to_string(),
                ty: str_to_void_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isModalDialogOpen".to_string(),
            ExportInfo {
                target: IS_MODAL_DIALOG_OPEN_TARGET.to_string(),
                ty: str_to_bool_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createVirtualList".to_string(),
            ExportInfo {
                target: CREATE_VIRTUAL_LIST_TARGET.to_string(),
                ty: create_virtual_list_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createLazyImage".to_string(),
            ExportInfo {
                target: CREATE_LAZY_IMAGE_TARGET.to_string(),
                ty: create_lazy_image_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createSkeleton".to_string(),
            ExportInfo {
                target: CREATE_SKELETON_TARGET.to_string(),
                ty: create_lazy_image_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "runWorkerTask".to_string(),
            ExportInfo {
                target: RUN_WORKER_TASK_TARGET.to_string(),
                ty: two_str_to_promise_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createWorkerPool".to_string(),
            ExportInfo {
                target: CREATE_WORKER_POOL_TARGET.to_string(),
                ty: create_worker_pool_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createSpeechRecognizer".to_string(),
            ExportInfo {
                target: CREATE_SPEECH_RECOGNIZER_TARGET.to_string(),
                ty: create_speech_recognizer_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "speakText".to_string(),
            ExportInfo {
                target: SPEAK_TEXT_TARGET.to_string(),
                ty: speak_text_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createSpatialAudio".to_string(),
            ExportInfo {
                target: CREATE_SPATIAL_AUDIO_TARGET.to_string(),
                ty: create_spatial_audio_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createBarcodeScanner".to_string(),
            ExportInfo {
                target: CREATE_BARCODE_SCANNER_TARGET.to_string(),
                ty: create_file_drop_zone_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "extractDominantColor".to_string(),
            ExportInfo {
                target: EXTRACT_DOMINANT_COLOR_TARGET.to_string(),
                ty: str_opt_str_to_promise_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createGamepad".to_string(),
            ExportInfo {
                target: CREATE_GAMEPAD_TARGET.to_string(),
                ty: create_gamepad_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "vibrateDevicePattern".to_string(),
            ExportInfo {
                target: VIBRATE_DEVICE_PATTERN_TARGET.to_string(),
                ty: str_to_bool_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createWheelZoom".to_string(),
            ExportInfo {
                target: CREATE_WHEEL_ZOOM_TARGET.to_string(),
                ty: pinch_zoom_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
    ]);
}

fn populate_web_builtins_advanced(map: &mut HashMap<String, ExportInfo>) {
    map.extend([
        (
            "createBroadcastChannel".to_string(),
            ExportInfo {
                target: CREATE_BROADCAST_CHANNEL_TARGET.to_string(),
                ty: create_broadcast_channel_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createSharedWorker".to_string(),
            ExportInfo {
                target: CREATE_SHARED_WORKER_TARGET.to_string(),
                ty: create_broadcast_channel_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getBatteryStatus".to_string(),
            ExportInfo {
                target: GET_BATTERY_STATUS_TARGET.to_string(),
                ty: get_battery_status_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getEffectiveBandwidth".to_string(),
            ExportInfo {
                target: GET_EFFECTIVE_BANDWIDTH_TARGET.to_string(),
                ty: browser_f64_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getRoundTripTime".to_string(),
            ExportInfo {
                target: GET_ROUND_TRIP_TIME_TARGET.to_string(),
                ty: browser_i32_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createA11yAnnouncer".to_string(),
            ExportInfo {
                target: CREATE_A11Y_ANNOUNCER_TARGET.to_string(),
                ty: create_a11y_announcer_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "trapFocusWithin".to_string(),
            ExportInfo {
                target: TRAP_FOCUS_WITHIN_TARGET.to_string(),
                ty: focus_trap_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createClickRipple".to_string(),
            ExportInfo {
                target: CREATE_CLICK_RIPPLE_TARGET.to_string(),
                ty: focus_trap_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "supportsCssSelector".to_string(),
            ExportInfo {
                target: SUPPORTS_CSS_SELECTOR_TARGET.to_string(),
                ty: str_to_bool_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getScrollbarWidth".to_string(),
            ExportInfo {
                target: GET_SCROLLBAR_WIDTH_TARGET.to_string(),
                ty: browser_f64_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "scrollIntoViewSmooth".to_string(),
            ExportInfo {
                target: SCROLL_INTO_VIEW_SMOOTH_TARGET.to_string(),
                ty: str_opt_str_to_void_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createScrollSpy".to_string(),
            ExportInfo {
                target: CREATE_SCROLL_SPY_TARGET.to_string(),
                ty: create_file_drop_zone_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createVirtualScrollWindow".to_string(),
            ExportInfo {
                target: CREATE_VIRTUAL_SCROLL_WINDOW_TARGET.to_string(),
                ty: four_i32_to_str_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createMediaQueryList".to_string(),
            ExportInfo {
                target: CREATE_MEDIA_QUERY_LIST_TARGET.to_string(),
                ty: create_media_query_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createEyeDropperPicker".to_string(),
            ExportInfo {
                target: CREATE_EYE_DROPPER_PICKER_TARGET.to_string(),
                ty: clipboard_read_text_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isEyeDropperAvailable".to_string(),
            ExportInfo {
                target: IS_EYE_DROPPER_AVAILABLE_TARGET.to_string(),
                ty: is_fullscreen_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createAudioVisualizer".to_string(),
            ExportInfo {
                target: CREATE_AUDIO_VISUALIZER_TARGET.to_string(),
                ty: str_str_opt_str_to_void_closure_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "captureElementScreenshot".to_string(),
            ExportInfo {
                target: CAPTURE_ELEMENT_SCREENSHOT_TARGET.to_string(),
                ty: query_permission_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "keepScreenAwake".to_string(),
            ExportInfo {
                target: KEEP_SCREEN_AWAKE_TARGET.to_string(),
                ty: bool_to_promise_bool_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isScreenWakeLockSupported".to_string(),
            ExportInfo {
                target: IS_SCREEN_WAKE_LOCK_SUPPORTED_TARGET.to_string(),
                ty: is_fullscreen_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "sendBeaconData".to_string(),
            ExportInfo {
                target: SEND_BEACON_DATA_TARGET.to_string(),
                ty: two_str_to_bool_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createSystemNotification".to_string(),
            ExportInfo {
                target: CREATE_SYSTEM_NOTIFICATION_TARGET.to_string(),
                ty: system_notification_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createWebShareTarget".to_string(),
            ExportInfo {
                target: CREATE_WEB_SHARE_TARGET_TARGET.to_string(),
                ty: system_notification_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isWebShareSupported".to_string(),
            ExportInfo {
                target: IS_WEB_SHARE_SUPPORTED_TARGET.to_string(),
                ty: is_fullscreen_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "setDocumentCssVariable".to_string(),
            ExportInfo {
                target: SET_DOCUMENT_CSS_VARIABLE_TARGET.to_string(),
                ty: two_str_opt_str_to_void_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createDebounceDispatcher".to_string(),
            ExportInfo {
                target: CREATE_DEBOUNCE_DISPATCHER_TARGET.to_string(),
                ty: create_str_dispatcher_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createThrottleDispatcher".to_string(),
            ExportInfo {
                target: CREATE_THROTTLE_DISPATCHER_TARGET.to_string(),
                ty: create_str_dispatcher_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createWebSocketClient".to_string(),
            ExportInfo {
                target: CREATE_WEB_SOCKET_CLIENT_TARGET.to_string(),
                ty: create_websocket_client_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isTouchScreenDevice".to_string(),
            ExportInfo {
                target: IS_TOUCH_SCREEN_DEVICE_TARGET.to_string(),
                ty: is_fullscreen_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createIndexedDbClient".to_string(),
            ExportInfo {
                target: CREATE_INDEXED_DB_CLIENT_TARGET.to_string(),
                ty: create_idb_client_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createPointerLock".to_string(),
            ExportInfo {
                target: CREATE_POINTER_LOCK_TARGET.to_string(),
                ty: create_pointer_lock_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isPointerLockActive".to_string(),
            ExportInfo {
                target: IS_POINTER_LOCK_ACTIVE_TARGET.to_string(),
                ty: is_fullscreen_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createIdleCallback".to_string(),
            ExportInfo {
                target: CREATE_IDLE_CALLBACK_TARGET.to_string(),
                ty: create_idle_callback_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createNetworkBandwidthSampler".to_string(),
            ExportInfo {
                target: CREATE_NETWORK_BANDWIDTH_SAMPLER_TARGET.to_string(),
                ty: create_f64_sampler_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createUrlSearchParams".to_string(),
            ExportInfo {
                target: CREATE_URL_SEARCH_PARAMS_TARGET.to_string(),
                ty: create_url_search_params_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createScrollToOffset".to_string(),
            ExportInfo {
                target: CREATE_SCROLL_TO_OFFSET_TARGET.to_string(),
                ty: create_scroll_to_offset_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createHighlightSearch".to_string(),
            ExportInfo {
                target: CREATE_HIGHLIGHT_SEARCH_TARGET.to_string(),
                ty: str_str_opt_str_to_void_closure_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createIntersectionObserverRatio".to_string(),
            ExportInfo {
                target: CREATE_INTERSECTION_OBSERVER_RATIO_TARGET.to_string(),
                ty: create_str_f64_to_void_closure_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createClipboardListener".to_string(),
            ExportInfo {
                target: CREATE_CLIPBOARD_LISTENER_TARGET.to_string(),
                ty: create_str_closure_to_void_closure_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createFileDropReader".to_string(),
            ExportInfo {
                target: CREATE_FILE_DROP_READER_TARGET.to_string(),
                ty: create_file_drop_reader_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createBeforeUnloadPrompt".to_string(),
            ExportInfo {
                target: CREATE_BEFORE_UNLOAD_PROMPT_TARGET.to_string(),
                ty: create_before_unload_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isOnlineConnection".to_string(),
            ExportInfo {
                target: IS_ONLINE_CONNECTION_TARGET.to_string(),
                ty: is_fullscreen_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createFontLoader".to_string(),
            ExportInfo {
                target: CREATE_FONT_LOADER_TARGET.to_string(),
                ty: clipboard_write_blob_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isFontAvailable".to_string(),
            ExportInfo {
                target: IS_FONT_AVAILABLE_TARGET.to_string(),
                ty: str_to_bool_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createCookieStore".to_string(),
            ExportInfo {
                target: CREATE_COOKIE_STORE_TARGET.to_string(),
                ty: create_cookie_store_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createDomMutationWatcher".to_string(),
            ExportInfo {
                target: CREATE_DOM_MUTATION_WATCHER_TARGET.to_string(),
                ty: create_dom_mutation_watcher_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getDeviceCpuCores".to_string(),
            ExportInfo {
                target: GET_DEVICE_CPU_CORES_TARGET.to_string(),
                ty: browser_i32_getter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createWorkerTaskQueue".to_string(),
            ExportInfo {
                target: CREATE_WORKER_TASK_QUEUE_TARGET.to_string(),
                ty: create_worker_pool_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createPageVisibilityTracker".to_string(),
            ExportInfo {
                target: CREATE_PAGE_VISIBILITY_TRACKER_TARGET.to_string(),
                ty: create_page_visibility_tracker_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createScreenOrientationLock".to_string(),
            ExportInfo {
                target: CREATE_SCREEN_ORIENTATION_LOCK_TARGET.to_string(),
                ty: str_to_promise_bool_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "unlockScreenOrientationLock".to_string(),
            ExportInfo {
                target: UNLOCK_SCREEN_ORIENTATION_LOCK_TARGET.to_string(),
                ty: void_no_arg_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createCssClassToggle".to_string(),
            ExportInfo {
                target: CREATE_CSS_CLASS_TOGGLE_TARGET.to_string(),
                ty: two_str_bool_to_void_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createHoverCard".to_string(),
            ExportInfo {
                target: CREATE_HOVER_CARD_TARGET.to_string(),
                ty: two_str_opt_i32_to_void_closure_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createLongPressListener".to_string(),
            ExportInfo {
                target: CREATE_LONG_PRESS_LISTENER_TARGET.to_string(),
                ty: str_i32_closure_to_void_closure_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createClickAwayListener".to_string(),
            ExportInfo {
                target: CREATE_CLICK_AWAY_LISTENER_TARGET.to_string(),
                ty: on_click_outside_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createSessionStorageStore".to_string(),
            ExportInfo {
                target: CREATE_SESSION_STORAGE_STORE_TARGET.to_string(),
                ty: storage_store_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createLocalStorageStore".to_string(),
            ExportInfo {
                target: CREATE_LOCAL_STORAGE_STORE_TARGET.to_string(),
                ty: storage_store_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createFpsMeter".to_string(),
            ExportInfo {
                target: CREATE_FPS_METER_TARGET.to_string(),
                ty: create_fps_meter_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createFocusTrapContainer".to_string(),
            ExportInfo {
                target: CREATE_FOCUS_TRAP_CONTAINER_TARGET.to_string(),
                ty: focus_trap_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createSmoothScrollTop".to_string(),
            ExportInfo {
                target: CREATE_SMOOTH_SCROLL_TOP_TARGET.to_string(),
                ty: opt_bool_to_void_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createSmoothScrollBottom".to_string(),
            ExportInfo {
                target: CREATE_SMOOTH_SCROLL_BOTTOM_TARGET.to_string(),
                ty: opt_bool_to_void_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createDynamicFavicon".to_string(),
            ExportInfo {
                target: CREATE_DYNAMIC_FAVICON_TARGET.to_string(),
                ty: str_to_void_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
    ]);
}

#[cfg(test)]
mod route_prefetch_type_tests {
    use super::{link_props_fields, nav_link_props_fields};
    use crate::ast::Type;

    #[test]
    fn route_prefetch_is_an_optional_boolean_on_both_link_types() {
        for fields in [link_props_fields(), nav_link_props_fields()] {
            let prefetch = fields
                .iter()
                .find(|field| field.name == "prefetch")
                .expect("Link props should expose prefetch");
            assert!(prefetch.optional);
            assert_eq!(prefetch.ty, Type::Bool);
        }
    }
}
