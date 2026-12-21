package io.github.artcraftandroid.procraft.ui

import io.github.artcraftandroid.procraft.tr
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import io.github.artcraftandroid.procraft.canvas.CanvasViewModel
import io.github.artcraftandroid.procraft.canvas.SelectionKind
import io.github.artcraftandroid.procraft.canvas.SelectionPopup
import io.github.artcraftandroid.procraft.canvas.toScreen
import io.github.artcraftandroid.procraft.core.ContentFillArea
import kotlin.math.hypot
import kotlin.math.roundToInt

/** The selection toolbar's buttons with room for all of it (landscape), its widest icon, and its ways' pill. */
private val SelectionButtonRoomy = 83.dp
private val SelectionIcon = 44.dp
private val SelectionPill = 660.dp
private val FeatherWidth = 250.dp
private val ContentFillWidth = 320.dp
private val StartDot get() = if (Pc.proShop && !Pc.light) Color(0xFFD0DAE7) else Color(0xFFC7C7C7)
/** The selection tool's hover mark: a thin dark line over a light edge, seen on any colour. */
private val MarkLine = Color(0x8C000000)
private val MarkEdge = Color(0x8CFFFFFF)
private val SavedThumb get() = if (Pc.proShop && !Pc.light) Color(0xFF0D141F) else Color(0xFF000000)
/** A kept selection's row slid left this far shows Delete (59 x 38, 13 in from the right) beside it. */
private val SavedReveal = 82.dp
private val SavedDelete = Color(0xFFEE4246)

/** The selection tool's floating toolbar: its four ways, and what can be done with the selection. */
@Composable
fun SelectionToolbar(vm: CanvasViewModel, screenWidth: Dp, modifier: Modifier = Modifier) {
    val has = vm.hasSelection
    val drawing = vm.freehand.isNotEmpty()
    // ten buttons, and X-Ray's on a model
    val count = if (vm.modelOpen) 11 else 10
    FloatingToolbar(
        toolbarLayout(screenWidth, count, SelectionButtonRoomy, SelectionIcon, SelectionPill),
        onBackground = { vm.selectionPopup = SelectionPopup.NONE },
        modifier = modifier,
        segments = {
            for (kind in SelectionKind.entries) {
                val icon = when (kind) {
                    SelectionKind.AUTOMATIC -> PcIcons.Automatic
                    SelectionKind.QUICK -> PcIcons.QuickSelection
                    SelectionKind.OBJECT -> PcIcons.ObjectSelection
                    SelectionKind.FREEHAND -> PcIcons.Freehand
                    SelectionKind.RECTANGLE -> PcIcons.RectangleShape
                    SelectionKind.ELLIPSE -> PcIcons.EllipseShape
                }
                // drawn in a 44 frame, shown 41 across
                Segment(icon, kind.label, vm.selectionKind == kind, iconSize = 41.dp) { vm.chooseSelectionKind(kind) }
            }
        },
    ) { w ->
        // a long name smaller only where the buttons are narrow
        val long = if (w < SelectionButtonRoomy) 11.sp else 12.5.sp
        // selecting by colour always adds: Add shows chosen, and only the other ways can remove,
        // and only from a selection there is
        val joins = vm.selectionKind != SelectionKind.AUTOMATIC
        val removable = joins && has
        ToolbarButton(PcIcons.SelectAdd, tr("Add"), active = !removable || !vm.selectionRemoves, width = w, iconSize = 44.dp) {
            if (joins) vm.chooseSelectionRemoves(false)
        }
        ToolbarButton(PcIcons.SelectRemove, tr("Remove"), active = removable && vm.selectionRemoves, enabled = removable, width = w, iconSize = 44.dp) { vm.chooseSelectionRemoves(true) }
        ToolbarButton(PcIcons.QuickSelection, tr("Brush Size"), active = vm.selectionPopup == SelectionPopup.BRUSH_SIZE, enabled = vm.selectionKind == SelectionKind.QUICK, width = w, iconSize = 44.dp, labelSize = long) {
            vm.openSelectionPopup(SelectionPopup.BRUSH_SIZE)
        }
        ToolbarButton(PcIcons.Invert, tr("Invert"), enabled = has, width = w, iconSize = 44.dp) { vm.invertSelection() }
        ToolbarButton(PcIcons.SelectCopyPaste, tr("Copy & Paste"), enabled = has || drawing, width = w, iconSize = 44.dp, labelSize = long) { vm.copySelectionToLayer() }
        ToolbarButton(PcIcons.Feather, tr("Feather"), active = vm.selectionPopup == SelectionPopup.FEATHER, enabled = has || drawing, width = w, iconSize = 44.dp) {
            vm.openSelectionPopup(SelectionPopup.FEATHER)
        }
        ToolbarButton(PcIcons.SaveLoad, tr("Save & Load"), active = vm.selectionPopup == SelectionPopup.SAVED, enabled = has || drawing, width = w, iconSize = 44.dp, labelSize = long) {
            vm.openSelectionPopup(SelectionPopup.SAVED)
        }
        ToolbarButton(PcIcons.ColorFill, tr("Color Fill"), active = vm.colorFill, width = w, iconSize = 37.dp) { vm.toggleColorFill() }
        ToolbarButton(
            PcIcons.ContentFill, tr("Content Fill"),
            active = vm.selectionPopup == SelectionPopup.CONTENT_FILL,
            enabled = has, width = w, iconSize = 44.dp, labelSize = long,
        ) { vm.openSelectionPopup(SelectionPopup.CONTENT_FILL) }
        // on a model: a selection reaches every surface under it
        if (vm.modelOpen) ToolbarButton(PcIcons.XRay, tr("X-Ray"), active = vm.selectionXRay, width = w, iconSize = 44.dp) { vm.toggleSelectionXRay() }
        ToolbarButton(PcIcons.ClearSelection, tr("Clear"), enabled = has || drawing, width = w, iconSize = 44.dp) { vm.clearSelection() }
    }
}

