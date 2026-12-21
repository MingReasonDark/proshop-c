package io.github.artcraftandroid.procraft.ui

import io.github.artcraftandroid.procraft.tr
import android.os.SystemClock
import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameMillis
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.artcraftandroid.procraft.canvas.CanvasViewModel
import io.github.artcraftandroid.procraft.canvas.CanvasViewModel.DropBand
import io.github.artcraftandroid.procraft.core.PressTurn
import kotlin.math.roundToInt

/**
 * A colour that can be dragged out onto the canvas to fill there (the colour button, or a swatch
 * with [swatch] giving its colour): tapped it does [onTap]; held still it is armed (ringed, so the
 * hold shows) and letting go then does [onHold], while dragging on from the hold pulls its colour
 * out; dragged straight away, its colour is pulled out just the same (of the colour button's
 * centre, or where the swatch was pressed) and goes with the finger, pen or mouse, filling where
 * it is let go below the top bar. Let go back on the top bar or on this colour itself, or
 * cancelled, it fills nothing (a fill already shown at rest is taken back). The core tells which
 * a press is ([DropPress]): a short drag out, or a hold and then a shorter one; a pause on the
 * way never gives the drag up.
 */
internal fun Modifier.dropSource(vm: CanvasViewModel, swatch: (() -> Int)? = null, onHold: (() -> Unit)? = null, onTap: () -> Unit): Modifier = composed {
    val tap by rememberUpdatedState(onTap)
    val hold by rememberUpdatedState(onHold)
    val colour by rememberUpdatedState(swatch)
    var origin by remember { mutableStateOf(Offset.Zero) }
    var centre by remember { mutableStateOf(Offset.Zero) }
    var sourceSize by remember { mutableStateOf(IntSize.Zero) }
    // held still long enough to drag out with a short move (or let go for the hold): ringed
    var armed by remember { mutableStateOf(false) }
    // on the canvas: in the window, less what the interface keeps clear of
    val corner = LocalClearance.current.corner
    drawBehind {
        if (!armed) return@drawBehind
        val inset = 1.5.dp.toPx()
        val ring = Size(size.width - inset * 2, size.height - inset * 2)
        val cornerRadius = CornerRadius(minOf(ring.width, ring.height) / 2f)
        drawRoundRect(Color.White.copy(alpha = 0.9f), Offset(inset, inset), ring, cornerRadius, style = Stroke(3.5.dp.toPx()))
        drawRoundRect(Pc.Accent, Offset(inset, inset), ring, cornerRadius, style = Stroke(2.dp.toPx()))
    }.onGloballyPositioned {
        origin = it.positionInRoot() - corner
        centre = origin + Offset(it.size.width / 2f, it.size.height / 2f)
        sourceSize = it.size
        // the colour button's centre: over the bars a dragged colour shrinks the further it is from it
        if (colour == null) vm.dropButton = centre
    }.pointerInput(vm) {
        awaitEachGesture {
            val down = awaitFirstDown()
            down.consume()
            armed = false
            // the core says what the press is: lifted, held, or moved far enough to drag (a swatch
            // holds only when holding does something)
            val holdMs = if (hold != null) viewConfiguration.longPressTimeoutMillis else null
            val press = DropPress.of(down.position, down.uptimeMillis, vm.density, colour != null, holdMs, viewConfiguration.touchSlop)
            var turn = PressTurn.NONE
            var pos = down.position
            var ms = down.uptimeMillis
            try {
                while (turn == PressTurn.NONE) {
                    val wait = press.wait(SystemClock.uptimeMillis())
                    val event = if (wait == null) awaitPointerEvent() else withTimeoutOrNull(wait) { awaitPointerEvent() }
                    if (event == null) {
                        // kept still until the hold came due: armed, waiting to be dragged or let go
                        turn = press.waited(SystemClock.uptimeMillis())
                        armed = press.armed()
                        continue
                    }
                    // another pointer's event (a second finger, the pen hovering in) isn't this press's
                    val c = event.changes.firstOrNull { it.id == down.id } ?: continue
                    pos = c.position
                    ms = c.uptimeMillis
                    // a cancelled touch ends already consumed; a lift doesn't, and a cancel is
                    // neither a tap nor a hold (read before consuming it ourselves)
                    val cancelled = !c.pressed && c.isConsumed
                    // the press is this colour's from the start: no panel or canvas gesture takes
                    // its moves from it while it is still deciding what it is
                    c.consume()
                    if (!c.pressed) {
                        turn = if (cancelled) PressTurn.NONE else press.lifted(ms)
                        break
                    }
                    turn = press.moved(pos, ms)
                    armed = press.armed()
                }
            } finally {
                armed = false
            }
            when (turn) {
                PressTurn.TAP -> tap()
                PressTurn.HOLD -> hold?.invoke()
                PressTurn.NONE -> Unit
                PressTurn.DRAG -> {
                    var at = origin + pos
                    // a mouse rests as a pen does (a little wobble still rests), not as a finger
                    val pen = down.type == PointerType.Stylus || down.type == PointerType.Eraser || down.type == PointerType.Mouse
                    val swatchRgb = colour?.invoke()
                    vm.dropDragStart(at, swatchRgb, pen, ms, from = if (swatchRgb == null) centre else origin + down.position)
                    var lifted = false
                    var ended = false
                    try {
                        while (true) {
                            // held still a moment, the colour comes to rest (a slide then sets the threshold)
                            val due = vm.dropRestDue()
                            val event = if (due == null) {
                                awaitPointerEvent()
                            } else {
                                withTimeoutOrNull((due - SystemClock.uptimeMillis()).coerceAtLeast(1L)) { awaitPointerEvent() }
                            }
                            if (event == null) {
                                vm.dropDragRest(SystemClock.uptimeMillis())
                                continue
                            }
                            val c = event.changes.firstOrNull { it.id == down.id } ?: continue
                            at = origin + c.position
                            if (!c.pressed) {
                                // cancelled (already consumed): put back, filling nothing
                                lifted = !c.isConsumed
                                c.consume()
                                break
                            }
                            c.consume()
                            vm.dropDragMove(at, c.uptimeMillis)
                        }
                        // let go on the top bar, or back on this colour itself (wherever Edit
                        // layout has put its bar), it is put back
                        val pad = 6.dp.toPx()
                        val backAtSource = sourceSize != IntSize.Zero &&
                            at.x in (origin.x - pad)..(origin.x + sourceSize.width + pad) &&
                            at.y in (origin.y - pad)..(origin.y + sourceSize.height + pad)
                        vm.dropDragEnd(at.takeIf { lifted && !backAtSource && it.y > Pc.barShown.value * vm.density })
                        ended = true
                    } finally {
                        // taken away mid-drag (the bar put away, the artwork closed): put back
                        if (!ended) vm.dropDragEnd(null)
                    }
                }
            }
        }
    }
}

