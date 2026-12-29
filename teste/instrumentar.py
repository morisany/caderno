# Registra no logcat quanto tempo cada quadro leva (só no teste).
p = 'vendor/i-slint-backend-android-activity/androidwindowadapter.rs'
s = open(p).read()
old = '        if let Some(win) = self.app.native_window() {\n            let o = self.offset.get();\n'
assert s.count(old) == 1
s = s.replace(old, '        let _medir = Medir(std::time::Instant::now());\n' + old)
s += '''
struct Medir(std::time::Instant);
impl Drop for Medir {
    fn drop(&mut self) {
        #[link(name = "log")]
        unsafe extern "C" {
            fn __android_log_write(prio: i32, tag: *const u8, text: *const u8) -> i32;
        }
        let text = format!("quadro_us={}\\0", self.0.elapsed().as_micros());
        unsafe { __android_log_write(4, c"MEDIR".as_ptr().cast(), text.as_ptr()) };
    }
}
'''
open(p, 'w').write(s)
