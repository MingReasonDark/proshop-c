package io.github.artcraftandroid.procraft.ui

import io.github.artcraftandroid.procraft.tr
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.artcraftandroid.procraft.canvas.CanvasViewModel

/** A Bézier handle and the line to its anchor, as a snapped curve's controls are shown. */
private val HandleGreen = Color(0xFF60E078)

/**
 * The pen tool over the canvas: the path as it is being made (its fill shown faintly where it
 * closes), its anchors as they sit (round smooth, a triangle broken, a square a corner, as a
 * snapped curve's), and the chosen anchor's handles. Its touches are the tool's: tap to add an
 * anchor, drag to pull out its handles, tap the first anchor to close, drag anchors and handles
 * to edit, tap the path to put an anchor into it.
 */
@Composable
fun PenOverlay(vm: CanvasViewModel) {
    if (!vm.penOpen) return
    Canvas(
        Modifier.fillMaxSize().pointerInput(Unit) {
            awaitPointerEventScope {
                while (true) {
                    val event = awaitPointerEvent()
                    val down = event.changes.firstOrNull { it.pressed && !it.previousPressed } ?: continue
                    event.changes.forEach { it.consume() }
                    vm.penPointerDown(down.position)
                    while (true) {
                        val event = awaitPointerEvent()
                        event.changes.forEach { it.consume() }
                        val change = event.changes.firstOrNull { it.id == down.id } ?: break
                        if (!change.pressed) break
                        vm.penPointerMove(change.position)
                    }
                    vm.penPointerUp()
                }
            }
        },
    ) {
        val anchors = vm.penAnchors
        if (anchors.isEmpty()) return@Canvas
        val at = anchors.map { vm.canvasToWindow(it.pos) }
        // the path itself: white under the accent, so it shows on any colour
        if (anchors.size >= 2) {
            val line = Path().apply {
                moveTo(at[0].x, at[0].y)
                val spans = if (vm.penClosed) anchors.size else anchors.size - 1
                for (span in 0 until spans) {
                    val a = anchors[span]
                    val b = anchors[(span + 1) % anchors.size]
                    val out = vm.canvasToWindow(a.handleOut)
                    val into = vm.canvasToWindow(b.handleIn)
                    val end = at[(span + 1) % anchors.size]
                    cubicTo(out.x, out.y, into.x, into.y, end.x, end.y)
                }
                if (vm.penClosed) close()
            }
            if (vm.penClosed) drawPath(line, Pc.Accent.copy(alpha = 0.12f))
            drawPath(line, Color.White, style = Stroke(3.5.dp.toPx()))
            drawPath(line, Pc.Accent, style = Stroke(1.75.dp.toPx()))
        }
        // the chosen anchor's handles, on lines to it
        anchors.getOrNull(vm.penSelected)?.let { a ->
            val centre = vm.canvasToWindow(a.pos)
            for (handle in listOf(a.handleIn, a.handleOut)) {
                if (handle == a.pos) continue
                val end = vm.canvasToWindow(handle)
                drawLine(Color.White, centre, end, 2.5.dp.toPx())
                drawLine(HandleGreen, centre, end, 1.25.dp.toPx())
                drawCircle(Color.White, 6.dp.toPx(), end)
                drawCircle(HandleGreen, 4.5.dp.toPx(), end)
            }
        }
        // the anchors, the chosen one larger, the first ringed while the path can close on it
        anchors.forEachIndexed { i, a ->
            val centre = at[i]
            val chosen = i == vm.penSelected
            val ink = if (chosen) Pc.Accent else NodeBlue
            if (i == 0 && !vm.penClosed && anchors.size >= 2) {
                drawCircle(Color.White, 11.dp.toPx(), centre, style = Stroke(2.5.dp.toPx()))
                drawCircle(HandleGreen, 11.dp.toPx(), centre, style = Stroke(1.25.dp.toPx()))
            }
            when (a.kind) {
                1 -> {
                    val r = if (chosen) 9.dp.toPx() else 7.5.dp.toPx()
                    val tri = Path().apply {
                        moveTo(centre.x, centre.y - r)
                        lineTo(centre.x - r * 0.87f, centre.y + r * 0.5f)
                        lineTo(centre.x + r * 0.87f, centre.y + r * 0.5f)
                        close()
                    }
                    drawPath(tri, ink)
                    drawPath(tri, Color.White, style = Stroke(1.5.dp.toPx()))
                }
                2 -> {
                    val outer = if (chosen) 15.dp.toPx() else 13.dp.toPx()
                    val inner = outer - 3.dp.toPx()
                    drawRect(Color.White, Offset(centre.x - outer / 2, centre.y - outer / 2), Size(outer, outer))
                    drawRect(ink, Offset(centre.x - inner / 2, centre.y - inner / 2), Size(inner, inner))
                }
                else -> {
                    drawCircle(Color.White, if (chosen) 8.dp.toPx() else 6.5.dp.toPx(), centre)
                    drawCircle(ink, if (chosen) 6.5.dp.toPx() else 5.dp.toPx(), centre)
                }
            }
        }
    }
}

