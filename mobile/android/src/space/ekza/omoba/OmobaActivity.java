package space.ekza.omoba;

import android.app.NativeActivity;
import android.content.Intent;
import android.net.Uri;
import android.os.Looper;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.atomic.AtomicReference;

/** The game remains a NativeActivity. Only the platform owns the document picker and URI. */
public final class OmobaActivity extends NativeActivity {
    private static final int PICK_FACE = 0x0b0a;
    private final AtomicReference<CompletableFuture<Uri>> pending = new AtomicReference<>();

    // Called from a Bevy system. Never wait for the activity from a worker.
    public void setMatchKeepAwake(boolean enabled) {
        runOnUiThread(() -> {
            if (!isFinishing() && !isDestroyed()) {
                getWindow().getDecorView().setKeepScreenOn(enabled);
            }
        });
    }

    // Called from the game's import worker. Only the picker launch runs on the UI thread.
    public Uri chooseFaceDocument() throws InterruptedException, ExecutionException {
        if (Looper.myLooper() == Looper.getMainLooper()) {
            throw new IllegalStateException("Document picker requires a worker");
        }
        CompletableFuture<Uri> result = new CompletableFuture<>();
        if (!pending.compareAndSet(null, result)) {
            throw new IllegalStateException("Document picker already open");
        }
        try {
            runOnUiThread(() -> {
                if (isFinishing() || isDestroyed()) {
                    result.complete(null);
                    return;
                }
                Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT)
                    .addCategory(Intent.CATEGORY_OPENABLE)
                    .setType("image/*")
                    .putExtra(Intent.EXTRA_MIME_TYPES, new String[] {"image/png", "image/jpeg"});
                try {
                    startActivityForResult(intent, PICK_FACE);
                } catch (RuntimeException error) {
                    result.completeExceptionally(error);
                }
            });
            return result.get();
        } finally {
            pending.compareAndSet(result, null);
        }
    }

    @Override protected void onActivityResult(int request, int code, Intent data) {
        super.onActivityResult(request, code, data);
        CompletableFuture<Uri> result = pending.get();
        if (request == PICK_FACE && result != null) {
            if (code == RESULT_OK && (data == null || data.getData() == null)) {
                result.completeExceptionally(new IllegalStateException("Missing document URI"));
            } else {
                result.complete(code == RESULT_OK ? data.getData() : null);
            }
        }
    }

    @Override protected void onDestroy() {
        CompletableFuture<Uri> result = pending.getAndSet(null);
        if (result != null) {
            result.complete(null);
        }
        super.onDestroy();
    }

    // Called on the same worker. The temporary read grant is sufficient: the game stores a thumbnail.
    public byte[] readFaceDocument(Uri uri, int maxBytes) throws IOException {
        try (InputStream input = getContentResolver().openInputStream(uri)) {
            if (input == null) {
                throw new IOException("Could not open document");
            }
            ByteArrayOutputStream output = new ByteArrayOutputStream();
            byte[] buf = new byte[8192];
            for (int count; (count = input.read(buf)) != -1;) {
                if (output.size() + count > maxBytes) {
                    throw new IOException("Image is too large");
                }
                output.write(buf, 0, count);
            }
            return output.toByteArray();
        }
    }
}
