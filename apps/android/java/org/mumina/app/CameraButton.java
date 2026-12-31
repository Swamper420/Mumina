package org.mumina.app;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.LinearGradient;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.Shader;
import android.view.View;

/** Round camera controls drawn on the same 32-unit grid as the Slint icons. */
final class CameraButton extends View {
    static final int SHUTTER = 0, RECORD = 1, STOP = 2, FLIP = 3, CLOSE = 4, FLASH = 5,
            FLASH_AUTO = 6, FLASH_OFF = 7;

    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Path bolt = new Path();
    private final Shader silver = glass(0xffffffff, 0xffddefff, 0xff95b6d3, 0xffeefaff);
    private final Shader blue = glass(0xffd5ffff, 0xff5bd4ff, 0xff1682e8, 0xff61ddff);
    private final Shader red = glass(0xffffe3ce, 0xffff7969, 0xffe02a29, 0xffff6652);
    private final Shader gold = glass(0xfffffac9, 0xffffe165, 0xfff6970b, 0xffffd759);
    private int kind;

    CameraButton(Context context, int kind, String name, OnClickListener click) {
        super(context);
        paint.setStrokeCap(Paint.Cap.ROUND);
        paint.setStrokeJoin(Paint.Join.ROUND);
        bolt.moveTo(16, 6);
        bolt.lineTo(22, 6);
        bolt.lineTo(17, 14);
        bolt.lineTo(22, 14);
        bolt.lineTo(11, 27);
        bolt.lineTo(14, 18);
        bolt.lineTo(10, 18);
        bolt.close();
        show(kind, name);
        setOnClickListener(click);
    }

    private static Shader glass(int top, int reflection, int shade, int bottom) {
        return new LinearGradient(0, 3, 0, 29, new int[]{top, reflection, shade, bottom},
                new float[]{0, 0.47f, 0.49f, 1}, Shader.TileMode.CLAMP);
    }

    void show(int kind, String name) {
        this.kind = kind;
        setContentDescription(name);
        invalidate();
    }

    @Override protected void drawableStateChanged() {
        super.drawableStateChanged();
        invalidate();
    }

    @Override protected void onDraw(Canvas canvas) {
        float s = Math.min(getWidth(), getHeight());
        canvas.translate((getWidth() - s) / 2, (getHeight() - s) / 2);
        canvas.scale(s / 32, s / 32);
        paint.setStyle(Paint.Style.FILL);
        paint.setShader(null);
        paint.setColor(isPressed() ? 0xff184a79 : 0xcc0b1826);
        canvas.drawCircle(16, 16, 15.5f, paint);
        paint.setAlpha(255);
        paint.setShader(silver);
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(kind <= STOP ? 2 : 0.75f);
        canvas.drawCircle(16, 16, 15, paint);
        if (isPressed()) canvas.scale(0.86f, 0.86f, 16, 16);
        if (kind <= STOP) {
            paint.setStyle(Paint.Style.FILL);
            paint.setShader(kind == SHUTTER ? silver : red);
            if (kind == STOP) canvas.drawRoundRect(9, 9, 23, 23, 2, 2, paint);
            else canvas.drawCircle(16, 16, 12, paint);
        } else if (kind == CLOSE) {
            paint.setStrokeWidth(3.5f);
            canvas.drawLine(10, 10, 22, 22, paint);
            canvas.drawLine(22, 10, 10, 22, paint);
        } else if (kind == FLIP) {
            paint.setStrokeWidth(2.5f);
            arrow(canvas);
            canvas.rotate(180, 16, 16);
            paint.setShader(blue);
            arrow(canvas);
        } else {
            paint.setStyle(Paint.Style.FILL);
            paint.setShader(kind == FLASH_OFF ? silver : gold);
            canvas.drawPath(bolt, paint);
            if (kind == FLASH_OFF) {
                paint.setShader(red);
                paint.setStrokeWidth(3);
                canvas.drawLine(8, 8, 24, 24, paint);
            } else if (kind == FLASH_AUTO) {
                paint.setShader(silver);
                paint.setTextSize(8);
                paint.setFakeBoldText(true);
                canvas.drawText("A", 19, 25, paint);
            }
        }
    }

    private void arrow(Canvas canvas) {
        canvas.drawArc(8, 8, 24, 24, 190, 130, false, paint);
        canvas.drawLine(23, 12, 23, 7, paint);
        canvas.drawLine(23, 12, 18, 12, paint);
    }
}
