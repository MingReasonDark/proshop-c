package io.github.artcraftandroid.procraft.ui

import io.github.artcraftandroid.procraft.tr
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.ui.text.drawText
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.pointerInteropFilter
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.artcraftandroid.procraft.canvas.CanvasViewModel
import io.github.artcraftandroid.procraft.core.GuideType
import io.github.artcraftandroid.procraft.core.GuideUnit
import io.github.artcraftandroid.procraft.core.SymmetryType
import kotlin.math.roundToInt

private val GuideTop get() = if (Pc.light) Color(0xFFE1E1E3) else if (Pc.proShop) Color(0xFF161E2A) else Color(0xFF1F1F1F)
private val GuideButton get() = if (Pc.light) Color(0xFFF5F8F9) else if (Pc.proShop) Color(0xFF141C28) else Color(0xFF1C1C1C)
private val GuideButtonEdge get() = if (Pc.light) Color(0xFFDCDEDF) else if (Pc.proShop) Color(0xFF212D3F) else Color(0xFF383838)
private val GuideTitle get() = if (Pc.light) Color(0xFF3A3A3A) else if (Pc.proShop) Color(0xFFE0E8F1) else Color(0xFFD8D8D8)
private val GuideDone get() = Pc.tinted(Color(0xFF0190FF))
private val GuideNote get() = if (Pc.light) Color(0xFFB5B5B5) else if (Pc.proShop) Color(0xFF2B374F) else Color(0xFF4A4A4A)
/** The toolbar's words: light, or dark grey with the light interface. */
private val GuideLabel get() = if (Pc.light) Color(0xFF414141) else if (Pc.proShop) Color(0xFFD8E1EC) else Color(0xFFD0D0D0)
private val GuideNodeCentre get() = Pc.tinted(Color(0xFF0A84FF))
private val GuideNodeTurn = Color(0xFF30D158)

/**
 * The grid size's keypad, frosted as measured: the sheet and its keys let a little of what is
 * under them through, blurred (dark over the dark editor: the sheet #1B1B1B, the side keys #2B2B2B,
 * the digits #525252; over the white canvas #2E2E30, #38383A, #59595B). Light, as Custom Canvas's,
 * and opaque.
 */
private val SheetFill get() = if (Pc.light) Color(0xFFD1D3D8) else if (Pc.proShop) Color(0xE9141B27) else Color(0xE91A1A1A)
private val SheetKey get() = if (Pc.light) Color(0xFFABB2BB) else if (Pc.proShop) Color(0x512D3B52) else Color(0x514E4E4E)
private val SheetDigit get() = if (Pc.light) Color(0xFFFFFFFF) else if (Pc.proShop) Color(0x9A4F6079) else Color(0x9A757575)
private val SheetUnit get() = if (Pc.light) Color(0xFF818C96) else if (Pc.proShop) Color(0xFF8FA0B8) else Color(0xFFA0A0A1)
private val SheetUnitInk get() = if (Pc.light) Color.White else if (Pc.proShop) Color(0xFF121A25) else Color(0xFF141414)
private val SheetInk get() = if (Pc.light) Color(0xFF3E3E3E) else if (Pc.proShop) Color(0xFFA1B0C5) else Color(0xFFAAAAAA)

/** The keypad's keys, 79.5 tall, 9 apart; 30 between the units, the digits and the right-hand keys. */
private val KeyHeight = 79.5.dp
private val KeyGap = 9.dp
private val KeyGroups = 30.dp
/** The sheet: the keys from 51 below its top to 38 above the screen's foot. */
private val SheetHeight = 51.dp + KeyHeight * 4 + KeyGap * 3 + 38.dp
/** The sheet's top corners. */
private val SheetCorner = 30.dp

private val KEYPAD_UNITS get() = listOf(
    GuideUnit.MILLIMETERS to tr("Millimeters"),
    GuideUnit.CENTIMETERS to tr("Centimeters"),
    GuideUnit.INCHES to tr("Inches"),
    GuideUnit.PIXELS to tr("Pixels"),
)

/** The grid size's keypad while it is up: what is typed (the size as it was, to start with) and in which unit. */
private data class SizeKeypad(val typed: String, val unit: GuideUnit)

/** The colour bar's stops, as the engine's (dark through blue, green, orange, red, pink, white). */
private val BAR = listOf(
    0xFF05040A, 0xFF010C2C, 0xFF001857, 0xFF083984, 0xFF128BB6, 0xFF19C6CB, 0xFF1BD0B8, 0xFF2FD083, 0xFF67C064, 0xFFBC9B4C, 0xFFCE9049,
    0xFFD97644, 0xFFDA574A, 0xFFDC414D, 0xFFE53D71, 0xFFEC36AB, 0xFFF534DE, 0xFFF55CF9, 0xFFFB92FD, 0xFFFCCAFF, 0xFFE8E1E9,
).map { Color(it) }

/** The drawing guide's lines over the canvas while it is on (and its handles while editing),
 * the ruler guide lines, and the rulers themselves while they are shown. */
