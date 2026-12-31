package org.mumina.app;

import android.view.Gravity;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewGroup;
import android.widget.PopupWindow;

/**
 * All fingers for a game of the arcade: steering with one thumb and braking with the other. Slint
 * follows a single finger, so while a game is played an invisible window over it takes the
 * touches. Everything here runs on the main thread.
 */
final class GameTouch {
    private static final int DOWN = 0, UP = 1, MOVE = 2, GONE = 3;

    private final MuminaActivity activity;
    private PopupWindow cover;

    GameTouch(MuminaActivity activity) { this.activity = activity; }

    void set(boolean on) {
        if (!on) {
            if (cover != null) cover.dismiss();
            cover = null;
            return;
        }
        View decor = activity.getWindow().getDecorView();
        if (cover != null || activity.isFinishing() || decor.getWindowToken() == null) return;
        View view = new View(activity);
        view.setOnTouchListener((v, event) -> { touched(event); return true; });
        cover = new PopupWindow(view, ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT, false);
        cover.setClippingEnabled(false);
        cover.setSplitTouchEnabled(false);
        // Below the keyboard, which some games ask for.
        cover.setInputMethodMode(PopupWindow.INPUT_METHOD_NEEDED);
        cover.showAtLocation(decor, Gravity.NO_GRAVITY, 0, 0);
    }

    private void touched(MotionEvent event) {
        int[] window = new int[2];
        activity.getWindow().getDecorView().getLocationOnScreen(window);
        float dx = event.getRawX() - event.getX() - window[0];
        float dy = event.getRawY() - event.getY() - window[1];
        int kind;
        switch (event.getActionMasked()) {
            case MotionEvent.ACTION_DOWN:
            case MotionEvent.ACTION_POINTER_DOWN: kind = DOWN; break;
            case MotionEvent.ACTION_UP:
            case MotionEvent.ACTION_POINTER_UP: kind = UP; break;
            case MotionEvent.ACTION_MOVE: kind = MOVE; break;
            case MotionEvent.ACTION_CANCEL: kind = GONE; break;
            default: return;
        }
        // These are about all fingers, the others about one.
        boolean all = kind == MOVE || kind == GONE;
        for (int i = all ? 0 : event.getActionIndex();
                i < (all ? event.getPointerCount() : event.getActionIndex() + 1); i++) {
            activity.nativeGameTouch(event.getPointerId(i), kind,
                    event.getX(i) + dx, event.getY(i) + dy);
        }
    }
}
