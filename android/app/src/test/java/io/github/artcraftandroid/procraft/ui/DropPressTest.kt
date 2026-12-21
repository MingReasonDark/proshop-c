package io.github.artcraftandroid.procraft.ui

import androidx.compose.ui.geometry.Offset
import io.github.artcraftandroid.procraft.core.PressTurn
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.Locale

class DropPressTest {
    /**
     * The core's reading of a colour button press gone down at (0, 0), as it decides it: armed at
     * 300 ms held still (let go then, the hold; dragged 6 points from where it went down, out),
     * dragged out at 12 points before that.
     */
    private class Reading : PressReading {
        val heard = mutableListOf<String>()
        var due: Double? = 300.0
        private var armed = false
        private var told = false

        override fun moved(x: Float, y: Float, ms: Double): PressTurn {
            heard += "moved %.2f,%.2f at %.0f".format(Locale.ROOT, x, y, ms)
            arm(ms)
            val away = kotlin.math.hypot(x, y)
            return tell(if (away >= if (armed) 6f else 12f) PressTurn.DRAG else PressTurn.NONE)
        }

        override fun tick(ms: Double): PressTurn {
            heard += "tick %.0f".format(Locale.ROOT, ms)
            arm(ms)
            return PressTurn.NONE
        }

        private fun arm(ms: Double) {
            if (due?.let { ms >= it } == true) armed = true
        }

        override fun lifted(ms: Double): PressTurn {
            heard += "lifted %.0f".format(Locale.ROOT, ms)
            arm(ms)
            return tell(if (armed) PressTurn.HOLD else PressTurn.TAP)
        }

        override fun armed() = armed && !told

        override fun due() = due.takeIf { !told && !armed }

        private fun tell(turn: PressTurn): PressTurn {
            if (told) return PressTurn.NONE
            if (turn != PressTurn.NONE) told = true
            return turn
        }
    }

    @Test
    fun aPhonesPixelsGoToTheCoreAsPointsSoItDragsOutAt12PointsNot12Pixels() {
        // 2.75 pixels a point: 27.5 pixels down is 10 points, short of dragging out
        val reading = Reading()
        val press = DropPress(reading, perPoint = 2.75f)
        assertEquals(PressTurn.NONE, press.moved(Offset(0f, 27.5f), 40))
        assertEquals("moved 0.00,10.00 at 40", reading.heard.first())
        assertFalse(press.armed())
        // 33 pixels: 12 points, out
        assertEquals(PressTurn.DRAG, press.moved(Offset(0f, 33f), 56))
        assertEquals("moved 0.00,12.00 at 56", reading.heard.last())
    }

    @Test
    fun itWaitsForThePointerUntilTheHoldIsDueAndThenArmsWithoutTelling() {
        val reading = Reading()
        val press = DropPress(reading, perPoint = 2f)
        assertEquals(200L, press.wait(100))
        assertEquals(1L, press.wait(299))
        // a time between two milliseconds rounds up; one already past waits a millisecond
        reading.due = 300.4
        assertEquals(1L, press.wait(300))
        assertEquals(1L, press.wait(400))
        // the wait ran out: the core hears the time and arms, telling nothing yet
        reading.due = 300.0
        assertEquals(PressTurn.NONE, press.waited(300))
        assertEquals("tick 300", reading.heard.last())
        assertTrue(press.armed())
        // armed, it waits for nothing more: the next move or lift decides it
        assertNull(press.wait(301))
    }

    @Test
    fun heldStillThenDraggedAShortWayItDragsOutAndLetGoItIsTheHold() {
        // held, then six points out: a drag, not the previous colour first
        val press = DropPress(Reading(), perPoint = 2f)
        assertEquals(PressTurn.NONE, press.waited(300))
        assertTrue(press.armed())
        assertEquals(PressTurn.NONE, press.moved(Offset(0f, 10f), 400))
        assertEquals(PressTurn.DRAG, press.moved(Offset(0f, 12f), 416))
        assertFalse(press.armed())
        // held and let go without dragging out: the hold
        val held = DropPress(Reading(), perPoint = 2f)
        assertEquals(PressTurn.NONE, held.waited(300))
        assertEquals(PressTurn.HOLD, held.lifted(450))
    }

    @Test
    fun aLiftIsTheCoresToCall() {
        val reading = Reading()
        val press = DropPress(reading, perPoint = 3f)
        assertEquals(PressTurn.NONE, press.moved(Offset(3f, 3f), 30))
        assertEquals(PressTurn.TAP, press.lifted(90))
        assertEquals(listOf("moved 1.00,1.00 at 30", "lifted 90"), reading.heard)
    }
}