/** A popover over the selection toolbar: feathering the selection, or the selections kept. */
@Composable
fun SelectionPopover(vm: CanvasViewModel, screenWidth: Dp, screenHeight: Dp) {
    val popup = vm.selectionPopup
    if (popup == SelectionPopup.NONE) return
    val width = when (popup) {
        SelectionPopup.FEATHER, SelectionPopup.BRUSH_SIZE -> FeatherWidth
        SelectionPopup.CONTENT_FILL -> ContentFillWidth
        else -> MenuWidth
    }
    val count = if (vm.modelOpen) 11 else 10
    val layout = toolbarLayout(screenWidth, count, SelectionButtonRoomy, SelectionIcon, SelectionPill)
    val index = when (popup) {
        SelectionPopup.BRUSH_SIZE -> 2
        SelectionPopup.FEATHER -> 5
        SelectionPopup.CONTENT_FILL -> 8
        else -> 6
    }
    val centre = toolbarButtonCentre(screenWidth, layout, index, count)
    val left = (centre - width / 2).coerceIn(8.dp, (screenWidth - width - 8.dp).coerceAtLeast(8.dp))
    MenuPopover(centre - left, left, toolbarButtonsTop(screenHeight), width) {
        when (popup) {
            SelectionPopup.FEATHER -> {
                MenuTitle(tr("Feather"))
                Spacer(Modifier.height(4.dp))
                Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(MenuGroupCorner)).background(MenuGroup).padding(vertical = 8.dp)) {
                    val amount = vm.featherAmount
                    SliderRow(tr("Amount"), amount, if (amount <= 0f) tr("None") else "${(amount * 100).roundToInt()}%", onEnd = { vm.featherLetGo() }) { vm.featherTo(it) }
                }
            }
            SelectionPopup.BRUSH_SIZE -> {
                MenuTitle(tr("Brush Size"))
                Spacer(Modifier.height(4.dp))
                Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(MenuGroupCorner)).background(MenuGroup).padding(vertical = 8.dp)) {
                    val radius = vm.quickBrushSize
                    SliderRow(tr("Brush Size"), (radius - 5f) / 145f, "${(radius * 2).roundToInt()}") {
                        vm.chooseQuickBrushSize(5f + it * 145f)
                    }
                }
            }
            SelectionPopup.SAVED -> SavedSelections(vm)
            SelectionPopup.CONTENT_FILL -> ContentFillMenu(vm)
            SelectionPopup.NONE -> Unit
        }
    }
}

/**
 * Content-aware fill's popover: what it does (texture copied from round the selection, not AI
 * generation), where it samples from, and the fill itself.
 */
