//! "Acesso a todos os arquivos" (Android 11+), necessário para abrir o cofre.

use jni::{
    objects::{JObject, JValue},
    JNIEnv, JavaVM,
};
use slint::android::AndroidApp;

fn with_env<T>(app: &AndroidApp, f: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<T>) -> Option<T> {
    // SAFETY: os ponteiros vêm do AndroidApp e valem enquanto a atividade existir.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }.ok()?;
    let mut env = vm.attach_current_thread().ok()?;
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let result = env.with_local_frame(16, |env| f(env, &activity));
    if result.is_err() {
        let _ = env.exception_clear();
    }
    result.ok()
}

pub fn has_access(app: &AndroidApp) -> bool {
    with_env(app, |env, _| env.call_static_method("android/os/Environment", "isExternalStorageManager", "()Z", &[])?.z())
        .unwrap_or(false)
}

pub fn request_access(app: &AndroidApp) {
    with_env(app, |env, activity| {
        let action = env.new_string("android.settings.MANAGE_APP_ALL_FILES_ACCESS_PERMISSION")?;
        let address = env.new_string("package:app.caderno.notas")?;
        let uri = env
            .call_static_method("android/net/Uri", "parse", "(Ljava/lang/String;)Landroid/net/Uri;", &[JValue::Object(&address)])?
            .l()?;
        let intent = env.new_object(
            "android/content/Intent",
            "(Ljava/lang/String;Landroid/net/Uri;)V",
            &[JValue::Object(&action), JValue::Object(&uri)],
        )?;
        env.call_method(activity, "startActivity", "(Landroid/content/Intent;)V", &[JValue::Object(&intent)])?;
        Ok(())
    });
}