@Composable
fun GuideOverlay(vm: CanvasViewModel) {
    val g = vm.guide ?: return
    val rulers = g.rulers && kotlin.math.abs(g.canvasTurn) < 0.01f
    // rulers/lines follow via refreshView() on view moves; no per-frame polling (stroke lag)
    if (!g.on && !vm.guideEditing && g.guideSegments.isEmpty() && !rulers) return
    val density = androidx.compose.ui.platform.LocalDensity.current.density
    val color = Color(g.color.getOrElse(0) { 0f }, g.color.getOrElse(1) { 0f }, g.color.getOrElse(2) { 0f }, g.opacity)
    val lineColor = Color(
        g.linesColor.getOrElse(0) { 0f }, g.linesColor.getOrElse(1) { 0f }, g.linesColor.getOrElse(2) { 0f }, 0.9f,
    )
    Box(Modifier.fillMaxSize()) {
        Canvas(Modifier.fillMaxSize()) {
            if (g.on || vm.guideEditing) {
                val width = (0.25f + 1.5f * g.thickness) * density
                val l = g.lines
                for (i in 0 until l.size / 4) {
                    drawLine(color, Offset(l[i * 4], l[i * 4 + 1]), Offset(l[i * 4 + 2], l[i * 4 + 3]), width)
                }
            }
            val seg = g.guideSegments
            for (i in 0 until seg.size / 4) {
                drawLine(lineColor, Offset(seg[i * 4], seg[i * 4 + 1]), Offset(seg[i * 4 + 2], seg[i * 4 + 3]), 1.dp.toPx())
            }
            if (vm.guideEditing) {
                fun node(at: Offset, fill: Color) {
                    drawCircle(Color.White, 7.dp.toPx(), at)
                    drawCircle(fill, 5.dp.toPx(), at)
                }
                if (g.kind == GuideType.PERSPECTIVE) {
                    for (i in 0 until g.vanishing.size / 2) node(Offset(g.vanishing[i * 2], g.vanishing[i * 2 + 1]), GuideNodeCentre)
                } else {
                    node(Offset(g.handle[0], g.handle[1]), GuideNodeTurn)
                    node(Offset(g.centre[0], g.centre[1]), GuideNodeCentre)
                }
            }
        }
        if (rulers) Rulers(vm, g)
    }
}

private val RulerWidth = 18.dp

/**
 * Narrow dark translucent rulers along the canvas area's top and the side opposite the side bar
 * (not Photoshop's wide grey ones, and not against the window's top edge: the top one sits under
 * the top bar, and the upright one stands across from the brush size/opacity sliders — on the
 * right while they are on the left, and the other way round, following them where Edit layout
 * moves them — so neither covers the other; the two meet in a corner block). Ticks follow the
 * view's pan and zoom from the canvas's own origin, dragging out of a ruler lays a guide line,
 * dragging a line itself (a 24dp grab strip, finger, pen or mouse) moves it — highlighted, its
 * place shown, and the touch is the line's, never the canvas's, so no stroke or colour picking
 * starts under it — and dragging it back onto its ruler removes it. Locked, a drag moves nothing
 * and says so. Hidden, the lines stay.
 */
