package io.github.artcraftandroid.procraft.canvas

import android.view.MotionEvent
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class JoinedTouchTest {
    private fun ids(vararg id: Int) = id

    private fun pointerAction(action: Int, index: Int) = action or (index shl MotionEvent.ACTION_POINTER_INDEX_SHIFT)

    /** What [cut] was: its action and the indices it kept. */
    private fun assertCut(action: Int, keep: IntArray, cut: JoinedTouch.Cut?) {
        requireNotNull(cut) { "the canvas got nothing" }
        assertEquals(action, cut.action)
        assertArrayEquals(keep, cut.keep)
    }

    @Test
    fun a_touch_on_the_canvas_with_the_modify_button_held_reaches_it_alone() {
        // the modify button held by pointer 0, a finger or the pen (1) lands on the canvas: the
        // canvas hears it as a first landing, its moves and its lift, never the held finger
        val j = JoinedTouch()
        assertCut(MotionEvent.ACTION_DOWN, intArrayOf(1), j.cut(MotionEvent.ACTION_POINTER_DOWN, 1, ids(0, 1), handed = false))
        assertCut(MotionEvent.ACTION_MOVE, intArrayOf(1), j.cut(MotionEvent.ACTION_MOVE, 0, ids(0, 1), handed = false))
        assertCut(MotionEvent.ACTION_UP, intArrayOf(1), j.cut(MotionEvent.ACTION_POINTER_UP, 1, ids(0, 1), handed = false))
        // the button let go after: nothing of it
        assertNull(j.cut(MotionEvent.ACTION_UP, 0, ids(0), handed = false))
        // the button let go first: its lift is left out, the canvas's touch goes on
        assertCut(MotionEvent.ACTION_DOWN, intArrayOf(1), j.cut(MotionEvent.ACTION_POINTER_DOWN, 1, ids(4, 5), handed = false))
        assertNull(j.cut(MotionEvent.ACTION_POINTER_UP, 0, ids(4, 5), handed = false))
        assertCut(MotionEvent.ACTION_MOVE, intArrayOf(0), j.cut(MotionEvent.ACTION_MOVE, 0, ids(5), handed = false))
        assertCut(MotionEvent.ACTION_UP, intArrayOf(0), j.cut(MotionEvent.ACTION_UP, 0, ids(5), handed = false))
        assertNull(j.cut(MotionEvent.ACTION_MOVE, 0, ids(5), handed = false))
    }

    @Test
    fun more_fingers_on_the_canvas_are_its_own_and_the_held_one_never() {
        val j = JoinedTouch()
        assertCut(MotionEvent.ACTION_DOWN, intArrayOf(1), j.cut(MotionEvent.ACTION_POINTER_DOWN, 1, ids(0, 1), handed = false))
        // a second finger on the canvas: the second of its two
        assertCut(pointerAction(MotionEvent.ACTION_POINTER_DOWN, 1), intArrayOf(1, 2), j.cut(MotionEvent.ACTION_POINTER_DOWN, 2, ids(0, 1, 2), handed = false))
        assertCut(MotionEvent.ACTION_MOVE, intArrayOf(1, 2), j.cut(MotionEvent.ACTION_MOVE, 0, ids(0, 1, 2), handed = false))
        assertCut(pointerAction(MotionEvent.ACTION_POINTER_UP, 0), intArrayOf(1, 2), j.cut(MotionEvent.ACTION_POINTER_UP, 1, ids(0, 1, 2), handed = false))
        assertCut(MotionEvent.ACTION_UP, intArrayOf(1), j.cut(MotionEvent.ACTION_POINTER_UP, 1, ids(0, 2), handed = false))
    }

    @Test
    fun a_touch_that_began_on_the_canvas_is_left_to_the_view_holding_it() {
        val j = JoinedTouch()
        assertNull(j.cut(MotionEvent.ACTION_DOWN, 0, ids(3), handed = false))
        // that view passes it on, a finger landing on the bar after it too
        assertNull(j.cut(MotionEvent.ACTION_POINTER_DOWN, 1, ids(3, 4), handed = true))
        assertNull(j.cut(MotionEvent.ACTION_MOVE, 0, ids(3, 4), handed = true))
        assertNull(j.cut(MotionEvent.ACTION_POINTER_UP, 0, ids(3, 4), handed = true))
        // moves and lifts of no touch it joined: nothing
        assertNull(j.cut(MotionEvent.ACTION_MOVE, 0, ids(4), handed = false))
        assertNull(j.cut(MotionEvent.ACTION_CANCEL, 0, ids(4), handed = false))
    }

    @Test
    fun a_joined_touch_called_off_by_the_system_is_called_off_on_the_canvas() {
        val j = JoinedTouch()
        assertCut(MotionEvent.ACTION_DOWN, intArrayOf(1), j.cut(MotionEvent.ACTION_POINTER_DOWN, 1, ids(0, 1), handed = false))
        assertCut(MotionEvent.ACTION_CANCEL, intArrayOf(1), j.cut(MotionEvent.ACTION_CANCEL, 0, ids(0, 1), handed = false))
        assertNull(j.cut(MotionEvent.ACTION_MOVE, 0, ids(0, 1), handed = false))
    }
}