/** The pen tool's bar at the foot of the screen: which path, and what is done with it. */
@Composable
fun PenToolbar(vm: CanvasViewModel, modifier: Modifier = Modifier) {
    if (!vm.penOpen) return
    val usable = vm.penAnchors.size >= 2
    val chosen = vm.penAnchors.getOrNull(vm.penSelected)
    Column(
        modifier.padding(bottom = 25.dp).widthIn(max = 760.dp).clip(RoundedCornerShape(24.dp)).background(Pc.Bar)
            .keepsItsTouches().padding(horizontal = 10.dp, vertical = 6.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(2.dp)) {
            PenButton(PcIcons.ChevronLeft, tr("Previous Path"), enabled = vm.penPathCount > 0) { vm.penCyclePath(-1) }
            Text(
                if (vm.penPathIndex >= 0) tr("Path {0} of {1}", vm.penPathIndex + 1, vm.penPathCount) else tr("New Path"),
                color = Pc.BarText,
                fontSize = 13.sp,
                maxLines = 1,
                modifier = Modifier.padding(horizontal = 4.dp),
            )
            PenButton(PcIcons.ChevronRight, tr("Next Path"), enabled = vm.penPathCount > 0) { vm.penCyclePath(1) }
            Text(
                tr("Tap to add anchors, drag for handles; tap the first anchor to close"),
                color = Pc.BarText,
                fontSize = 12.sp,
                maxLines = 1,
                modifier = Modifier.padding(start = 8.dp),
            )
        }
        Row(
            Modifier.kineticHorizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(2.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            PenButton(
                PcIcons.EllipseShape,
                if (vm.penClosed) tr("Open Path") else tr("Close Path"),
                active = vm.penClosed,
                enabled = usable,
            ) { vm.penToggleClosed() }
            PenButton(PcIcons.Brush, tr("Stroke Path"), enabled = usable) { vm.penStroke() }
            PenButton(PcIcons.ColorFill, tr("Fill Path"), enabled = usable) { vm.penFill() }
            PenButton(PcIcons.Selection, tr("Make Selection"), enabled = usable) { vm.penSelect() }
            PenButton(
                PcIcons.GestureQuickShape,
                when (chosen?.kind) {
                    0 -> tr("Smooth")
                    1 -> tr("Broken")
                    else -> tr("Corner")
                },
                enabled = chosen != null,
            ) { vm.penCycleAnchorKind() }
            PenButton(PcIcons.NotchRemove, tr("Delete Anchor"), enabled = chosen != null) { vm.penDeleteAnchor() }
            PenButton(PcIcons.Add, tr("New Path")) { vm.penNewPath() }
            PenButton(PcIcons.Trash, tr("Delete Path"), enabled = vm.penPathId != 0uL || vm.penAnchors.isNotEmpty()) { vm.penDeletePath() }
            PenButton(PcIcons.Cross, tr("Cancel")) { vm.closePen(save = false) }
            PenButton(PcIcons.DoneTick, tr("Done")) { vm.closePen(save = true) }
        }
    }
}

/** One of the pen bar's buttons: its icon over its name, blue while it is on. */
@Composable
private fun PenButton(
    icon: ImageVector,
    label: String,
    active: Boolean = false,
    enabled: Boolean = true,
    onClick: () -> Unit,
) {
    val tint = when {
        !enabled -> Pc.BarText.copy(alpha = 0.35f)
        active -> Pc.Accent
        else -> Pc.BarGlyph
    }
    Column(
        Modifier.width(64.dp).then(if (enabled) Modifier.tap(onClick) else Modifier).padding(vertical = 4.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Box(Modifier.size(36.dp), contentAlignment = Alignment.Center) {
            Icon(icon, contentDescription = label, tint = tint, modifier = Modifier.requiredSize(32.dp))
        }
        Text(label, color = tint, fontSize = 11.sp, maxLines = 1, softWrap = false)
    }
}