@Composable
private fun ContentFillMenu(vm: CanvasViewModel) {
    MenuTitle(tr("Content-Aware Fill"))
    Text(
        tr("Copies texture from around the selection to fill it (PatchMatch). This is not AI generation: nothing is invented, so it continues grain and pattern but cannot make up a shape. Large selections are filled at a lower resolution. The result is written to the current layer and undoes in one step."),
        color = MenuText, fontSize = 13.sp, modifier = Modifier.padding(horizontal = 12.dp),
    )
    Spacer(Modifier.height(10.dp))
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(MenuGroupCorner)).background(MenuGroup)) {
        for ((all, label) in listOf(false to tr("Sample the current layer"), true to tr("Sample all layers"))) {
            if (all) Box(Modifier.fillMaxWidth().height(1.dp).background(MenuLine))
            val selected = vm.contentFillSampleAll == all
            Row(
                Modifier.fillMaxWidth().height(44.dp)
                    .background(if (selected) Pc.Accent else Color.Transparent)
                    .tap { vm.chooseContentFillSampleAll(all) }
                    .padding(start = 11.dp, end = 14.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                MenuLabel(label, if (selected) Color.White else MenuText, Modifier.weight(1f))
                if (selected) Icon(PcIcons.MenuTick, contentDescription = null, tint = Color.White, modifier = Modifier.size(29.dp))
            }
        }
    }
    Spacer(Modifier.height(10.dp))
    Text(tr("Sampling area"), color = MenuText, fontSize = 13.sp, fontWeight = FontWeight.Bold, modifier = Modifier.padding(start = 12.dp, bottom = 6.dp))
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(MenuGroupCorner)).background(MenuGroup)) {
        val areas = listOf(
            ContentFillArea.AUTO to tr("Auto — what looks like round the selection"),
            ContentFillArea.RECTANGULAR to tr("Rectangular — everything round the selection"),
            ContentFillArea.CUSTOM to tr("Custom — paint where to copy from"),
        )
        for ((index, area) in areas.withIndex()) {
            if (index > 0) Box(Modifier.fillMaxWidth().height(1.dp).background(MenuLine))
            val selected = vm.contentFillArea == area.first
            Row(
                Modifier.fillMaxWidth().height(44.dp)
                    .background(if (selected) Pc.Accent else Color.Transparent)
                    .tap { vm.chooseContentFillArea(area.first) }
                    .padding(start = 11.dp, end = 14.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                MenuLabel(area.second, if (selected) Color.White else MenuText, Modifier.weight(1f))
                if (selected) Icon(PcIcons.MenuTick, contentDescription = null, tint = Color.White, modifier = Modifier.size(29.dp))
            }
        }
    }
    Spacer(Modifier.height(10.dp))
    Box(
        Modifier.fillMaxWidth().height(44.dp).clip(RoundedCornerShape(MenuGroupCorner)).background(Pc.Accent)
            .tap { vm.startContentFill() },
        contentAlignment = Alignment.Center,
    ) {
        Text(tr("Fill the selection"), color = Color.White, fontSize = 16.sp, fontWeight = FontWeight.Bold, maxLines = 1)
    }
}

/**
 * Painting the custom sampling area: strokes over the canvas show where the fill may
 * copy from (the accent colour) or where it may not (red), with the brush, add/take,
 * clear, cancel and the fill itself along the bottom.
 */
