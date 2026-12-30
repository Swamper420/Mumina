package org.mumina.app;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.RectF;
import android.view.View;

/** The round buttons of {@link CameraActivity}, drawn here: there are no icon resources. */
final class CameraButton extends View {
    static final int SHUTTER = 0, RECORD = 1, STOP = 2, FLIP = 3, CLOSE = 4, FLASH = 5,
            FLASH_AUTO = 6, FLASH_OFF = 7;
    private static final int RED = 0xffe03c32;

    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Path path = new Path();
    private int kind;

    CameraButton(Context context, int kind, String name, OnClickListener click) {
        super(context);
        show(kind, name);
        setOnClickListener(click);
    }

    void show(int kind, String name) {
        this.kind = kind;
        setContentDescription(name);
        invalidate();
    }

    /** Pressed or not any more. */
    @Override protected void drawableStateChanged() {
        super.drawableStateChanged();
        invalidate();
    }

    @Override protected void onDraw(Canvas canvas) {
        float s = Math.min(getWidth(), getHeight());
        canvas.translate((getWidth() - s) / 2, (getHeight() - s) / 2);
        paint.setStyle(Paint.Style.FILL);
        if (kind > STOP) {
            paint.setColor(isPressed() ? 0x90284b6e : 0x70000000);
            canvas.drawCircle(s / 2, s / 2, s / 2 - 1, paint);
            icon(canvas, s);
            return;
        }
        line(s * 0.055f, Color.WHITE);
        canvas.drawCircle(s / 2, s / 2, s * 0.46f, paint);
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(kind == SHUTTER ? isPressed() ? 0xffa0c8f0 : Color.WHITE : isPressed() ? 0xffa02820 : RED);
        if (kind == STOP) {
            float side = s * 0.19f;
            canvas.drawRoundRect(new RectF(s / 2 - side, s / 2 - side, s / 2 + side, s / 2 + side),
                    s * 0.05f, s * 0.05f, paint);
        } else {
            canvas.drawCircle(s / 2, s / 2, s * 0.38f, paint);
        }
    }

    private void line(float width, int color) {
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(width);
        paint.setStrokeCap(Paint.Cap.ROUND);
        paint.setStrokeJoin(Paint.Join.ROUND);
        paint.setColor(color);
    }

    private void icon(Canvas canvas, float s) {
        line(s * 0.045f, Color.WHITE);
        path.reset();
        if (kind == CLOSE) {
            path.moveTo(s * 0.35f, s * 0.35f);
            path.lineTo(s * 0.65f, s * 0.65f);
            path.moveTo(s * 0.65f, s * 0.35f);
            path.lineTo(s * 0.35f, s * 0.65f);
        } else if (kind == FLIP) {
            // Two arrows chasing each other.
            RectF round = new RectF(s * 0.29f, s * 0.29f, s * 0.71f, s * 0.71f);
            path.addArc(round, 200, 130);
            path.addArc(round, 20, 130);
            arrow(s, 330, round);
            arrow(s, 150, round);
        } else {
            path.moveTo(s * 0.54f, s * 0.26f);
            path.lineTo(s * 0.36f, s * 0.53f);
            path.lineTo(s * 0.49f, s * 0.53f);
            path.lineTo(s * 0.45f, s * 0.74f);
            path.lineTo(s * 0.64f, s * 0.45f);
            path.lineTo(s * 0.51f, s * 0.45f);
            path.close();
            if (kind == FLASH) paint.setStyle(Paint.Style.FILL_AND_STROKE);
            if (kind == FLASH_OFF) {
                path.moveTo(s * 0.3f, s * 0.3f);
                path.lineTo(s * 0.7f, s * 0.7f);
            }
        }
        canvas.drawPath(path, paint);
        if (kind == FLASH_AUTO) {
            paint.setStyle(Paint.Style.FILL);
            paint.setTextSize(s * 0.24f);
            paint.setFakeBoldText(true);
            canvas.drawText("A", s * 0.64f, s * 0.76f, paint);
        }
    }

    /** The head of an arrow that runs clockwise and ends at {@code degrees}. */
    private void arrow(float s, float degrees, RectF round) {
        double at = Math.toRadians(degrees), along = at + Math.PI / 2;
        float r = round.width() / 2, size = s * 0.11f;
        float x = (float) (round.centerX() + r * Math.cos(at)), y = (float) (round.centerY() + r * Math.sin(at));
        for (double side : new double[]{0.75, -0.75}) {
            path.moveTo(x, y);
            path.lineTo((float) (x - size * Math.cos(along + side)), (float) (y - size * Math.sin(along + side)));
        }
    }
}
