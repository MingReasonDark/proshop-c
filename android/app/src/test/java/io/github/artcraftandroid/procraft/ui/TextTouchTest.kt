package io.github.artcraftandroid.procraft.ui

import androidx.compose.ui.geometry.Offset
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class TextTouchTest {
    @Test
    fun aTouchOnTheTextLeavesTheStyleSheetInTheKeyboardsPlace() {
        assertFalse(textTouchBringsKeyboard(styleOpen = true))
        assertTrue(textTouchBringsKeyboard(styleOpen = false))
    }

    @Test
    fun quickTapsOnTheTextCountOneTwoThreeThenStartAgain() {
        val at = Offset(100f, 50f)
        fun next(before: Int, gap: Long, where: Offset = at) = tapsCounted(before, 1000L, at, 1000L + gap, where, 300L, 50f)
        assertEquals(1, next(0, 100))
        assertEquals(2, next(1, 100))
        assertEquals(3, next(2, 300))
        // after three, the fourth is a first again
        assertEquals(1, next(3, 100))
        // too late or too far: a first
        assertEquals(1, next(1, 301))
        assertEquals(1, next(2, 100, Offset(100f, 101f)))
        assertEquals(2, next(1, 100, Offset(130f, 90f)))
    }

    @Test
    fun aTapOutsideTheTextBoxCancelsTypingAndASecondEndsTheEdit() {
        // one finger tapped: typing cancelled, the edit goes on
        assertEquals(OutsideTextTouch.CANCEL_TYPING, outsideTextTouch(most = 1, tapped = true, gesturing = false, tapsInRow = 1))
        // a second such tap in a row: the edit ends, keeping the text
        assertEquals(OutsideTextTouch.END_EDITING, outsideTextTouch(most = 1, tapped = true, gesturing = false, tapsInRow = 2))
        // a drag or a long press outside only cancels typing, however many came before
        assertEquals(OutsideTextTouch.CANCEL_TYPING, outsideTextTouch(most = 1, tapped = false, gesturing = false, tapsInRow = 0))
        // two fingers tapped undo and three redo, as on the canvas
        assertEquals(OutsideTextTouch.UNDO, outsideTextTouch(most = 2, tapped = true, gesturing = false, tapsInRow = 0))
        assertEquals(OutsideTextTouch.REDO, outsideTextTouch(most = 3, tapped = true, gesturing = false, tapsInRow = 0))
        // two fingers that moved the canvas, or a multi-finger touch that was no tap: nothing more
        assertEquals(OutsideTextTouch.NONE, outsideTextTouch(most = 2, tapped = false, gesturing = true, tapsInRow = 0))
        assertEquals(OutsideTextTouch.NONE, outsideTextTouch(most = 2, tapped = false, gesturing = false, tapsInRow = 0))
        assertEquals(OutsideTextTouch.NONE, outsideTextTouch(most = 3, tapped = false, gesturing = false, tapsInRow = 0))
    }

    @Test
    fun twoFingersOutsideTheTextBoxPanPinchAndTurnTheCanvas() {
        val start = listOf(Offset(100f, 100f), Offset(200f, 100f))
        // both moved right and down together: a pan about their new middle, no spread or turn
        val pan = twoFingerStep(start, listOf(Offset(130f, 120f), Offset(230f, 120f)))!!
        assertEquals(Offset(180f, 120f), pan.pivot)
        assertEquals(Offset(30f, 20f), pan.pan)
        assertEquals(1f, pan.scale, 0.001f)
        assertEquals(0f, pan.rotation, 0.001f)
        // spread twice as wide about the same middle: twice the scale, no pan
        val pinch = twoFingerStep(start, listOf(Offset(50f, 100f), Offset(250f, 100f)))!!
        assertEquals(Offset(0f, 0f), pinch.pan)
        assertEquals(2f, pinch.scale, 0.001f)
        // turned a quarter turn clockwise on screen (y down): a positive quarter turn
        val turn = twoFingerStep(start, listOf(Offset(150f, 50f), Offset(150f, 150f)))!!
        assertEquals(kotlin.math.PI.toFloat() / 2f, turn.rotation, 0.001f)
        assertEquals(1f, turn.scale, 0.001f)
        // a tap's small wander is not a gesture; a drag, a pinch or a turn past the slop is
        assertFalse(twoFingerMoved(start, listOf(Offset(103f, 102f), Offset(202f, 101f)), 18f))
        assertTrue(twoFingerMoved(start, listOf(Offset(130f, 100f), Offset(230f, 100f)), 18f))
        assertTrue(twoFingerMoved(start, listOf(Offset(90f, 100f), Offset(210f, 100f)), 18f))
        assertTrue(twoFingerMoved(start, listOf(Offset(100f, 90f), Offset(200f, 110f)), 18f))
    }
}