@Composable
private fun Rulers(vm: CanvasViewModel, g: io.github.artcraftandroid.procraft.core.GuideInfo) {
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val density = androidx.compose.ui.platform.LocalDensity.current
        val measurer = androidx.compose.ui.text.rememberTextMeasurer()
        val originX = g.canvasOrigin.getOrElse(0) { 0f }
        val originY = g.canvasOrigin.getOrElse(1) { 0f }
        val scale = g.canvasScale.coerceAtLeast(1e-6f)
        val ink = if (Pc.light) Color(0xFF444444) else if (Pc.proShop) Color(0xFFC0CCDC) else Color(0xFFBBBBBB)
        val fill = if (Pc.light) Color(0xCCECECEE) else if (Pc.proShop) Color(0xCC141C28) else Color(0xCC1C1C1E)
        // under the top bar (its drop for a cutout and its part scale counted, at whatever
        // interface size), and across from the side bar: where Edit layout left it, else the
        // side handedness puts it on (hidden or collapsed, that side still, so the ruler
        // doesn't jump about as the bars come and go)
        val topInset = Pc.barShown
        val sidePlace = vm.barMoved(io.github.artcraftandroid.procraft.core.LayoutBar.SIDE_BAR)
        val sideOnLeft = if (sidePlace != null) sidePlace.x < maxWidth.value / 2f else !vm.rightHanded
        val rulerOnRight = sideOnLeft
        val cornerInset = if (rulerOnRight) maxWidth - RulerWidth else 0.dp
        val topPx = with(density) { topInset.toPx() }
        val cornerPx = with(density) { cornerInset.toPx() }
        val widthPx = with(density) { maxWidth.toPx() }
        // the line being dragged (highlighted, its place shown; its grab strip held where it was
        // taken hold of, so the drag's places stay steady while the line moves under it), and
        // the locked hint while it shows
        var dragging by remember { mutableStateOf<Int?>(null) }
        var frozenPlace by remember { mutableStateOf<Dp?>(null) }
        var lockedHint by remember { mutableStateOf(false) }
        androidx.compose.runtime.LaunchedEffect(lockedHint) {
            if (lockedHint) {
                kotlinx.coroutines.delay(1800)
                lockedHint = false
            }
        }
        val lineColor = Color(
            g.linesColor.getOrElse(0) { 0f }, g.linesColor.getOrElse(1) { 0f }, g.linesColor.getOrElse(2) { 0f }, 1f,
        )
        // a labelled tick step (canvas pixels) whose screen spacing is at least ~72dp, so the
        // numbers never crowd together (the old working-out could land at a fifth of that):
        // the smallest 1/2/5 x 10^n step that clears it, minor ticks a fifth of it
        val least = with(density) { 72.dp.toPx() } / scale
        var step = 1f
        while (step < least) {
            step = when {
                step % 5f == 0f && step >= 5f -> step * 2f
                step % 2f == 0f && step >= 2f -> step * 2.5f
                else -> step * 2f
            }
        }
        val minor = step / 5f
        Canvas(Modifier.fillMaxSize()) {
            val ruler = RulerWidth.toPx()
            val innerX = if (rulerOnRight) cornerPx else cornerPx + ruler
            // the two strips from the corner block where they meet, along the canvas area's edges
            drawRect(fill, Offset(0f, topPx), androidx.compose.ui.geometry.Size(size.width, ruler))
            drawRect(fill, Offset(cornerPx, topPx), androidx.compose.ui.geometry.Size(ruler, (size.height - topPx).coerceAtLeast(0f)))
            // the corner block's inner edges, and each strip's edge against the canvas
            val edge = ink.copy(alpha = 0.35f)
            drawLine(edge, Offset(innerX, topPx), Offset(innerX, topPx + ruler), 1f)
            drawLine(edge, Offset(cornerPx, topPx + ruler), Offset(cornerPx + ruler, topPx + ruler), 1f)
            drawLine(edge, Offset(0f, topPx + ruler), Offset(size.width, topPx + ruler), 1f)
            drawLine(edge, Offset(innerX, topPx + ruler), Offset(innerX, size.height), 1f)
            // ticks at the canvas's own places (0 at its origin, wherever the view has put it),
            // clear of the corner block
            var x = kotlin.math.floor(-originX / scale / minor) * minor
            while (originX + x * scale < size.width) {
                val sx = originX + x * scale
                if (if (rulerOnRight) sx < cornerPx else sx >= ruler) {
                    val major = kotlin.math.abs(x / step - kotlin.math.round(x / step)) < 0.01f
                    drawLine(ink, Offset(sx, topPx + if (major) 8.dp.toPx() else 13.dp.toPx()), Offset(sx, topPx + ruler), 1f)
                    if (major) {
                        val text = measurer.measure(
                            androidx.compose.ui.text.AnnotatedString(x.roundToInt().toString()),
                            androidx.compose.ui.text.TextStyle(color = ink, fontSize = 8.sp),
                        )
                        drawText(text, topLeft = Offset(sx + 2.dp.toPx(), topPx + 1.dp.toPx()))
                    }
                }
                x += minor
            }
            var y = kotlin.math.floor(-originY / scale / minor) * minor
            while (originY + y * scale < size.height) {
                val sy = originY + y * scale
                if (sy >= topPx + ruler) {
                    val major = kotlin.math.abs(y / step - kotlin.math.round(y / step)) < 0.01f
                    val len = if (major) 10.dp.toPx() else 5.dp.toPx()
                    if (rulerOnRight) {
                        drawLine(ink, Offset(cornerPx, sy), Offset(cornerPx + len, sy), 1f)
                    } else {
                        drawLine(ink, Offset(cornerPx + ruler - len, sy), Offset(cornerPx + ruler, sy), 1f)
                    }
                    if (major) {
                        val text = measurer.measure(
                            androidx.compose.ui.text.AnnotatedString(y.roundToInt().toString()),
                            androidx.compose.ui.text.TextStyle(color = ink, fontSize = 8.sp),
                        )
                        val labelX = if (rulerOnRight) cornerPx + ruler - 1.dp.toPx() - text.size.width else cornerPx + 1.dp.toPx()
                        drawText(text, topLeft = Offset(labelX, sy + 2.dp.toPx()))
                    }
                }
                y += minor
            }
            // the line being dragged, highlighted across the canvas area
            dragging?.let { i ->
                val seg = g.guideSegments
                if (i * 4 + 3 < seg.size) {
                    val vertical = g.guideLines.getOrElse(i * 2) { 1f } > 0.5f
                    val at = seg[i * 4 + if (vertical) 0 else 1]
                    val from = if (vertical) Offset(at, topPx) else Offset(0f, at)
                    val to = if (vertical) Offset(at, size.height) else Offset(size.width, at)
                    drawLine(Color.White.copy(alpha = 0.45f), from, to, 5.dp.toPx())
                    drawLine(lineColor, from, to, 2.5.dp.toPx())
                }
            }
        }
        // drag out of the top ruler: a horizontal line; out of the upright one: a vertical one
        // (the corner block between them drags neither; positions in a strip are its own, so its
        // inset is added back to reach window places). Locked, a drag lays nothing and says so.
        Box(
            Modifier.offset(x = if (rulerOnRight) 0.dp else RulerWidth, y = topInset).width(maxWidth - RulerWidth).height(RulerWidth)
                .keepsItsTouches()
                .pointerInput(g.canvasOrigin, g.canvasScale, topInset, rulerOnRight, g.linesLocked) {
                    var index: Int? = null
                    detectDragGestures(
                        onDragStart = { at ->
                            index = vm.addGuideLine(false, (topPx + at.y - originY) / scale)
                            dragging = index
                            if (index == null && g.linesLocked) lockedHint = true
                        },
                        onDrag = { change, _ -> index?.let { vm.moveGuideLine(it, (topPx + change.position.y - originY) / scale) } },
                        onDragEnd = {
                            // dropped back on the ruler: no line
                            index?.let { if ((vm.guide?.guideLines?.getOrNull(it * 2 + 1) ?: 0f) * scale + originY < topPx + RulerWidth.toPx()) vm.removeGuideLine(it) }
                            index = null
                            dragging = null
                        },
                        onDragCancel = { index = null; dragging = null },
                    )
                },
        )
        Box(
            Modifier.offset(x = cornerInset, y = topInset + RulerWidth).width(RulerWidth).fillMaxHeight()
                .keepsItsTouches()
                .pointerInput(g.canvasOrigin, g.canvasScale, topInset, cornerInset, rulerOnRight, g.linesLocked) {
                    var index: Int? = null
                    detectDragGestures(
                        onDragStart = { at ->
                            index = vm.addGuideLine(true, (cornerPx + at.x - originX) / scale)
                            dragging = index
                            if (index == null && g.linesLocked) lockedHint = true
                        },
                        onDrag = { change, _ -> index?.let { vm.moveGuideLine(it, (cornerPx + change.position.x - originX) / scale) } },
                        onDragEnd = {
                            index?.let {
                                val screen = (vm.guide?.guideLines?.getOrNull(it * 2 + 1) ?: 0f) * scale + originX
                                if (if (rulerOnRight) screen > widthPx - RulerWidth.toPx() else screen < RulerWidth.toPx()) vm.removeGuideLine(it)
                            }
                            index = null
                            dragging = null
                        },
                        onDragCancel = { index = null; dragging = null },
                    )
                },
        )
        // each line's own grab strip within the canvas area, 24dp wide so a finger, pen or mouse
        // can take hold of the line itself and drag it (or drag it back onto its ruler to remove
        // it); never over the top bar, where a touch is its. Locked, it stays and the hint shows.
        val seg = g.guideSegments
        for (i in 0 until seg.size / 4) {
            val vertical = g.guideLines.getOrElse(i * 2) { 1f } > 0.5f
            val at = seg[i * 4 + if (vertical) 0 else 1]
            val grab = 24.dp
            val place = with(density) { (at - grab.toPx() / 2).toDp() }
            // held where it was taken hold of while it is dragged: a strip following the line
            // would move under the finger, and the drag's own places with it, the line jumping
            // back and forth instead of following the hand
            val shownPlace = if (dragging == i) frozenPlace ?: place else place
            Box(
                (if (vertical) Modifier.offset(x = shownPlace, y = topInset).width(grab).fillMaxHeight()
                else Modifier.offset(x = 0.dp, y = shownPlace).height(grab).fillMaxWidth())
                    .keepsItsTouches()
                    .pointerInput(i, vertical, g.canvasOrigin, g.canvasScale, topInset, rulerOnRight, g.linesLocked) {
                        // from where the line was taken hold of, by how far the finger has gone
                        // since (both in window places, the strip held still meanwhile)
                        var startAt = 0f
                        var startFinger = 0f
                        var frozenPx = 0f
                        detectDragGestures(
                            onDragStart = { down ->
                                startAt = vm.guide?.guideLines?.getOrNull(i * 2 + 1) ?: 0f
                                frozenPx = (if (vertical) originX else originY) + startAt * scale - grab.toPx() / 2
                                frozenPlace = with(density) { frozenPx.toDp() }
                                startFinger = (if (vertical) down.x else down.y) + frozenPx
                                if (g.linesLocked) lockedHint = true else dragging = i
                            },
                            onDrag = { change, _ ->
                                if (!g.linesLocked) {
                                    val finger = (if (vertical) change.position.x else change.position.y) + frozenPx
                                    vm.moveGuideLine(i, startAt + (finger - startFinger) / scale)
                                }
                            },
                            onDragEnd = {
                                if (!g.linesLocked) {
                                    val now = vm.guide?.guideLines?.getOrNull(i * 2 + 1)
                                    if (now != null) {
                                        val screen = now * scale + (if (vertical) originX else originY)
                                        val back = if (vertical) {
                                            if (rulerOnRight) screen > widthPx - RulerWidth.toPx() else screen < RulerWidth.toPx()
                                        } else {
                                            screen < topPx + RulerWidth.toPx()
                                        }
                                        if (back) vm.removeGuideLine(i)
                                    }
                                }
                                dragging = null
                                frozenPlace = null
                            },
                            onDragCancel = { dragging = null; frozenPlace = null },
                        )
                    },
            )
        }
        // the dragged line's place, by the corner block where no finger covers it; or why a
        // locked line won't move
        val pill = Modifier.align(if (rulerOnRight) Alignment.TopEnd else Alignment.TopStart)
            .offset(x = if (rulerOnRight) -(RulerWidth + 8.dp) else RulerWidth + 8.dp, y = topInset + RulerWidth + 8.dp)
            .clip(RoundedCornerShape(6.dp)).background(if (Pc.proShop && !Pc.light) Color(0xCC141C28) else Color(0xCC1C1C1E)).padding(horizontal = 8.dp, vertical = 4.dp)
        dragging?.let { i ->
            val at = g.guideLines.getOrNull(i * 2 + 1)
            if (at != null) {
                val vertical = g.guideLines.getOrElse(i * 2) { 1f } > 0.5f
                Box(pill) {
                    Text(tr("{0} = {1} px", if (vertical) "x" else "y", at.roundToInt()), color = Color.White, fontSize = 12.sp, maxLines = 1)
                }
            }
        }
        if (lockedHint) {
            Box(pill) {
                Text(tr("Guide lines are locked. Unlock them in Actions, on the Canvas page."), color = Color.White, fontSize = 12.sp, maxLines = 1)
            }
        }
    }
}
/**
 * The guide editor over the canvas: its title with Cancel and Done, the colour bar, the canvas
 * moved into the middle and the toolbar (kinds, look and assisted drawing), the guide's handles
 * dragged on the canvas (and the canvas moved and zoomed by two fingers), and the grid size typed
 * on a keypad from its chip.
 */
