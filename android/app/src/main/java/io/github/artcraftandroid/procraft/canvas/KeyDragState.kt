package io.github.artcraftandroid.procraft.canvas

/** What a mouse or pen dragged with a key held does to the view, as on the desktop. */
internal enum class KeyDragMode { PAN, ZOOM, TURN }

/** The turn key let go within this, with no drag, is a tap: it turns the canvas a step (the desktop's). */
internal const val R_TAP_MS = 300L

/**
 * The keys held for dragging the view (as bound in Prefs: Space, Ctrl+Space and R as they come)
 * and the drag under way, if one is: the pan key dragged pans, the zoom key zooms, the turn key
 * turns (Shift besides it snaps to 15° steps), the middle button pans. Pan and zoom tapped do
 * nothing (Q is the QuickMenu); the turn key tapped turns a step. A key's repeats change nothing.
 */
internal class KeyDragState {
    var panHeld = false
        private set
    var zoomHeld = false
        private set
    var turnHeld = false
        private set
    var shiftHeld = false

    /** The turn key has turned the canvas by dragging since it went down: no tap turn on top. */
    private var turnDragged = false
    private var turnDownAt = 0L

    /** The drag under way and its pointer, and where it last was (window pixels). */
    var active: KeyDragMode? = null
        private set
    var pointerId = -1
        private set
    var lastX = 0f
        private set
    var lastY = 0f
        private set

    fun panDown() {
        panHeld = true
    }

    /** The pan key let go: a pan drag under way goes on to its pointer's lift, as it did. */
    fun panUp() {
        panHeld = false
    }

    fun zoomDown() {
        zoomHeld = true
    }

    fun zoomUp() {
        zoomHeld = false
    }

    /** The turn key went down at [now] (event time, ms); false if it was already down (a repeat). */
    fun turnDown(now: Long): Boolean {
        if (turnHeld) return false
        turnHeld = true
        turnDragged = false
        turnDownAt = now
        return true
    }

    /** The turn key let go at [now]: true if it was a tap, turning the canvas a step. */
    fun turnUp(now: Long): Boolean {
        if (!turnHeld) return false
        turnHeld = false
        return !turnDragged && now - turnDownAt in 0 until R_TAP_MS
    }

    /** The turn key's hold ends with no tap (its keys changed under it, or the bindings did). */
    fun turnOff() {
        turnHeld = false
        turnDragged = true
    }

    /** What a press now drags: the turn key turns, else the zoom key zooms, else the pan key or the [middle] button pans. */
    fun modeFor(middle: Boolean): KeyDragMode? = when {
        turnHeld -> KeyDragMode.TURN
        zoomHeld -> KeyDragMode.ZOOM
        panHeld || middle -> KeyDragMode.PAN
        else -> null
    }

    fun begin(mode: KeyDragMode, id: Int, x: Float, y: Float) {
        active = mode
        pointerId = id
        lastX = x
        lastY = y
        if (mode == KeyDragMode.TURN) turnDragged = true
    }

    /** The drag's pointer at ([x], [y]): how far it moved since last. */
    fun moved(x: Float, y: Float): Pair<Float, Float> {
        val by = x - lastX to y - lastY
        lastX = x
        lastY = y
        return by
    }

    /** The drag ends (the button or its key let go, or the touch called off): what it was. */
    fun end(): KeyDragMode? {
        val was = active
        active = null
        pointerId = -1
        return was
    }

    /** Every key let go where nothing heard it (the window lost the focus): no tap follows. */
    fun clear() {
        panHeld = false
        zoomHeld = false
        turnHeld = false
        shiftHeld = false
        turnDragged = true
    }
}
