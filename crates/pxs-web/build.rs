// The functions JavaScript calls, and how the module is made: one ES module with the wasm beside it, memory that grows.
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("emscripten") {
        return;
    }
    let exported = [
        "_main", "_pxs_alloc", "_pxs_free", "_pxs_file", "_pxs_load_save", "_pxs_language", "_pxs_day", "_pxs_start", "_pxs_restart", "_pxs_width", "_pxs_height", "_pxs_scale",
        "_pxs_key", "_pxs_mouse", "_pxs_button", "_pxs_stick", "_pxs_wheel", "_pxs_typed", "_pxs_pad", "_pxs_controls", "_pxs_touch", "_pxs_finger", "_pxs_pause", "_pxs_run", "_pxs_ahead", "_pxs_frame", "_pxs_glides", "_pxs_glide", "_pxs_glide_at", "_pxs_events", "_pxs_out_len", "_pxs_cue", "_pxs_music", "_pxs_held", "_pxs_sprites", "_pxs_agent",
        "_pxs_forget", "_pxs_deck", "_pxs_slide", "_pxs_slide_run", "_pxs_slide_spots", "_pxs_slide_stopped", "_pxs_slide_press", "_pxs_slide_seek", "_pxs_slide_back",
    ];
    for a in [
        format!("-sEXPORTED_FUNCTIONS={}", exported.join(",")),
        "-sEXPORTED_RUNTIME_METHODS=HEAPU8".to_string(),
        "-sALLOW_MEMORY_GROWTH=1".to_string(),
        "-sMODULARIZE=1".to_string(),
        "-sEXPORT_ES6=1".to_string(),
        "-sEXPORT_NAME=pxsPlayer".to_string(),
        "-sENVIRONMENT=web".to_string(),
        "-sINVOKE_RUN=0".to_string(),
        "-sFILESYSTEM=0".to_string(),
        "-O3".to_string(),
    ] {
        println!("cargo:rustc-link-arg={a}");
    }
}
