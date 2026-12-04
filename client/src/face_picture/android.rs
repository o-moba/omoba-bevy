//! Bridge to the Android Storage Access Framework; runs only on the import worker.
use super::{MAX_FILE, PickError};
use jni::objects::{JByteArray, JObject, JValue};

pub(super) fn pick() -> Result<Option<Vec<u8>>, PickError> {
    let app = bevy::android::ANDROID_APP.get().ok_or(PickError::Picker)?;
    // AndroidApp owns the VM and this global Activity reference during the call.
    let vm =
        unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) }.map_err(|_| PickError::Picker)?;
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let mut env = vm.attach_current_thread().map_err(|_| PickError::Picker)?;
    let result = (|| {
        let uri = env
            .call_method(&activity, "chooseFaceDocument", "()Landroid/net/Uri;", &[])
            .and_then(|v| v.l())
            .map_err(|_| PickError::Picker)?;
        if uri.is_null() {
            return Ok(None);
        }
        let bytes = env
            .call_method(
                &activity,
                "readFaceDocument",
                "(Landroid/net/Uri;I)[B",
                &[JValue::Object(&uri), JValue::Int(MAX_FILE as i32)],
            )
            .and_then(|v| v.l())
            .map_err(|_| PickError::File)?;
        env.convert_byte_array(JByteArray::from(bytes))
            .map(Some)
            .map_err(|_| PickError::File)
    })();
    // A closed provider or unavailable picker must not poison later JNI calls.
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_clear();
    }
    result
}