/**
 * The colour being dragged out, as the core's [io.github.artcraftandroid.procraft.core.ColourBlob]
 * works it out each frame: a drop pulled out of the colour button that lets go and follows the
 * finger as a ball, springing and wobbling on its own.
 */
@Composable
fun DropDot(vm: CanvasViewModel) {
    val blob = vm.dropBlob ?: return
    val rgb = vm.dropDot?.second ?: return
    var shape by remember(blob) { mutableStateOf<io.github.artcraftandroid.procraft.core.BlobShape?>(null) }
    LaunchedEffect(blob) {
        while (true) withFrameMillis { shape = blob.shape(SystemClock.uptimeMillis().toDouble()) }
    }
    val outlines = shape?.outlines ?: return
    val colour = CanvasSpace.color(rgb)
    val scale = vm.density
    Canvas(Modifier.fillMaxSize()) {
        // points to pixels; the outlines filled together, where they cross too
        val path = Path()
        for (outline in outlines) {
            val p = outline.points
            if (p.size < 6) continue
            path.moveTo(p[0] * scale, p[1] * scale)
            var i = 2
            while (i + 1 < p.size) {
                path.lineTo(p[i] * scale, p[i + 1] * scale)
                i += 2
            }
            path.close()
        }
        drawPath(path, colour)
    }
}