@OptIn(androidx.compose.ui.ExperimentalComposeUiApi::class)
@Composable
fun GuideEditor(vm: CanvasViewModel) {
    if (!vm.guideEditing) return
    val g = vm.guide ?: return
    var keypad by remember { mutableStateOf<SizeKeypad?>(null) }
    // up while the kind has a grid
    val open = keypad?.takeIf { g.kind == GuideType.GRID || g.kind == GuideType.ISOMETRIC }
    BackHandler(open != null) { keypad = null }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        // the canvas: its touches passed on to it as they come, where the shared touches drag the
        // handles (a perspective tap adds a point) and move and zoom the view; nothing paints, and
        // nothing under the editor takes them
        Box(Modifier.fillMaxSize().pointerInteropFilter { e -> vm.canvasTouch?.invoke(e) ?: true })
        // the bars take their own touches
        Box(Modifier.fillMaxWidth().height(82.dp).background(GuideTop).pointerInput(Unit) { detectTapGestures { } }) {
            Text(tr("Drawing Guides"), color = GuideTitle, fontSize = 20.sp, fontWeight = FontWeight.Bold, maxLines = 1, modifier = Modifier.offset(32.dp, 27.dp))
            Row(Modifier.align(Alignment.TopEnd).padding(top = 20.dp, end = 20.dp), verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.size(73.dp, 43.dp).clip(CircleShape).background(GuideButton).border(1.dp, GuideButtonEdge, CircleShape).tap { vm.closeGuideEditor(keep = false) },
                    contentAlignment = Alignment.Center) {
                    Text(tr("Cancel"), color = if (Pc.light) Color(0xFF585858) else GuideTitle, fontSize = 17.sp, maxLines = 1)
                }
                Spacer(Modifier.width(13.dp))
                Box(Modifier.size(44.dp).clip(CircleShape).background(GuideDone).tap { vm.closeGuideEditor(keep = true) }, contentAlignment = Alignment.Center) {
                    Icon(PcIcons.DoneTick, contentDescription = tr("Done"), tint = Color.White, modifier = Modifier.requiredSize(40.dp))
                }
            }
        }
        ColorBar(g.hue, Modifier.offset(y = 84.dp)) { vm.setGuideLook(hue = it) }
        if (g.kind == GuideType.PERSPECTIVE && g.vanishing.isEmpty()) {
            Box(Modifier.offset(y = 94.dp).fillMaxWidth().height(24.dp).background(GuideNote).pointerInput(Unit) { detectTapGestures { } }, contentAlignment = Alignment.Center) {
                Text(tr("Tap to create vanishing points"), color = GuideTitle, fontSize = 12.sp, maxLines = 1)
            }
        }
        GuideToolbar(vm, Modifier.align(Alignment.BottomCenter)) { keypad = SizeKeypad(g.sizeText, g.unit) }
        SymmetryOptions(vm, maxWidth, maxHeight)
        GuideNodeMenu(vm)
        open?.let { k ->
            // each key changes the size at once; a unit chosen clears what was typed
            fun type(typed: String) {
                keypad = k.copy(typed = typed)
                vm.setGuideLength(typed, k.unit)
            }
            GridSizeKeypad(
                k, maxWidth, Modifier.align(Alignment.BottomCenter),
                onUnit = {
                    keypad = SizeKeypad("", it)
                    vm.setGuideLength("", it)
                },
                onKey = { key ->
                    val t = k.typed
                    when {
                        key == '⌫' -> if (t.isNotEmpty()) type(t.dropLast(1))
                        key == '.' -> if ('.' !in t && t.length < 7) type("$t.")
                        t.length < 7 -> type(t + key)
                    }
                },
                onDone = { keypad = null },
            )
        }
    }
}