@Composable
fun ContentFillSamplingOverlay(vm: CanvasViewModel) {
    if (!vm.contentFillPainting) return
    Box(Modifier.fillMaxSize()) {
        Canvas(
            Modifier.fillMaxSize().pointerInput(vm) {
                awaitPointerEventScope {
                    while (true) {
                        val event = awaitPointerEvent()
                        val change = event.changes.firstOrNull() ?: continue
                        when (event.type) {
                            PointerEventType.Press -> vm.windowToCanvas(change.position)?.let { vm.beginSamplingStroke(it) }
                            PointerEventType.Move -> vm.windowToCanvas(change.position)?.let { vm.extendSamplingStroke(it) }
                            PointerEventType.Release -> {
                                vm.windowToCanvas(change.position)?.let { vm.extendSamplingStroke(it) }
                                vm.endSamplingStroke()
                            }
                        }
                        event.changes.forEach { it.consume() }
                    }
                }
            },
        ) {
            val scale = hypot(vm.viewMatrix[0], vm.viewMatrix[1]).coerceAtLeast(0.01f)
            val drawStroke = { points: List<Offset>, radius: Float, adds: Boolean ->
                if (points.isNotEmpty()) {
                    val colour = if (adds) Pc.Accent.copy(alpha = 0.45f) else Color(0xFFEE4246).copy(alpha = 0.45f)
                    val path = Path()
                    points.forEachIndexed { index, point ->
                        val at = vm.canvasToWindow(point)
                        if (index == 0) path.moveTo(at.x, at.y) else path.lineTo(at.x, at.y)
                    }
                    if (points.size == 1) {
                        drawCircle(colour, radius * scale, vm.canvasToWindow(points.first()))
                    } else {
                        drawPath(path, colour, style = Stroke(radius * 2f * scale, cap = StrokeCap.Round, join = StrokeJoin.Round))
                    }
                }
            }
            for (stroke in vm.contentFillStrokes) drawStroke(stroke.points, stroke.radius, stroke.add)
            drawStroke(vm.contentFillStrokeNow, vm.contentFillBrushRadius, vm.contentFillBrushAdds)
        }
        Column(
            Modifier.align(Alignment.BottomCenter).padding(bottom = 104.dp, start = 12.dp, end = 12.dp)
                .clip(RoundedCornerShape(16.dp)).background(MenuGroup).padding(horizontal = 12.dp, vertical = 8.dp),
        ) {
            Text(tr("Paint over the picture the fill may copy from, then fill."), color = MenuText, fontSize = 13.sp)
            SliderRow(tr("Brush Size"), (vm.contentFillBrushRadius - 2f) / 198f, "${(vm.contentFillBrushRadius * 2).roundToInt()}") {
                vm.chooseContentFillBrush(2f + it * 198f)
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                for ((adds, label) in listOf(true to tr("Add to the area"), false to tr("Take from the area"))) {
                    val selected = vm.contentFillBrushAdds == adds
                    Box(
                        Modifier.height(38.dp).clip(RoundedCornerShape(19.dp))
                            .background(if (selected) Pc.Accent else Color.Transparent)
                            .tap { vm.chooseContentFillBrushAdds(adds) }
                            .padding(horizontal = 12.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(label, color = if (selected) Color.White else MenuText, fontSize = 14.sp, maxLines = 1)
                    }
                }
                Box(
                    Modifier.height(38.dp).clip(RoundedCornerShape(19.dp)).tap { vm.clearContentFillStrokes() }
                        .padding(horizontal = 12.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(tr("Clear"), color = MenuText, fontSize = 14.sp, maxLines = 1)
                }
                Box(
                    Modifier.height(38.dp).clip(RoundedCornerShape(19.dp)).tap { vm.stopContentFillPainting() }
                        .padding(horizontal = 12.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(tr("Cancel"), color = MenuText, fontSize = 14.sp, maxLines = 1)
                }
                Box(
                    Modifier.height(38.dp).clip(RoundedCornerShape(19.dp)).background(Pc.Accent)
                        .tap { vm.startContentFill() }
                        .padding(horizontal = 16.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(tr("Fill the selection"), color = Color.White, fontSize = 14.sp, fontWeight = FontWeight.Bold, maxLines = 1)
                }
            }
        }
    }
}

@Composable
private fun SavedSelections(vm: CanvasViewModel) {
    Row(Modifier.fillMaxWidth().height(40.dp).padding(start = 14.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(tr("Selections"), color = MenuText, fontSize = 24.sp, fontWeight = FontWeight.Bold, letterSpacing = (-0.015).em, maxLines = 1, modifier = Modifier.weight(1f))
        Box(Modifier.size(40.dp, 36.dp).tap { vm.saveSelection() }, contentAlignment = Alignment.Center) {
            Icon(PcIcons.Add, contentDescription = tr("Save new selection"), tint = MenuText, modifier = Modifier.requiredSize(40.dp))
        }
    }
    Spacer(Modifier.height(8.dp))
    // one row at a time slid open; a tap on another row, or on it, closes it. The newest is at the
    // top, each named by its place among them, oldest first
    var open by remember { mutableStateOf<Int?>(null) }
    val dragState = rememberLazyListState()
    LazyColumn(
        Modifier.dragScroll(dragState).fillMaxWidth().height(172.dp), verticalArrangement = Arrangement.spacedBy(1.dp),
        state = dragState,
        flingBehavior = rememberScrollFling(),
        overscrollEffect = rememberScrollEdges(),
    ) {
        items(vm.savedSelections) { row ->
            val i = vm.savedSelections - 1 - row
            SavedSelectionRow(
                i, vm.savedThumbnails[i], open == i,
                onOpen = { open = if (it) i else null },
                onTap = { if (open != null) open = null else vm.loadSelection(i) },
                onDelete = {
                    open = null
                    vm.deleteSavedSelection(i)
                },
            )
        }
    }
}

/**
 * A kept selection's row ([i], its [thumbnail]): a tap loads it; slid left under a finger, told from the list's
 * scroll as the brushes' are ([detectRowSwipe]), it shows Delete.
 */
@Composable
internal fun SavedSelectionRow(i: Int, thumbnail: ImageBitmap?, open: Boolean, onOpen: (Boolean) -> Unit, onTap: () -> Unit, onDelete: () -> Unit) {
    val reveal = with(LocalDensity.current) { SavedReveal.toPx() }
    var dragging by remember { mutableStateOf(false) }
    var dragX by remember { mutableFloatStateOf(0f) }
    val x by animateFloatAsState(if (dragging) dragX else if (open) -reveal else 0f, if (dragging) snap() else Motion.swipeSettle(), label = "swipe")
    Box(Modifier.fillMaxWidth().height(51.dp).clipToBounds()) {
        Box(
            Modifier.align(Alignment.CenterEnd).padding(end = 13.dp).size(59.dp, 38.dp).clip(RoundedCornerShape(11.dp)).background(SavedDelete).tap(onDelete),
            contentAlignment = Alignment.Center,
        ) {
            Text(tr("Delete"), color = Color.White, fontSize = 15.sp, maxLines = 1)
        }
        Row(
            Modifier.fillMaxSize().offset { IntOffset(x.roundToInt(), 0) }.clip(RoundedCornerShape(MenuGroupCorner)).background(MenuGroup)
                .pointerInput(i) {
                    detectRowSwipe(
                        onDragStart = {
                            dragX = x
                            dragging = true
                        },
                        onDragEnd = {
                            dragging = false
                            onOpen(dragX < -reveal / 2f)
                        },
                        onDragCancel = { dragging = false },
                    ) { change, dx ->
                        change.consume()
                        dragX = (dragX + dx).coerceIn(-reveal, 0f)
                    }
                }
                .tap(onTap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(Modifier.size(64.dp, 46.dp).clip(RoundedCornerShape(topStart = MenuGroupCorner, bottomStart = MenuGroupCorner)).background(SavedThumb), contentAlignment = Alignment.Center) {
                thumbnail?.let { Image(it, contentDescription = null, contentScale = ContentScale.Fit, modifier = Modifier.fillMaxSize()) }
            }
            Spacer(Modifier.width(14.dp))
            MenuLabel(tr("Selection {0}", i + 1), modifier = Modifier.weight(1f))
        }
    }
}

/**
 * What the selection tool shows while a shape is made: the rectangle or ellipse being dragged and
 * the freehand path (dashed, its first point a dot to close it on), and the bar and crosshair while
 * a colour selection's threshold is dragged.
 */
@Composable
fun SelectionOverlay(vm: CanvasViewModel, barTop: Dp) {
    val drag = vm.shapeDrag
    val path = vm.freehand
    val threshold = vm.thresholdDrag
    val taken = vm.takenBox
    val outlines = vm.selectionOutlines
    val mark = vm.selectMarkAt
    if (drag == null && path.isEmpty() && threshold == null && taken.size != 8 && outlines.isEmpty() && mark == null) return
    SelectionMarksOver {
        val m = vm.viewMatrix
        SelectionMarks(
            path = path.map { vm.canvasToWindow(it) },
            drag = drag,
            ellipse = vm.selectionKind == SelectionKind.ELLIPSE,
            outlines = outlines.map { outline -> outline.map { vm.canvasToWindow(it) } },
            taken = if (taken.size == 8) List(4) { toScreen(taken[2 * it], taken[2 * it + 1], m) } else emptyList(),
            picked = threshold?.first,
            hover = mark,
        )
    }
    threshold?.let { (_, t) ->
        Box(Modifier.offset(y = barTop).fillMaxWidth().height(24.dp).background(Pc.MessageBar), contentAlignment = Alignment.Center) {
            Text(selectionThresholdText(t), color = Pc.MessageText, fontSize = 14.sp)
        }
    }
}