/**
 * ColorDrop's band under the top bar, sliding down from behind it: while a colour is dragged and
 * while filling goes on, with the threshold as a blue line across the screen under it; after a
 * drop, for a moment, offering to continue filling. Sliding the threshold adds a row reading it.
 */
@Composable
fun DropBandUi(vm: CanvasViewModel) {
    val band = vm.dropBand
    val shown = remember { Animatable(0f) }
    // what it showed, kept while it slides away
    val kept = remember { arrayOf(DropBand.NONE) }
    if (band != DropBand.NONE) kept[0] = band
    LaunchedEffect(band == DropBand.NONE) {
        if (band == DropBand.NONE) shown.animateTo(0f, Motion.noticeOut()) else shown.animateTo(1f, Motion.noticeIn())
    }
    if (band == DropBand.NONE && shown.value <= 0f) return
    val what = kept[0]
    val ink = if (Pc.light) Color(0xFF222222) else if (Pc.proShop) Color(0xFFCED8E6) else Color(0xFFC5C5C5)
    val blue = Pc.tinted(if (Pc.light) Color(0xFF0A8CFD) else Color(0xFF0076FD))
    BoxWithConstraints(Modifier.offset(y = Pc.barShown).fillMaxWidth().clipToBounds()) {
        val width = maxWidth
        Column(Modifier.graphicsLayer { translationY = -(1f - shown.value) * size.height }) {
            Box(Modifier.fillMaxWidth().height(32.dp).background(if (Pc.light) BandLight else BandDark), contentAlignment = Alignment.Center) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(tr("ColorDrop"), color = ink, fontSize = 16.5.sp, fontWeight = FontWeight.Bold, maxLines = 1)
                    Spacer(Modifier.width(13.dp))
                    if (what == DropBand.FILLING) {
                        // the tick ends filling
                        Box(Modifier.size(20.dp).clip(CircleShape).background(blue).press { vm.endFilling() }) {
                            Canvas(Modifier.size(20.dp)) {
                                val u = size.width / 20f
                                val tick = Path().apply {
                                    moveTo(10f * u - 4.2f * u, 10f * u + 0.1f * u)
                                    lineTo(10f * u - 1.4f * u, 10f * u + 2.6f * u)
                                    lineTo(10f * u + 4f * u, 10f * u - 2.8f * u)
                                }
                                drawPath(tick, Color.White, style = Stroke(2f * u, cap = StrokeCap.Round, join = StrokeJoin.Round))
                            }
                        }
                    } else {
                        Box(
                            Modifier.size(101.dp, 20.dp).clip(RoundedCornerShape(10.dp)).background(blue).press { vm.continueFilling() },
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(tr("Continue filling"), color = Color.White, fontSize = 11.7.sp, maxLines = 1)
                        }
                    }
                }
            }
            if (vm.dropSliding) {
                Box(Modifier.fillMaxWidth().height(24.dp).background(if (Pc.light) RowLight else RowDark), contentAlignment = Alignment.Center) {
                    Text(tr("Threshold {0}%", (vm.dropThreshold * 100).roundToInt()), color = ink, fontSize = 14.4.sp, maxLines = 1)
                }
            }
            if (what == DropBand.DRAGGING || what == DropBand.FILLING) {
                Box(Modifier.width(width * vm.dropThreshold).height(4.dp).background(blue))
            }
        }
    }
}

/** A tap target without a ripple. */
private fun Modifier.press(onClick: () -> Unit): Modifier = composed {
    clickable(remember { MutableInteractionSource() }, indication = null, onClick = onClick)
}

/** The band, translucent over the canvas, dark and light. */
private val BandDark get() = if (Pc.proShop && !Pc.light) Color(0xD6232E41) else Color(0xD63B3B3B)
private val BandLight get() = if (Pc.proShop && !Pc.light) Color(0xD6F2F6FA) else Color(0xD6EEEEEE)
/** The threshold's row under it. */
private val RowDark get() = if (Pc.proShop && !Pc.light) Color(0xCC2B374F) else Color(0xCC4A4A4A)
private val RowLight get() = if (Pc.proShop && !Pc.light) Color(0xCC1E2938) else Color(0xCCDCDCDC)