/**
 * The menu of a handle tapped in the guide editor, as a curve node's: Delete for a perspective
 * guide's point, Reset for the centre of the others. Centred over the handle, its bottom 11 above
 * it; under it, 11 below, where the handle is within 80 of the window's top.
 */
@Composable
private fun GuideNodeMenu(vm: CanvasViewModel) {
    val menu = vm.guideNodeMenu ?: return
    val offset = with(androidx.compose.ui.platform.LocalDensity.current) {
        val below = menu.at.y < 80.dp.toPx()
        androidx.compose.ui.unit.IntOffset(
            (menu.at.x - (NodeMenuWidth / 2 + NodeMenuHalo).toPx()).roundToInt(),
            (if (below) menu.at.y + (11.dp - NodeMenuHalo).toPx() else menu.at.y - (11.dp + NodeMenuRow + NodeMenuHalo).toPx()).roundToInt(),
        )
    }
    PcPopup(offset = offset, onDismissRequest = { vm.guideNodeMenu = null }, properties = androidx.compose.ui.window.PopupProperties(focusable = true, clippingEnabled = false)) {
        Box(
            Modifier.padding(NodeMenuHalo).size(NodeMenuWidth, NodeMenuRow)
                .shadow(14.dp, RoundedCornerShape(12.dp), ambientColor = Color.Black, spotColor = Color.Black)
                .clip(RoundedCornerShape(12.dp)).background(NodeMenuFill).tap { vm.guideNodeAction(menu) },
            contentAlignment = Alignment.Center,
        ) {
            Text(if (menu.point != null) tr("Delete") else tr("Reset"), color = Color.White, fontSize = 17.sp, maxLines = 1)
        }
    }
}

