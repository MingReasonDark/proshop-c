package io.github.artcraftandroid.procraft.canvas

import org.junit.Assert.assertEquals
import org.junit.Test

/**
 * The side bar takes the middle of its side: a window above or below it reaches the screen's
 * edge, and beside it stops clear of it, whichever side it is on.
 */
class SideBarClearTest {
    // a 1600-wide screen, the bar (gap included) 63 wide down the middle of a side
    private val rightBar = BarRect(1537f, 300f, 1600f, 700f)
    private val leftBar = BarRect(0f, 300f, 63f, 700f)

    @Test
    fun aboveAndBelowTheBarTheWindowReachesTheEdge() {
        // right-hand bar: flush right above it and below it
        assertEquals(1216f, clearOfSideBar(1216f, 0f, 384f, 200f, rightBar, 1600f))
        assertEquals(1216f, clearOfSideBar(1216f, 800f, 384f, 200f, rightBar, 1600f))
        // left-hand bar: flush left above it and below it
        assertEquals(0f, clearOfSideBar(0f, 0f, 384f, 200f, leftBar, 1600f))
        assertEquals(0f, clearOfSideBar(0f, 800f, 384f, 200f, leftBar, 1600f))
        // just touching the bar's top or bottom is not overlapping it
        assertEquals(1216f, clearOfSideBar(1216f, 100f, 384f, 200f, rightBar, 1600f))
        assertEquals(0f, clearOfSideBar(0f, 700f, 384f, 200f, leftBar, 1600f))
    }

    @Test
    fun besideTheBarTheWindowStopsClearOfIt() {
        assertEquals(1537f - 384f, clearOfSideBar(1216f, 400f, 384f, 200f, rightBar, 1600f))
        assertEquals(63f, clearOfSideBar(0f, 400f, 384f, 200f, leftBar, 1600f))
        // no bar, or a window nowhere near it: as it was
        assertEquals(1216f, clearOfSideBar(1216f, 400f, 384f, 200f, null, 1600f))
        assertEquals(600f, clearOfSideBar(600f, 400f, 384f, 200f, rightBar, 1600f))
    }
}
