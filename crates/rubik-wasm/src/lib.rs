//! Bridge between the JS shell and rubik-core: a tiny C ABI over JSON strings.
//!   alloc(len) -> ptr        the shell writes UTF-8 bytes there
//!   init(ptr, len) -> ptr    data.json in, first response out
//!   dispatch(ptr, len) -> ptr  a message (JSON) in, the response (JSON) out
//!   out_len() -> len         length of the last response; free(ptr, len) releases any buffer
use std::cell::RefCell;

thread_local! {
    static APP: RefCell<Option<rubik_core::App>> = const { RefCell::new(None) };
    static OUT_LEN: RefCell<usize> = const { RefCell::new(0) };
}

#[unsafe(no_mangle)]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(len.max(1));
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn free(ptr: *mut u8, len: usize) {
    unsafe { drop(Vec::from_raw_parts(ptr, 0, len.max(1))); }
}

fn take(ptr: *mut u8, len: usize) -> String {
    let v = unsafe { Vec::from_raw_parts(ptr, len, len.max(1)) };
    String::from_utf8(v).unwrap_or_default()
}

fn give(s: String) -> *mut u8 {
    let mut b = s.into_bytes().into_boxed_slice();
    OUT_LEN.with(|l| *l.borrow_mut() = b.len());
    let p = b.as_mut_ptr();
    std::mem::forget(b);
    p
}

#[unsafe(no_mangle)]
pub extern "C" fn out_len() -> usize { OUT_LEN.with(|l| *l.borrow()) }

#[unsafe(no_mangle)]
pub extern "C" fn init(ptr: *mut u8, len: usize) -> *mut u8 {
    let data = take(ptr, len);
    let out = match rubik_core::App::new(&data) {
        Ok(mut app) => { let r = app.response(); APP.with(|a| *a.borrow_mut() = Some(app)); r }
        Err(e) => format!("{{\"error\":{}}}", serde_json::to_string(&e).unwrap()),
    };
    give(out)
}

#[unsafe(no_mangle)]
pub extern "C" fn dispatch(ptr: *mut u8, len: usize) -> *mut u8 {
    let msg = take(ptr, len);
    let out = APP.with(|a| match a.borrow_mut().as_mut() {
        Some(app) => app.dispatch_json(&msg),
        None => "{\"error\":\"not initialised\"}".to_string(),
    });
    give(out)
}

/// the photo's pixels (RGBA, w x h) written by the shell at ptr; kept by the app until the next photo
#[unsafe(no_mangle)]
pub extern "C" fn image(ptr: *mut u8, w: usize, h: usize) {
    let len = w * h * 4;
    let px = unsafe { Vec::from_raw_parts(ptr, len, len.max(1)) };
    APP.with(|a| if let Some(app) = a.borrow_mut().as_mut() { app.image = Some(rubik_core::photo::Img { w, h, px }); });
}