/**
 * The grid size's keypad, as measured: a sheet over the editor's foot, the whole width, rounded 30
 * at its top; "Length" and what is typed in a 250 wide title centred 24 below its top; then the
 * units, the digits (three across, 0 two wide) and Backspace over Done, in keys 150 x 79.5 from 51
 * below its top. Where the screen is too narrow for them, the keys are narrower.
 */
@Composable
private fun GridSizeKeypad(k: SizeKeypad, screenWidth: Dp, modifier: Modifier, onUnit: (GuideUnit) -> Unit, onKey: (Char) -> Unit, onDone: () -> Unit) {
    val w = ((screenWidth - 16.dp - KeyGroups * 2 - KeyGap * 2) / 5).coerceIn(40.dp, 150.dp)
    Box(
        modifier.fillMaxWidth().height(SheetHeight)
            // the canvas under it blurred, as under the bars; its glass goes past the window's foot,
            // so that only its top corners are rounded
            .then(if (Pc.light) Modifier else rememberFrost(SheetCorner, BarGlass(pastBottom = SheetCorner)))
            .clip(RoundedCornerShape(topStart = SheetCorner, topEnd = SheetCorner)).background(SheetFill)
            .pointerInput(Unit) { detectTapGestures { } },
    ) {
        Box(Modifier.align(Alignment.TopCenter).padding(top = 8.dp).size(250.dp, 32.dp)) {
            Text(tr("Length"), color = SheetInk, fontSize = 12.sp, maxLines = 1, modifier = Modifier.align(Alignment.CenterStart).padding(start = 16.dp))
            Text(k.typed, color = SheetInk, fontSize = 12.sp, maxLines = 1, modifier = Modifier.align(Alignment.CenterStart).padding(start = 160.dp))
        }
        Row(Modifier.align(Alignment.TopCenter).padding(top = 51.dp), horizontalArrangement = Arrangement.spacedBy(KeyGroups)) {
            Column(verticalArrangement = Arrangement.spacedBy(KeyGap)) {
                for ((unit, label) in KEYPAD_UNITS) {
                    val chosen = unit == k.unit
                    PadKey(label, if (chosen) SheetUnit else SheetKey, if (chosen) SheetUnitInk else SheetInk, 16.sp, w, KeyHeight) { onUnit(unit) }
                }
            }
            Column(verticalArrangement = Arrangement.spacedBy(KeyGap)) {
                for (row in listOf("789", "456", "123")) {
                    Row(horizontalArrangement = Arrangement.spacedBy(KeyGap)) {
                        for (d in row) PadKey(d.toString(), SheetDigit, SheetInk, 23.sp, w, KeyHeight) { onKey(d) }
                    }
                }
                Row(horizontalArrangement = Arrangement.spacedBy(KeyGap)) {
                    PadKey("0", SheetDigit, SheetInk, 23.sp, w * 2 + KeyGap, KeyHeight) { onKey('0') }
                    PadKey(".", SheetDigit, SheetInk, 23.sp, w, KeyHeight) { onKey('.') }
                }
            }
            Column(verticalArrangement = Arrangement.spacedBy(KeyGap)) {
                PadKey(tr("Backspace"), SheetKey, SheetInk, 16.sp, w, KeyHeight) { onKey('⌫') }
                PadKey(tr("Done"), SheetKey, SheetInk, 16.sp, w, KeyHeight * 3 + KeyGap * 2) { onDone() }
            }
        }
    }
}

@Composable
private fun PadKey(label: String, fill: Color, ink: Color, size: TextUnit, width: Dp, height: Dp, onClick: () -> Unit) {
    Box(Modifier.size(width, height).clip(RoundedCornerShape(8.dp)).background(fill).tap(onClick), contentAlignment = Alignment.Center) {
        Text(label, color = ink, fontSize = size, maxLines = 1)
    }
}

/** The colour bar: the guide's colour picked by dragging along it. */
@Composable
private fun ColorBar(hue: Float, modifier: Modifier, onChange: (Float) -> Unit) {
    val change by rememberUpdatedState(onChange)
    Canvas(
        modifier.fillMaxWidth().height(10.dp).pointerInput(Unit) {
            awaitEachGesture {
                val down = awaitFirstDown()
                down.consume()
                change((down.position.x / size.width).coerceIn(0f, 1f))
                while (true) {
                    val ev = awaitPointerEvent().changes.firstOrNull { it.id == down.id } ?: break
                    if (!ev.pressed) break
                    change((ev.position.x / size.width).coerceIn(0f, 1f))
                    ev.consume()
                }
            }
        },
    ) {
        val y = size.height / 2f
        val bar = 5.5.dp.toPx()
        drawRect(Brush.horizontalGradient(BAR), Offset(0f, y - bar / 2f), androidx.compose.ui.geometry.Size(size.width, bar))
        val x = size.width * hue.coerceIn(0f, 1f)
        drawCircle(Color.White, 7.dp.toPx(), Offset(x.coerceIn(7.dp.toPx(), size.width - 7.dp.toPx()), y))
        drawCircle(BAR[(hue * (BAR.size - 1)).roundToInt().coerceIn(0, BAR.size - 1)], 5.5.dp.toPx(), Offset(x.coerceIn(7.dp.toPx(), size.width - 7.dp.toPx()), y))
    }
}

