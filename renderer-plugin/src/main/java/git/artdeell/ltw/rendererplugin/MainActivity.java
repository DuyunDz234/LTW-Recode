package git.artdeell.ltw.rendererplugin;

import android.Manifest;
import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.provider.Settings;

import java.io.File;

import git.artdeell.ltw.rendererplugin.telemetry.LtwConfig;
import git.artdeell.ltw.rendererplugin.telemetry.StorageSetup;

/** Thin launcher activity: hosts RustUiView and forwards the storage permission flow. */
public class MainActivity extends Activity implements RustUiView.PermissionHost {

    private static final int REQUEST_LEGACY_STORAGE = 1;

    private RustUiView view;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        getWindow().setStatusBarColor(0xFF0B0E14);
        getWindow().setNavigationBarColor(0xFF0B0E14);
        view = new RustUiView(this, this);
        setContentView(view);
    }

    @Override
    protected void onResume() {
        super.onResume();
        view.notifyResumed();
        ensureStorageLayout();
    }

    @Override
    protected void onPause() {
        view.notifyPaused();
        super.onPause();
    }

    @Override
    public void onPermissionRequested() {
        requestStorageAccess();
    }

    private boolean hasStorageAccess() {
        if (Build.VERSION.SDK_INT >= 30) {
            return Environment.isExternalStorageManager();
        }
        if (Build.VERSION.SDK_INT >= 23) {
            return checkSelfPermission(Manifest.permission.READ_EXTERNAL_STORAGE)
                    == PackageManager.PERMISSION_GRANTED;
        }
        return true;
    }

    private void requestStorageAccess() {
        if (Build.VERSION.SDK_INT >= 30) {
            if (Environment.isExternalStorageManager()) {
                view.onPermissionResult(true);
                return;
            }
            try {
                Intent intent = new Intent(
                        Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
                        Uri.parse("package:" + getPackageName()));
                startActivity(intent);
            } catch (Exception e) {
                try {
                    startActivity(new Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION));
                } catch (Exception ignored) {
                }
            }
        } else if (Build.VERSION.SDK_INT >= 23) {
            if (checkSelfPermission(Manifest.permission.READ_EXTERNAL_STORAGE)
                    == PackageManager.PERMISSION_GRANTED) {
                view.onPermissionResult(true);
            } else {
                requestPermissions(
                        new String[]{Manifest.permission.READ_EXTERNAL_STORAGE},
                        REQUEST_LEGACY_STORAGE);
            }
        } else {
            view.onPermissionResult(true);
        }
    }

    @Override
    public void onRequestPermissionsResult(int requestCode, String[] permissions, int[] grantResults) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults);
        if (requestCode == REQUEST_LEGACY_STORAGE) {
            boolean granted = grantResults.length > 0
                    && grantResults[0] == PackageManager.PERMISSION_GRANTED;
            view.onPermissionResult(granted);
        }
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        view.onPermissionResult(hasStorageAccess());
    }

    private void ensureStorageLayout() {
        if (!hasStorageAccess()) {
            return;
        }
        try {
            File base = new File(StorageSetup.DEFAULT_BASE);
            StorageSetup.ensureLtwDirs(base);
            LtwConfig.ensureDefaultConf(base, new StringBuilder());
        } catch (Throwable ignored) {
        }
        view.onPermissionResult(true);
    }
}
