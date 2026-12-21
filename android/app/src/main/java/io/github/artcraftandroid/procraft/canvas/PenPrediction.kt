package io.github.artcraftandroid.procraft.canvas

import android.annotation.SuppressLint
import android.content.Context
import android.os.Build
import android.view.InputDevice
import androidx.input.motionprediction.MotionEventPredictor
import androidx.input.motionprediction.common.Configuration
import androidx.input.motionprediction.kalman.KalmanMotionEventPredictor

/**
 * Something the touches lean on that may fail on some systems ([make]s it at first use): a failure
 * of it is told once ([tell]) and it is left off from then on, so a touch never fails with it.
 */
internal class Guarded<P : Any>(private val make: () -> P?, private val tell: (Throwable) -> Unit) {
    private var made: P? = null
    private var tried = false

    /** Whether it failed and is left off. */
    var off = false
        private set

    /** What [act] gives with it, or null when it is off, not to be had, or fails now. */
    fun <T> use(act: (P) -> T): T? {
        if (off) return null
        return try {
            if (!tried) {
                tried = true
                made = make()
            }
            made?.let(act)
        } catch (fault: RuntimeException) {
            off = true
            made = null
            tell(fault)
            null
        }
    }
}

/**
 * The stroke's prediction, the library's own filter whatever the system: from Android 14 the
 * library hands a pen's events to the system's predictor, a model run in native code that fingers
 * never reach and that some makers' systems are not known to carry well. A failure there is no
 * exception to catch: the app is gone at a pen's first touch.
 */
@SuppressLint("RestrictedApi")
internal fun libraryPredictor(context: Context): MotionEventPredictor =
    KalmanMotionEventPredictor(context, Configuration.getInstance().predictionStrategy())

/**
 * The ranges a pen's device says its axes give, for the log: the next log after a pen misbehaves
 * says what it sends. [ranges] are (axis name, min, max, fuzz, resolution).
 */
internal fun penRangesFacts(ranges: List<PenRange>, systemPredicts: Boolean?): String {
    val told = ranges.joinToString("; ") { r ->
        val odd = when {
            !r.min.isFinite() || !r.max.isFinite() -> " (not numbers)" // i18n: literal
            r.max <= r.min -> " (empty)"
            else -> ""
        }
        "%s %.3g to %.3g%s, fuzz %.3g, resolution %.3g".format(java.util.Locale.ROOT, r.axis, r.min, r.max, odd, r.fuzz, r.resolution) // i18n: literal
    }.ifEmpty { "none said" } // i18n: literal
    val system = when (systemPredicts) {
        true -> "the system offers its predictor for it (not used)" // i18n: literal
        false -> "the system offers no predictor for it" // i18n: literal
        null -> "no system predictor" // i18n: literal
    }
    return "its ranges: $told; $system" // i18n: literal
}

internal data class PenRange(val axis: String, val min: Float, val max: Float, val fuzz: Float, val resolution: Float)

/** The ranges of [device]'s axes from [source] a pen's strokes read. */
internal fun penRanges(device: InputDevice?, source: Int): List<PenRange> = device?.motionRanges.orEmpty()
    .filter { it.source and source != 0 && it.axis in PEN_AXES }
    .map { PenRange(android.view.MotionEvent.axisToString(it.axis), it.min, it.max, it.fuzz, it.resolution) }

private val PEN_AXES = setOf(
    android.view.MotionEvent.AXIS_PRESSURE,
    android.view.MotionEvent.AXIS_TILT,
    android.view.MotionEvent.AXIS_ORIENTATION,
    android.view.MotionEvent.AXIS_DISTANCE,
    android.view.MotionEvent.AXIS_SIZE,
    android.view.MotionEvent.AXIS_TOUCH_MAJOR,
)

/** Whether the system would predict for [deviceId]'s [source] (Android 14 on), null before it or if it can't say. */
internal fun systemPredicts(context: Context, deviceId: Int, source: Int): Boolean? {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.UPSIDE_DOWN_CAKE) return null
    return runCatching { android.view.MotionPredictor(context).isPredictionAvailable(deviceId, source) }.getOrNull()
}