private val GUIDE_KINDS get() = listOf(
    Triple(GuideType.GRID, tr("2D Grid"), 114.dp),
    Triple(GuideType.ISOMETRIC, tr("Isometric"), 123.dp),
    Triple(GuideType.PERSPECTIVE, tr("Perspective"), 138.dp),
    Triple(GuideType.SYMMETRY, tr("Symmetry"), 129.dp),
)

private fun GuideType.icon() = when (this) {
    GuideType.GRID -> PcIcons.GuideGrid
    GuideType.ISOMETRIC -> PcIcons.GuideIsometric
    GuideType.PERSPECTIVE -> PcIcons.ChromaPerspective
    GuideType.SYMMETRY -> PcIcons.GuideSymmetry
}

/**
 * The guide editor's toolbar: the four kinds, then the kind's look and assisted drawing (on a wide
 * screen the whole width less 8 each side, the sliders in one row and the switch at the end).
 */
@Composable
private fun GuideToolbar(vm: CanvasViewModel, modifier: Modifier, onChip: () -> Unit) {
    val g = vm.guide ?: return
    val screen = androidx.compose.ui.platform.LocalConfiguration.current
    if (screen.screenWidthDp > screen.screenHeightDp) {
        val slider = guideSlider(screen.screenWidthDp.dp)
        OptionsPanel(screen.screenWidthDp.dp - 16.dp, 137.dp, modifier, 16.dp) {
            KindsSwitch(546.dp, GUIDE_KINDS.map { (k, label, w) -> Kind(k.icon(), label, w) }, GUIDE_KINDS.indexOfFirst { it.first == g.kind }) {
                vm.chooseGuideKind(GUIDE_KINDS[it].first)
            }
            Spacer(Modifier.height(16.dp))
            Row(Modifier.fillMaxWidth().height(54.dp).padding(start = 16.dp, end = 22.dp), horizontalArrangement = Arrangement.spacedBy(19.dp), verticalAlignment = Alignment.CenterVertically) {
                OptionSlider(tr("Opacity"), g.opacity, shown(g.opacity, max = true), slider) { vm.setGuideLook(opacity = it) }
                OptionSlider(tr("Thickness"), g.thickness, shown(g.thickness, max = true), slider) { vm.setGuideLook(thickness = it) }
                when (g.kind) {
                    GuideType.GRID, GuideType.ISOMETRIC ->
                        OptionSlider(tr("Grid size"), g.sizeSlider, g.sizeLabel, slider, chip = true, onChip = onChip) { vm.setGuideSizeSlider(it) }
                    GuideType.SYMMETRY -> Box(
                        Modifier.size(slider, 40.dp).clip(RoundedCornerShape(20.dp)).background(if (Pc.proShop && !Pc.light) Pc.ProCard else Color(0xFF303030)).tap { vm.symmetryOptionsOpen = !vm.symmetryOptionsOpen },
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(tr("Options"), color = GuideLabel, fontSize = 15.sp, maxLines = 1)
                    }
                    GuideType.PERSPECTIVE -> Unit
                }
                Spacer(Modifier.weight(1f))
                Text(tr("Assisted Drawing"), color = GuideLabel, fontSize = 15.sp, maxLines = 1)
                Box(Modifier.tap { vm.setGuideAssisted(!g.assisted) }) { Switch(g.assisted, enabled = true) }
            }
        }
        return
    }
    // a window narrower than it (a phone held upright): as wide as the window less 8 each side, its
    // kinds and its sliders narrower with it (they ran off its sides, Symmetry out of reach: discord)
    val fit = guideUpright(windowWidth())
    OptionsPanel(fit.panel, 199.dp, modifier, 16.dp) {
        KindsSwitch(fit.kinds, GUIDE_KINDS.map { (k, label, w) -> Kind(k.icon(), label, w) }, GUIDE_KINDS.indexOfFirst { it.first == g.kind }) {
            vm.chooseGuideKind(GUIDE_KINDS[it].first)
        }
        Spacer(Modifier.height(14.dp))
        Row(Modifier.width(fit.row), horizontalArrangement = Arrangement.spacedBy(20.dp)) {
            OptionSlider(tr("Opacity"), g.opacity, shown(g.opacity, max = true), fit.half) { vm.setGuideLook(opacity = it) }
            OptionSlider(tr("Thickness"), g.thickness, shown(g.thickness, max = true), fit.half) { vm.setGuideLook(thickness = it) }
        }
        Spacer(Modifier.height(8.dp))
        Row(Modifier.width(fit.row).height(54.dp), horizontalArrangement = Arrangement.spacedBy(20.dp), verticalAlignment = Alignment.CenterVertically) {
            when (g.kind) {
                GuideType.GRID, GuideType.ISOMETRIC -> {
                    OptionSlider(tr("Grid size"), g.sizeSlider, g.sizeLabel, fit.half, chip = true, onChip = onChip) { vm.setGuideSizeSlider(it) }
                    AssistedSwitch(vm, g.assisted, fit.half)
                }
                GuideType.PERSPECTIVE -> AssistedSwitch(vm, g.assisted, fit.half)
                GuideType.SYMMETRY -> Box(
                    Modifier.size(fit.half, 40.dp).clip(RoundedCornerShape(20.dp)).background(if (Pc.proShop && !Pc.light) Pc.ProCard else Color(0xFF303030)).tap { vm.symmetryOptionsOpen = !vm.symmetryOptionsOpen },
                    contentAlignment = Alignment.Center,
                ) {
                    Text(tr("Options"), color = GuideLabel, fontSize = 15.sp, maxLines = 1)
                }
            }
        }
    }
}

