package io.github.artcraftandroid.procraft.canvas

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The bound keys held drag the view, tapped do their own thing, as on the desktop. */
class KeyDragStateTest {
    @Test
    fun panDragPansAndPanTapDoesNothing() {
        val keys = KeyDragState()
        assertNull(keys.modeFor(middle = false))
        assertEquals(KeyDragMode.PAN, keys.modeFor(middle = true))
        keys.panDown()
        assertEquals(KeyDragMode.PAN, keys.modeFor(middle = false))
        keys.begin(KeyDragMode.PAN, 1, 100f, 100f)
        assertEquals(10f to -5f, keys.moved(110f, 95f))
        assertEquals(KeyDragMode.PAN, keys.end())
        keys.panUp()
        assertNull(keys.modeFor(middle = false))
        // the zoom key zooms, and wins over the pan key held with it
        keys.panDown()
        keys.zoomDown()
        assertEquals(KeyDragMode.ZOOM, keys.modeFor(middle = false))
        keys.zoomUp()
        assertEquals(KeyDragMode.PAN, keys.modeFor(middle = false))
    }

    @Test
    fun turnDragTurnsAndTurnTapTurnsAStep() {
        val keys = KeyDragState()
        assertTrue(keys.turnDown(1000))
        assertFalse(keys.turnDown(1100)) // a repeat does not restart the tap
        assertEquals(KeyDragMode.TURN, keys.modeFor(middle = false))
        assertTrue(keys.turnUp(1200)) // tapped
        assertTrue(keys.turnDown(2000))
        assertFalse(keys.turnUp(2400)) // held: no step
        assertTrue(keys.turnDown(3000))
        keys.begin(KeyDragMode.TURN, 1, 0f, 0f)
        assertEquals(KeyDragMode.TURN, keys.end())
        assertFalse(keys.turnUp(3100)) // it turned by dragging: no step on top
        // the turn key wins over the zoom and pan keys, as R did over Space
        keys.panDown()
        keys.zoomDown()
        keys.turnDown(4000)
        assertEquals(KeyDragMode.TURN, keys.modeFor(middle = true))
        keys.clear()
        assertNull(keys.modeFor(middle = false))
        assertFalse(keys.turnUp(4100))
    }
}
