package git.artdeell.ltw.rendererplugin;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.os.Handler;
import android.os.Looper;
import android.view.MotionEvent;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.View;
import android.view.WindowInsets;

import java.nio.ByteBuffer;

/** Thin host view: owns the Surface and delegates all rendering to libltwui.so (Rust). */
public class RustUiView extends SurfaceView implements SurfaceHolder.Callback {

    static {
        System.loadLibrary("ltwui");
    }

    public interface PermissionHost {
        void onPermissionRequested();
    }

    private final PermissionHost host;
    private final Handler mainHandler = new Handler(Looper.getMainLooper());
    private Thread renderThread;
    private volatile boolean running;
    private Bitmap bitmap;
    private ByteBuffer buffer;
    private int width;
    private int height;

    public RustUiView(Context context, PermissionHost host) {
        super(context);
        this.host = host;
        getHolder().addCallback(this);
        setOnApplyWindowInsetsListener(new OnApplyWindowInsetsListener() {
            @Override
            public WindowInsets onApplyWindowInsets(View v, WindowInsets insets) {
                nativeSetInsets(insets.getSystemWindowInsetTop(), insets.getSystemWindowInsetBottom());
                return insets;
            }
        });
        nativeInit(this);
    }

    @Override
    public void surfaceCreated(SurfaceHolder holder) {
        startRenderThread();
    }

    @Override
    public void surfaceChanged(SurfaceHolder holder, int format, int w, int h) {
        width = w;
        height = h;
        float density = getResources().getDisplayMetrics().density;
        nativeSurfaceChanged(w, h, density);
        ensureBuffer();
    }

    @Override
    public void surfaceDestroyed(SurfaceHolder holder) {
        stopRenderThread();
    }

    @Override
    public boolean onTouchEvent(MotionEvent event) {
        nativeTouch(event.getActionMasked(), event.getX(), event.getY());
        return true;
    }

    public void notifyResumed() {
        nativeOnResume();
    }

    public void notifyPaused() {
        nativeOnPause();
    }

    public void onPermissionResult(boolean granted) {
        nativeSetPermissionResult(granted);
    }

    private void ensureBuffer() {
        int size = width * height * 4;
        if (size <= 0) {
            return;
        }
        if (buffer == null || buffer.capacity() != size || bitmap == null
                || bitmap.getWidth() != width || bitmap.getHeight() != height) {
            buffer = ByteBuffer.allocateDirect(size);
            bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888);
        }
    }

    private void startRenderThread() {
        if (renderThread != null && renderThread.isAlive()) {
            return;
        }
        running = true;
        renderThread = new Thread(this::renderLoop, "ltwui-render");
        renderThread.start();
    }

    private void stopRenderThread() {
        running = false;
        Thread t = renderThread;
        renderThread = null;
        if (t != null) {
            try {
                t.join(1000);
            } catch (InterruptedException ignored) {
            }
        }
    }

    private void renderLoop() {
        while (running) {
            try {
                if (nativeIsDirty() && buffer != null && bitmap != null) {
                    buffer.rewind();
                    boolean ok = nativeRender(buffer);
                    if (ok) {
                        buffer.rewind();
                        bitmap.copyPixelsFromBuffer(buffer);
                        SurfaceHolder holder = getHolder();
                        if (holder.getSurface() != null && holder.getSurface().isValid()) {
                            Canvas canvas = holder.lockCanvas();
                            if (canvas != null) {
                                canvas.drawBitmap(bitmap, 0.0f, 0.0f, null);
                                holder.unlockCanvasAndPost(canvas);
                            }
                        }
                    }
                    if (nativeConsumePermissionRequest() && host != null) {
                        mainHandler.post(new Runnable() {
                            @Override
                            public void run() {
                                host.onPermissionRequested();
                            }
                        });
                    }
                } else {
                    Thread.sleep(16);
                }
            } catch (InterruptedException e) {
                return;
            } catch (Throwable ignored) {
            }
        }
    }

    private static native boolean nativeInit(Object view);

    private static native void nativeSurfaceChanged(int w, int h, float density);

    private static native void nativeSetInsets(int top, int bottom);

    private static native boolean nativeRender(ByteBuffer buffer);

    private static native void nativeTouch(int action, float x, float y);

    private static native boolean nativeIsDirty();

    private static native boolean nativeConsumePermissionRequest();

    private static native void nativeOnResume();

    private static native void nativeOnPause();

    private static native void nativeSetPermissionResult(boolean granted);
}