/** A slider's width in the wide guide toolbar: 257, less what a narrower screen would take from its switch. */
private fun guideSlider(screenWidth: androidx.compose.ui.unit.Dp) = minOf(257.dp, (screenWidth - 328.dp) / 3)

/** The upright guide toolbar's widths: the panel, its kinds' switch, its rows and each half of a row. */
internal class GuideUpright(val panel: Dp, val kinds: Dp, val row: Dp, val half: Dp)

/**
 * The upright guide toolbar in a window [window] wide: 652 across as measured (its kinds 546, its
 * rows 620 of two 300 halves); in a narrower window as wide as the window less 8 each side, its
 * kinds and rows 16 in from its sides and its halves sharing what the row gave up.
 */
internal fun guideUpright(window: Dp): GuideUpright {
    val panel = toolbarWidth(652.dp, window)
    val row = minOf(620.dp, panel - 32.dp).coerceAtLeast(0.dp)
    return GuideUpright(panel, minOf(546.dp, panel - 32.dp).coerceAtLeast(0.dp), row, squeezed(300.dp, 2, 620.dp, row).coerceAtLeast(0.dp))
}

@Composable
private fun AssistedSwitch(vm: CanvasViewModel, on: Boolean, width: Dp = 300.dp) {
    Row(Modifier.width(width).padding(start = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(tr("Assisted Drawing"), color = GuideLabel, fontSize = 15.sp, maxLines = 1, modifier = Modifier.weight(1f))
        Box(Modifier.tap { vm.setGuideAssisted(!on) }) { Switch(on, enabled = true) }
    }
}

/** Symmetry's options: vertical, horizontal, quadrant or radial; turned instead of mirrored; assisted. */
@Composable
private fun SymmetryOptions(vm: CanvasViewModel, screenWidth: androidx.compose.ui.unit.Dp, screenHeight: androidx.compose.ui.unit.Dp) {
    val g = vm.guide ?: return
    if (!vm.symmetryOptionsOpen || g.kind != GuideType.SYMMETRY) return
    // over the Options button, its arrow at the button's middle: the third of the row when wide
    val wide = screenWidth > screenHeight
    val slider = guideSlider(screenWidth)
    val upright = guideUpright(screenWidth)
    val buttonMiddle = if (wide) 8.dp + 16.dp + (slider + 19.dp) * 2 + slider / 2 else (screenWidth - upright.panel) / 2 + 16.dp + upright.half / 2
    val left = (buttonMiddle - 150.dp).coerceIn(0.dp, screenWidth - 300.dp)
    MenuPopover(buttonMiddle - left, left, if (wide) screenHeight - 89.dp else screenHeight - 98.dp, scrolls = true) {
        MenuTitle(tr("Guide Options"))
        Spacer(Modifier.height(10.dp))
        Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(13.dp)).background(MenuGroup)) {
            listOf(SymmetryType.VERTICAL to tr("Vertical"), SymmetryType.HORIZONTAL to tr("Horizontal"), SymmetryType.QUADRANT to tr("Quadrant"), SymmetryType.RADIAL to tr("Radial"))
                .forEachIndexed { i, (kind, label) ->
                    if (i > 0) Box(Modifier.fillMaxWidth().height(1.dp).background(MenuLine))
                    val chosen = g.symmetry == kind
                    Row(
                        Modifier.fillMaxWidth().height(44.dp).background(if (chosen) Pc.Accent else Color.Transparent).tap { vm.setGuideSymmetry(kind, g.rotational) }
                            .padding(start = 16.dp, end = 14.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        MenuLabel(label, if (chosen) Color.White else MenuText, Modifier.weight(1f))
                        if (chosen) Icon(PcIcons.MenuTick, contentDescription = null, tint = Color.White, modifier = Modifier.size(29.dp))
                    }
                }
        }
        Spacer(Modifier.height(14.dp))
        Row(Modifier.fillMaxWidth().height(40.dp), verticalAlignment = Alignment.CenterVertically) {
            MenuLabel(tr("Rotational Symmetry"), MenuText, Modifier.weight(1f))
            Box(Modifier.tap { vm.setGuideSymmetry(g.symmetry, !g.rotational) }) { Switch(g.rotational, enabled = true) }
        }
        Row(Modifier.fillMaxWidth().height(40.dp), verticalAlignment = Alignment.CenterVertically) {
            MenuLabel(tr("Assisted Drawing"), MenuText, Modifier.weight(1f))
            Box(Modifier.tap { vm.setGuideAssisted(!g.assisted) }) { Switch(g.assisted, enabled = true) }
        }
    }
}
