//! Foreground match feedback. Uses the existing Android VM, bounded local JNI
//! references and a short one-shot effect. It respects system haptic settings.
use jni::{
    JNIEnv,
    errors::Result,
    objects::{JObject, JValue},
};

// AndroidApp::set_window_flags takes the activity write lock. During match
// entry the event loop can hold a read lock while waiting for this system
// and the asset workers. Post to the Java UI thread without taking that lock.
pub(super) fn keep_awake(enabled: bool) {
    if let Err(error) = with_activity(|env, activity| {
        env.call_method(
            activity,
            "setMatchKeepAwake",
            "(Z)V",
            &[JValue::Bool(u8::from(enabled))],
        )?;
        Ok(())
    }) {
        bevy::log::warn!("Match screen wake policy unavailable: {error}");
    }
}

fn with_activity(action: impl FnOnce(&mut JNIEnv, &JObject) -> Result<()>) -> Result<()> {
    let Some(app) = bevy::android::ANDROID_APP.get() else {
        return Ok(());
    };
    let vm = app.vm_as_ptr();
    let activity = app.activity_as_ptr();
    if vm.is_null() || activity.is_null() {
        return Err(jni::errors::Error::NullPtr("Android activity"));
    }
    // AndroidApp owns these valid VM/global activity references for this call.
    let vm = unsafe { jni::JavaVM::from_raw(vm.cast()) }?;
    let mut env = vm.attach_current_thread()?;
    let activity = unsafe { JObject::from_raw(activity.cast()) };
    let result = env.with_local_frame(32, |env| action(env, &activity));
    // A denied/unavailable system service must not poison later JNI calls.
    if env.exception_check()? {
        env.exception_clear()?;
    }
    result
}

pub(super) fn match_found() {
    if let Err(error) = with_activity(|env, activity| {
        let resolver = env
            .call_method(
                activity,
                "getContentResolver",
                "()Landroid/content/ContentResolver;",
                &[],
            )?
            .l()?;
        let key = env.new_string("haptic_feedback_enabled")?;
        let enabled = env
            .call_static_method(
                "android/provider/Settings$System",
                "getInt",
                "(Landroid/content/ContentResolver;Ljava/lang/String;I)I",
                &[
                    JValue::Object(&resolver),
                    JValue::Object(key.as_ref()),
                    JValue::Int(1),
                ],
            )?
            .i()?;
        if enabled == 0 {
            return Ok(());
        }
        let name = env.new_string("vibrator")?;
        let vibrator = env
            .call_method(
                activity,
                "getSystemService",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                &[JValue::Object(name.as_ref())],
            )?
            .l()?;
        if vibrator.is_null() || !env.call_method(&vibrator, "hasVibrator", "()Z", &[])?.z()? {
            return Ok(());
        }
        let effect = env
            .call_static_method(
                "android/os/VibrationEffect",
                "createOneShot",
                "(JI)Landroid/os/VibrationEffect;",
                &[JValue::Long(80), JValue::Int(-1)],
            )?
            .l()?;
        env.call_method(
            &vibrator,
            "vibrate",
            "(Landroid/os/VibrationEffect;)V",
            &[JValue::Object(&effect)],
        )?;
        Ok(())
    }) {
        bevy::log::warn!("Match-found haptic unavailable: {error}");
    }
}
