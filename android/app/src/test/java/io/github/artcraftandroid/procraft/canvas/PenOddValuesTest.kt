package io.github.artcraftandroid.procraft.canvas

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** What a pen may legally send, odd as some of it is, never fails a touch. */
class PenOddValuesTest {
    private val odd = listOf(Float.NaN, Float.POSITIVE_INFINITY, Float.NEGATIVE_INFINITY, -1f, 0f, 1.5f, 4096f, Float.MAX_VALUE)
    private val halfPi = (Math.PI / 2).toFloat()

    @Test
    fun a_lean_is_always_upright_to_flat() {
        for (tilt in odd) {
            for (orientation in odd) {
                val lean = penLean(tilt, orientation)
                assertTrue("$tilt $orientation: $lean", lean.isFinite() && lean in 0f..halfPi)
            }
        }
        // a plain lean is as before
        assertEquals(0.5f, penLean(0.5f, 0f), 1e-5f)
        assertEquals(0f, penLean(0f, 1f), 0f)
    }

    @Test
    fun a_sample_is_made_plain() {
        for (v in odd) {
            val s = penSample(10f, 20f, v, v, v, 5.0)
            assertTrue("$v: ${s.pressure}", s.pressure in 0f..1f)
            assertTrue("$v: ${s.tilt}", s.tilt.isFinite() && s.tilt in 0f..halfPi)
            assertTrue("$v: ${s.orientation}", s.orientation.isFinite())
            assertEquals(10f, s.x, 0f)
            assertEquals(5.0, s.timeMs, 0.0)
        }
        // a pressure not a number is a full press, past full is full, below none is none
        assertEquals(0f, plainPressure(Float.NaN), 0f)
        assertEquals(1f, plainPressure(4096f), 0f)
        assertEquals(0f, plainPressure(-1f), 0f)
        assertEquals(0.4f, plainPressure(0.4f), 0f)
    }

    @Test
    fun something_that_fails_is_told_once_and_left_off() {
        val told = mutableListOf<Throwable>()
        var calls = 0
        val guarded = Guarded<Any>({ Any() }) { told += it }
        assertEquals(1, guarded.use { 1 })
        assertNull(guarded.use<Int> { calls++; throw IllegalStateException("inconsistent event stream") })
        assertTrue(guarded.off)
        assertNull(guarded.use { calls++; 2 })
        assertEquals(1, calls)
        assertEquals(1, told.size)
        // one that can't be made is off too, and the touch goes on
        val unmade = Guarded<Any>({ throw UnsupportedOperationException("no predictor") }) { told += it }
        assertNull(unmade.use { 3 })
        assertTrue(unmade.off)
        // one not to be had gives nothing, and is not off
        val none = Guarded<Any>({ null }) { told += it }
        assertNull(none.use { 4 })
        assertFalse(none.off)
        assertEquals(2, told.size)
    }

    @Test
    fun a_pens_ranges_are_told_odd_ones_marked() {
        val said = penRangesFacts(
            listOf(
                PenRange("AXIS_PRESSURE", 0f, 1f, 0f, 0f),
                PenRange("AXIS_TILT", 0f, 0f, 0f, 0f),
                PenRange("AXIS_ORIENTATION", Float.NaN, 1f, 0f, 0f),
            ),
            systemPredicts = true,
        )
        assertTrue(said, said.contains("AXIS_PRESSURE 0.00 to 1.00, fuzz"))
        assertTrue(said, said.contains("AXIS_TILT 0.00 to 0.00 (empty)"))
        assertTrue(said, said.contains("AXIS_ORIENTATION NaN to 1.00 (not numbers)"))
        assertTrue(said, said.contains("the system offers its predictor for it (not used)"))
        assertEquals("its ranges: none said; no system predictor", penRangesFacts(emptyList(), null))
    }
}
