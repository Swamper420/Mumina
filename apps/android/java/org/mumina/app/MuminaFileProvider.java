package org.mumina.app;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.Context;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.Environment;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;

import java.io.File;
import java.io.FileNotFoundException;
import java.io.IOException;

/**
 * Read-only {@code content://} access to files Mumina saved (downloads, pictures, cache), so
 * other apps can open them. Only paths under the app's own directories and its public
 * {@code Download/Mumina} and {@code Pictures/Mumina} folders are served.
 */
public class MuminaFileProvider extends ContentProvider {
    static Uri uriFor(Context context, File file) {
        return new Uri.Builder()
                .scheme("content")
                .authority(context.getPackageName() + ".files")
                .path(file.getAbsolutePath())
                .build();
    }

    private File fileFor(Uri uri) throws FileNotFoundException {
        String path = uri.getPath();
        if (path == null) {
            throw new FileNotFoundException("no path");
        }
        File file;
        try {
            file = new File(path).getCanonicalFile();
        } catch (IOException e) {
            throw new FileNotFoundException(path);
        }
        Context c = getContext();
        File[] roots = {
            new File(c.getCacheDir(), "mumina-update"),
            new File(c.getCacheDir(), "exports"),
            new File(c.getFilesDir(), "cache/mumina-update"),
            new File(c.getFilesDir(), "cache/exports"),
            new File(c.getFilesDir(), "logs"),
            new File(Environment.getExternalStoragePublicDirectory(
                    Environment.DIRECTORY_DOWNLOADS), "Mumina"),
            new File(Environment.getExternalStoragePublicDirectory(
                    Environment.DIRECTORY_PICTURES), "Mumina"),
        };
        for (File root : roots) {
            if (root == null) {
                continue;
            }
            try {
                String r = root.getCanonicalPath() + File.separator;
                if (file.getPath().startsWith(r)) {
                    return file;
                }
            } catch (IOException ignored) {
                // Try the next root.
            }
        }
        throw new FileNotFoundException("not shared: " + path);
    }

    @Override
    public boolean onCreate() {
        return true;
    }

    @Override
    public ParcelFileDescriptor openFile(Uri uri, String mode) throws FileNotFoundException {
        return ParcelFileDescriptor.open(fileFor(uri), ParcelFileDescriptor.MODE_READ_ONLY);
    }

    @Override
    public String getType(Uri uri) {
        String path = uri.getPath();
        return MuminaActivity.mimeType(path == null ? "" : path);
    }

    @Override
    public Cursor query(Uri uri, String[] projection, String selection, String[] args, String sort) {
        File file;
        try {
            file = fileFor(uri);
        } catch (FileNotFoundException e) {
            return null;
        }
        String[] cols = {OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE};
        MatrixCursor cursor = new MatrixCursor(cols, 1);
        cursor.addRow(new Object[] {file.getName(), file.length()});
        return cursor;
    }

    @Override
    public Uri insert(Uri uri, ContentValues values) {
        throw new UnsupportedOperationException("read-only");
    }

    @Override
    public int delete(Uri uri, String selection, String[] args) {
        throw new UnsupportedOperationException("read-only");
    }

    @Override
    public int update(Uri uri, ContentValues values, String selection, String[] args) {
        throw new UnsupportedOperationException("read-only");
    }
}
