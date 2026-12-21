package io.github.artcraftandroid.procraft.ui

import io.github.artcraftandroid.procraft.tr
import io.github.artcraftandroid.procraft.cloud.qtr
import android.graphics.BlurMaskFilter
import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.MutatePriority
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.wrapContentSize
import androidx.compose.foundation.layout.requiredWidth
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.lazy.LazyItemScope
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.Slider
import androidx.compose.material3.TextButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.ClipOp
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.PopupPositionProvider
import androidx.compose.ui.window.PopupProperties
import androidx.compose.ui.zIndex
import io.github.artcraftandroid.procraft.canvas.CanvasViewModel
import io.github.artcraftandroid.procraft.canvas.Panel
import io.github.artcraftandroid.procraft.core.LayerInfo
import io.github.artcraftandroid.procraft.core.LayerOption
import io.github.artcraftandroid.procraft.core.LayerType
import io.github.artcraftandroid.procraft.core.RowDrop
import io.github.artcraftandroid.procraft.core.blendCoast
import io.github.artcraftandroid.procraft.core.blendCoastAt
import io.github.artcraftandroid.procraft.core.blendTap
import io.github.artcraftandroid.procraft.core.blendTapAt
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

private val LayersWidth = 384.dp
private val RowHeight = 69.dp
/** A layer with a mask, and the mask, are a little shorter. */
private val MaskedRowHeight = 65.dp
private val RowGap = 1.dp
/** A dragged row this near an end of the list scrolls it, at most this far a second. */
private val DragEdge = 56.dp
private val DragScroll = 480.dp
/** A dragged row this far out past the panel's side is lifted out of it, to drop elsewhere. */
private val LiftReach = 24.dp
/** A row picked up lifts over a shadow this deep at its full lift, as the row held out of the panel does. */
private val HeldRowShadow = 12.dp

/** How far a row picked up has lifted, 0 (in its place) to 1 (fully lifted), by its [scale]. */
internal fun rowLifted(scale: Float): Float = ((scale - 1f) / (Motion.ARTWORK_LIFTED - 1f)).coerceIn(0f, 1f)

/**
 * A layer's row's scale as it is picked up ([held]) and let go: picked up (held long enough to drag),
 * it lifts under the finger before it moves, as a held artwork does in the gallery, to
 * [Motion.ARTWORK_LIFTED] over [Motion.artworkLift]; let go, it settles back over
 * [Motion.artworkDrop]. (Discord: held, nothing showed it was until the pen moved.)
 */
@Composable
internal fun rememberRowLift(held: Boolean): androidx.compose.runtime.State<Float> =
    androidx.compose.animation.core.animateFloatAsState(
        if (held) Motion.ARTWORK_LIFTED else 1f,
        if (held) Motion.artworkLift() else Motion.artworkDrop(),
    )

/** A row drawn [lift] times its size (see [rememberRowLift]), over a shadow of its [shape] as deep as it has lifted. */
internal fun Modifier.liftedRow(lift: () -> Float, shape: Shape): Modifier = graphicsLayer {
    val scale = lift()
    scaleX = scale
    scaleY = scale
    this.shape = shape
    shadowElevation = rowLifted(scale) * HeldRowShadow.toPx()
}

private val ListCorner = 8.dp
/** A group's row height, and how far in each level of group sits. */
private val GroupHeight = 44.dp
private val GroupIndent = 21.dp
private val GroupLine get() = if (Pc.proShop && !Pc.light) Color(0xFF2D3B52) else Color(0xFF4E4E4E)
/**
 * A closed group's row is taller: its line (20 under the row's top and 20 over its bottom) opens
 * into a window 4 in from them, on its layers' rows drawn small; opening or closing, over this long.
 */
private val GroupClosedHeight = 82.dp
private val GroupLineInset = 20.dp
private val GroupWindowInset = 4.dp
private const val GROUP_TURN_MS = 150
/** The rows' width in the list, which a closed group's window draws its layers' rows to fit. */
private val ListWidth = 360.dp
/** A row's thumbnail (a group's line) held over by a dragged row long enough to take it. */
private val HeldOutline = Color.White
private val MaskOwnerRow = Color(0xFF2C5281)
/** Swiping a row left shows these buttons, each this wide, this far apart. */
private val SwipeButton = 82.dp
private val SwipeGap = 2.dp
private val SwipeFill get() = if (Pc.proShop && !Pc.light) Color(0xFF243045) else Color(0xFF3F3F3F)
private val SwipeInk get() = if (Pc.proShop && !Pc.light) Color(0xFFCAD5E4) else Color(0xFFC1C1C1)
private val SwipeDelete = Color(0xFFFF473D)
/** How far right a row slides to be picked. */
private val PickReach = 72.dp
/** A picked row (the current one stays blue). */
private val PickedRow = Color(0xFF2C5281)
private val LockedLetter get() = if (Pc.proShop && !Pc.light) Color(0xFF5A6B84) else Color(0xFF808080)
/** The options never go higher than this from the window's top (the top bar and a gap). */
private val OptionsTop = 57.dp

/**
 * The layers panel: top layer first. Tap a layer to make it current, tap the current one for its
 * options, tap the blend letter for blend mode and opacity, hold and drag to reorder (out past the
 * panel's side, it is lifted out to drop on the canvas or, through the gallery, into another
 * artwork), swipe left for lock, duplicate and delete, swipe right to pick it to act on with the
 * current one (the title's menu then groups, merges, shares, duplicates or deletes them).
 */
@Composable
fun LayersPanel(vm: CanvasViewModel, arrowX: Dp, modifier: Modifier = Modifier, floating: FloatingFrame? = null) {
    var options by remember { mutableStateOf<ULong?>(null) }
    var blendFor by remember { mutableStateOf<ULong?>(null) }
    // blend modes opening under a layer: the rows under it go at once and the panel grows over where
    // they were; closing, it shrinks back to them and they come back a moment later. [blendAt] is
    // the row they open under (-1 when nothing is moving), [belowShown] the rows under it.
    var blendAt by remember { mutableIntStateOf(-1) }
    var belowShown by remember { mutableFloatStateOf(1f) }
    val blendScope = rememberCoroutineScope()
    var blendSettled by remember { mutableStateOf<kotlinx.coroutines.Job?>(null) }
    fun changeBlend(id: ULong?) {
        if (id == blendFor) return
        val shown = vm.layers.filter { !vm.hidden(it) }
        val at = listOfNotNull(blendFor, id).map { b -> shown.indexOfFirst { it.id == b } }.filter { it >= 0 }.minOrNull() ?: -1
        val opening = id != null
        blendFor = id
        blendAt = at
        belowShown = 0f
        blendSettled?.cancel()
        blendSettled = blendScope.launch {
            kotlinx.coroutines.delay(if (opening) Motion.BLEND_OPEN_MS else Motion.BLEND_CLOSE_MS + Motion.BLEND_ROWS_WAIT_MS)
            androidx.compose.animation.core.animate(0f, 1f, animationSpec = Motion.blendRowsBack()) { v, _ -> belowShown = v }
            blendAt = -1
        }
    }
    var renaming by remember { mutableStateOf<ULong?>(null) }
    var swiped by remember { mutableStateOf<ULong?>(null) }
    var titleMenu by remember { mutableStateOf(false) }
    // ProShop's Layers / Channels / Paths tabs
    var proTab by remember { mutableIntStateOf(0) }
    // the original style's history list, over the layers
    var historyOpen by remember { mutableStateOf(false) }
    // the + offering plugins' kinds of layer beside a plain one
    var addMenu by remember { mutableStateOf(false) }
    // the filter layers' list the +'s Filter Layer opens
    var filterList by remember { mutableStateOf(false) }
    // the +'s Adjustment Layer: the same list, colour adjustments only
    var adjustmentList by remember { mutableStateOf(false) }
    var deletingChosen by remember { mutableStateOf(false) }
    val context = androidx.compose.ui.platform.LocalContext.current
    val scope = rememberCoroutineScope()
    var dragId by remember { mutableStateOf<ULong?>(null) }
    // where the dragged rows were as the drag began, and how far the finger and the list have gone
    // since: the rows follow the finger, whatever place the list lays them in
    var drag by remember { mutableStateOf<RowDrag?>(null) }
    // the rows that go with the dragged one (its mask, a group's layers)
    var dragUnit by remember { mutableStateOf(emptySet<ULong>()) }
    // the drag as the shared core follows it: where the dragged row lands if let go now (held onto
    // a row, its thumbnail outlined), and how far each other row stands aside to show it
    val rowDragging = remember { arrayOfNulls<io.github.artcraftandroid.procraft.core.RowDragging>(1) }
    var dropAt by remember { mutableStateOf<RowDrop?>(null) }
    var asides by remember { mutableStateOf(emptyMap<ULong, Float>()) }
    // where each row is in the window: for dropping a dragged row and placing the options
    val rows = remember { mutableMapOf<ULong, Rect>() }
    // where layers held out of a panel drop: on its rows, within its box
    DisposableEffect(rows) {
        vm.layerRows = rows
        onDispose {
            // (a panel torn off shows floating as it goes from where it hung: that one's rows stay)
            if (vm.layerRows === rows) {
                vm.layerRows = emptyMap()
                vm.layersBox = null
            }
        }
    }

    // a model's meshes are pictured as the model is seen when the panel opens
    if (vm.modelOpen) LaunchedEffect(Unit) { vm.refreshSubmeshThumbnails() }
    // floating in a window of its own: as wide as the window, no arrow, a strip over it and under it
    val side = if (floating != null) ArrowSide.NONE else ArrowSide.TOP
    Popover(floating?.width ?: LayersWidth, arrowX, modifier.onGloballyPositioned { vm.layersBox = it.boundsInWindow() }, side = side) {
        floating?.let { FloatingTop(it) }
        // kept while they fade out
        val open = options?.let { id -> vm.layers.firstOrNull { it.id == id }?.let { l -> rows[id]?.let { l to it } } }
        val last = remember { arrayOfNulls<Pair<LayerInfo, Rect>>(1) }
        if (open != null) last[0] = open
        last[0]?.let { (l, row) -> LayerOptions(open != null, vm, l, row.center.y, onRename = { renaming = l.id }, onDone = { options = null }) }
        Box {
            PanelHeader(
                tr("Layers"),
                chevronOn = vm.anyPicked,
                onTitle = { titleMenu = !titleMenu },
                menu = {
                    LayersTitleMenu(titleMenu, vm, onDismiss = { titleMenu = false }, onShare = {
                        scope.launch {
                            val files = vm.chosenLayerFiles()
                            if (files.isNotEmpty()) offerToShare(vm, context, files, "image/png")
                        }
                    }, onDelete = { deletingChosen = true })
                },
            ) {
                val kinds = vm.layerKinds()
                val filters = vm.layerFilters()
                // always: adjustment, fill layers and layer comps are offered beside a plain layer
                val asks = true
                Box(
                    Modifier.padding(top = 12.dp).size(40.dp, 41.dp).clickable { if (!asks) vm.addLayer() else addMenu = true },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(PcIcons.PlusMedium, contentDescription = tr("New layer"), tint = Pc.PanelGlyph, modifier = Modifier.requiredSize(41.dp))
                    NewLayerMenu(addMenu && asks, kinds, filters.isNotEmpty(), vm, onDismiss = { addMenu = false }, onFilters = { filterList = true }, onAdjustments = { adjustmentList = true })
                }
                if (filterList || adjustmentList || vm.filterLayerBase != null) {
                    // adjustments: the colour ones (curves, hue, saturation, brightness,
                    // contrast, gradient map, black & white, invert...), non-destructive
                    val shown = filters
                    FilterLayerList(
                        shown,
                        onPick = {
                            if (vm.filterLayerBase != null) vm.addFilterLayerClipped(it)
                            else { filterList = false; adjustmentList = false; vm.addFilterLayer(it) }
                        },
                        onClose = { filterList = false; adjustmentList = false; vm.closeFilterLayerList() },
                    )
                }
            }
            // hanging from its button, its grabber tears it off into a window of its own, while a plugin lets it
            if (floating == null && io.github.artcraftandroid.procraft.core.FloatingPanel.LAYERS in Pc.floatingPanels) {
                PanelGrabber(vm, io.github.artcraftandroid.procraft.core.FloatingPanel.LAYERS)
            }
        }
        if (Pc.proShop) {
            ProShopLayersHeader(
                vm,
                proTab,
                onTab = { proTab = it },
                onBlend = { vm.layers.firstOrNull { it.current }?.let { changeBlend(if (blendFor == it.id) null else it.id) } },
            )
        }
        var actionsOpen by remember { mutableStateOf(false) }
        if (!Pc.proShop) {
            Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 6.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Box(
                    Modifier.clip(RoundedCornerShape(10.dp))
                        .background(if (historyOpen) Pc.Accent else Pc.LayerRow)
                        .clickable { historyOpen = !historyOpen; if (historyOpen) actionsOpen = false }
                        .padding(horizontal = 16.dp, vertical = 8.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(tr("History"), color = if (historyOpen) Color.White else Pc.PanelTitle, fontSize = 15.sp, maxLines = 1)
                }
                Box(
                    Modifier.clip(RoundedCornerShape(10.dp))
                        .background(if (actionsOpen) Pc.Accent else Pc.LayerRow)
                        .clickable { actionsOpen = !actionsOpen; if (actionsOpen) historyOpen = false }
                        .padding(horizontal = 16.dp, vertical = 8.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(qtr("Actions", "動作", "动作"), color = if (actionsOpen) Color.White else Pc.PanelTitle, fontSize = 15.sp, maxLines = 1)
                }
            }
        }
        val showHistory = if (Pc.proShop) proTab == 3 else historyOpen
        val showActions = if (Pc.proShop) proTab == 4 else actionsOpen
        // a layer added at the top of what shows comes in there, the rows under it sliding down,
        // rather than the list holding its place and leaving the new row out of sight above
        val list = rememberLazyListState()
        val ids = vm.layers.filter { !vm.hidden(it) }.map { it.id }
        val lastIds = remember { arrayOfNulls<List<ULong>>(1) }
        val before = lastIds[0]
        if (before != null && ids != before) {
            val added = ids.indices.firstOrNull { ids[it] !in before }
            if (added != null && added <= list.firstVisibleItemIndex) list.requestScrollToItem(added)
        }
        lastIds[0] = ids
        var listAt by remember { mutableStateOf(Offset.Zero) }
        val listBox = remember { arrayOf(Rect.Zero) }
        // held near an end of the list it scrolls, faster the nearer, the row staying under the finger
        val rowGap = with(LocalDensity.current) { (if (Pc.proShop) 8.dp else RowGap).toPx() }
        val dragEdge = with(LocalDensity.current) { DragEdge.toPx() }
        val dragScroll = with(LocalDensity.current) { DragScroll.toPx() }
        val liftReach = with(LocalDensity.current) { LiftReach.toPx() }
        LaunchedEffect(dragId) {
            val id = dragId ?: return@LaunchedEffect
            var last = androidx.compose.runtime.withFrameNanos { it }
            while (true) {
                val now = androidx.compose.runtime.withFrameNanos { it }
                val seconds = (now - last) / 1e9f
                last = now
                val d = drag?.takeIf { it.id == id } ?: continue
                // under the finger, wherever the list lays the row
                val y = d.middle()
                // where it lands, by the rows where they show (the gap open); kept still over one a
                // moment, it goes onto it
                rowDragging[0]?.moved(vm.shownRows(d.rowsNow(rows)), rowGap, y, now / 1e9)?.let { step ->
                    dropAt = step.place
                    asides = step.aside.associate { it.id to it.by }
                }
                val box = listBox[0]
                val towards = when {
                    y < box.top + dragEdge -> (y - box.top - dragEdge) / dragEdge
                    y > box.bottom - dragEdge -> (y - box.bottom + dragEdge) / dragEdge
                    else -> 0f
                }.coerceIn(-1f, 1f)
                if (towards != 0f) {
                    val scrolled = list.scrollBy(towards * dragScroll * seconds)
                    drag = drag?.takeIf { it.id == id }?.scrolledBy(scrolled)
                }
            }
        }
        // two rows being pinched, each following its finger part of the way
        var squeeze by remember { mutableStateOf<Squeeze?>(null) }
        if (showHistory) {
            HistoryPanel(vm, Modifier.weight(1f, fill = floating != null))
        } else if (showActions) {
            PsActionsPanel(vm, Modifier.weight(1f, fill = floating != null))
        } else LazyColumn(
            // (floating, it fills its window)
            Modifier.dragScroll(list).weight(1f, fill = floating != null).padding(horizontal = 12.dp)
                .onGloballyPositioned {
                    listAt = it.positionInWindow()
                    listBox[0] = it.boundsInWindow()
                }
                // two rows pinched together merge with every layer between
                .pinchRows({ listAt }, { y -> rows.entries.firstOrNull { y >= it.value.top && y <= it.value.bottom }?.key }, { squeeze = it }) { a, b ->
                    vm.mergeBetween(a, b)
                },
            state = list,
            verticalArrangement = Arrangement.spacedBy(if (Pc.proShop) 8.dp else RowGap),
            contentPadding = PaddingValues(bottom = 12.dp),
            flingBehavior = rememberScrollFling(),
            overscrollEffect = rememberScrollEdges(),
        ) {
            // a closed group's layers are left out
            val shown = vm.layers.filter { !vm.hidden(it) }
            // a layer's row: in the list, or on a model under its submesh, indented
            val layerItem: @Composable LazyItemScope.(Int, LayerInfo, Shape, Dp, String?) -> Unit = { index, l, shape, indent, subtitle ->
                val dragging = l.id in dragUnit
                DisposableEffect(l.id) { onDispose { rows.remove(l.id) } }
                // scrolled out of the list as it is dragged, the row stays, its gesture going on
                val pinnable = androidx.compose.ui.layout.LocalPinnableContainer.current
                val pinned = remember { arrayOfNulls<androidx.compose.ui.layout.PinnableContainer.PinnedHandle>(1) }
                // standing aside to open the gap where the dragged rows land
                val aside by androidx.compose.animation.core.animateFloatAsState(
                    if (dragId == null || dragging) 0f else asides[l.id] ?: 0f,
                    Motion.rowFade(),
                )
                val lift = rememberRowLift(dragging)
                Column(
                    Modifier.animateItem(Motion.rowFade(), if (dragging || blendAt >= 0) null else Motion.rowMove(), Motion.rowFade())
                        .onGloballyPositioned { rows[l.id] = it.boundsInWindow() }
                        .zIndex(if (dragging) 1f else squeeze?.above(l.id) ?: 0f)
                        // dragged, drawn under the finger from wherever the list lays it (scrolled
                        // away, it lays the row beside the rows it shows, not where it belongs)
                        .layout { measurable, constraints ->
                            val placeable = measurable.measure(constraints)
                            layout(placeable.width, placeable.height) {
                                // (read only by the dragged rows: the others aren't placed again as it moves)
                                val d = if (dragging) drag else null
                                if (d != null) {
                                    val shift = coordinates?.positionInWindow()?.let { d.shift(l.id, it.y) } ?: (d.moved + d.scrolled)
                                    placeable.placeWithLayer(0, 0) { translationY = shift }
                                } else {
                                    placeable.place(0, 0)
                                }
                            }
                        }
                        .graphicsLayer {
                            translationY = if (dragging) 0f else (squeeze?.offset(l.id) ?: 0f) + aside
                            alpha = if (blendAt in 0 until index) belowShown else 1f
                        }
                        .liftedRow({ lift.value }, shape)
                        .twoFingers(
                            l.kind == LayerType.PAINT,
                            onTap = {
                                // two fingers tapped on a layer (not a group or mask): its opacity, dragged across the canvas
                                vm.selectLayer(l.id)
                                vm.startLayerOpacity()
                            },
                            // swiped right, its Alpha Lock on or off; held, its contents selected
                            onSwipeRight = { vm.toggleAlphaLock(l) },
                            onHold = { vm.selectLayerContents(l) },
                        )
                        .pointerInput(l.id) {
                            if (l.kind == LayerType.MASK) return@pointerInput
                            detectDragGesturesAfterLongPress(
                                onDragStart = {
                                    val unit = vm.movingWith(l) + l.id
                                    dragId = l.id
                                    drag = RowDrag(l.id, unit.mapNotNull { k -> rows[k]?.let { k to it } }.toMap())
                                    dragUnit = unit
                                    rowDragging[0]?.close()
                                    rowDragging[0] = vm.dragRows(l.id)
                                    dropAt = null
                                    asides = emptyMap()
                                    swiped = null
                                    pinned[0] = pinnable?.pin()
                                },
                                onDrag = { change, amount ->
                                    change.consume()
                                    drag = drag?.takeIf { it.id == l.id }?.movedBy(amount.y)
                                    // dragged out past the panel's side, the row (with what goes with it) is
                                    // lifted out, held by the finger from then on wherever it goes
                                    val at = vm.fingersAt[change.id]
                                    val box = vm.layersBox
                                    if (at != null && box != null && (at.x < box.left - liftReach || at.x > box.right + liftReach)) {
                                        vm.liftLayers(l, change.id, at, drag?.corner() ?: at)
                                    }
                                },
                                onDragEnd = {
                                    // where its middle came to rest under the finger, placed as the core places it,
                                    // by the other rows where they are and its own where its place is now
                                    drag?.takeIf { it.id == l.id }?.let { d ->
                                        val at = System.nanoTime() / 1e9
                                        rowDragging[0]?.moved(vm.shownRows(d.rowsNow(rows)), rowGap, d.middle(), at)?.let { vm.dropRow(l, it.place) }
                                    }
                                    dragId = null
                                    drag = null
                                    dragUnit = emptySet()
                                    rowDragging[0]?.close()
                                    rowDragging[0] = null
                                    dropAt = null
                                    asides = emptyMap()
                                    pinned[0]?.release()
                                    pinned[0] = null
                                },
                                onDragCancel = {
                                    dragId = null
                                    drag = null
                                    dragUnit = emptySet()
                                    rowDragging[0]?.close()
                                    rowDragging[0] = null
                                    dropAt = null
                                    asides = emptyMap()
                                    pinned[0]?.release()
                                    pinned[0] = null
                                },
                            )
                        },
                ) {
                    val onTap = {
                        swiped = null
                        // on a model the row means the layer itself: its colour, no channel's tile
                        if (vm.modelOpen && vm.channelTileChosen && l.kind != LayerType.GROUP) {
                            vm.leaveChannelTiles()
                            if (!l.current) vm.selectLayer(l.id)
                        } else if (vm.anyPicked) {
                            // picks give way to the layer tapped, the current one too
                            vm.selectLayer(l.id)
                            options = null
                        } else if (l.current) {
                            options = if (options == l.id) null else l.id
                            changeBlend(null)
                        } else {
                            vm.selectLayer(l.id)
                            options = null
                        }
                    }
                    // renamed in place
                    val name: @Composable (Color, Modifier) -> Unit = { ink, m ->
                        if (renaming == l.id) {
                            InlineName(l.name, ink, 17.sp, m) {
                                vm.rename(l, it)
                                renaming = null
                            }
                        } else {
                            Text(l.name, color = ink, fontSize = 17.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = m)
                        }
                    }
                    SwipeRow(vm, l, open = swiped == l.id, enabled = dragId == null, onOpen = { swiped = if (it) l.id else null }, onPick = { vm.pickLayer(l) }) {
                        // held over long enough to go onto it: its thumbnail (a group's line) outlined
                        val held = (dropAt as? RowDrop.Onto)?.target == l.id
                        if (l.kind == LayerType.GROUP) {
                            GroupRow(vm, l, shape, name, onTap, indent, held) { vm.toggleCollapsed(l) }
                        } else LayerRow(
                            vm,
                            l,
                            shape,
                            name,
                            // the current mask's layer, or the current layer's mask
                            owner = vm.layers.any {
                                it.current && (it.kind == LayerType.MASK && it.parent == l.id || l.kind == LayerType.MASK && l.parent == it.id)
                            },
                            onTap = onTap,
                            onBlend = {
                                changeBlend(if (blendFor == l.id) null else l.id)
                                options = null
                            },
                            indent = indent,
                            subtitle = subtitle,
                            // on a model: its channels, and the row giving its blue to the channel painted
                            onCube = if (vm.modelOpen && l.kind != LayerType.MASK) ({ vm.toggleChannelTray(l.id) }) else null,
                            cubeLit = vm.modelOpen && l.current && vm.channelTileChosen,
                            selected = l.current && !(vm.modelOpen && vm.channelTileChosen),
                            held = held,
                        )
                    }
                    if (l.smartFilters.isNotEmpty()) SmartFilterRows(vm, l, indent)
                    if (vm.modelOpen && vm.channelTrayFor == l.id) ChannelTray(vm, l)
                    // the blend modes open under the row, the panel growing as they fade in, and close back
                    androidx.compose.animation.AnimatedVisibility(
                        blendFor == l.id,
                        // held at the top, uncovered as the panel grows and covered as it shrinks
                        enter = androidx.compose.animation.expandVertically(Motion.blendOpenSize(), expandFrom = Alignment.Top) +
                            androidx.compose.animation.fadeIn(Motion.blendOpen()),
                        exit = androidx.compose.animation.shrinkVertically(Motion.blendCloseSize(), shrinkTowards = Alignment.Top) +
                            androidx.compose.animation.fadeOut(Motion.blendClose()),
                    ) { BlendEditor(vm, l, open = blendFor == l.id) }
                }
            }
            if (!vm.modelOpen) {
                itemsIndexed(shown, key = { _, l -> l.id.toLong() }) { index, l ->
                    // the list's ends round; the rows between are square
                    // ProShop's rows are separate cards, rounded all round, as the mockup draws them
                    val shape = if (Pc.proShop) RoundedCornerShape(14.dp) else RoundedCornerShape(
                        topStart = if (index == 0) ListCorner else 0.dp,
                        topEnd = if (index == 0) ListCorner else 0.dp,
                        bottomStart = if (index == shown.size - 1) ListCorner else 0.dp,
                        bottomEnd = if (index == shown.size - 1) ListCorner else 0.dp,
                    )
                    layerItem(index, l, shape, 0.dp, null)
                }
            } else {
                // on a model: each texture set headed by its name, its meshes under it; the open
                // mesh's texture set's layers under that, shared by every mesh in the set
                vm.textureSets.forEachIndexed { set, setName ->
                    val meshes = vm.submeshes.withIndex().filter { it.value.textureSet.toInt() == set }
                    if (meshes.isEmpty()) return@forEachIndexed
                    item(key = "set $set") { SetHeader(setName, first = set == 0) }
                    meshes.forEachIndexed { k, (m, info) ->
                        val open = vm.openSubmesh == m
                        val lastMesh = k == meshes.size - 1
                        val layersUnder = open && set == vm.textureSet && shown.isNotEmpty()
                        item(key = "mesh $m") {
                            SubmeshRow(
                                vm,
                                m,
                                info.name,
                                open = layersUnder,
                                shape = RoundedCornerShape(
                                    topStart = if (k == 0) ListCorner else 0.dp,
                                    topEnd = if (k == 0) ListCorner else 0.dp,
                                    bottomStart = if (lastMesh && !layersUnder) ListCorner else 0.dp,
                                    bottomEnd = if (lastMesh && !layersUnder) ListCorner else 0.dp,
                                ),
                            )
                        }
                        if (layersUnder) {
                            itemsIndexed(shown, key = { _, l -> "layer ${l.id}" }) { index, l ->
                                val end = lastMesh && index == shown.size - 1
                                val shape = RoundedCornerShape(bottomStart = if (end) ListCorner else 0.dp, bottomEnd = if (end) ListCorner else 0.dp)
                                layerItem(index, l, shape, GroupIndent, if (meshes.size > 1) tr("Shared") else null)
                            }
                        }
                    }
                }
            }
            // it moves down and up with the rows above it
            if (!vm.modelOpen) item(key = "background") {
                Box(
                    Modifier.animateItem(null, if (dragId != null || blendAt >= 0) null else Motion.rowMove(), null)
                        .padding(top = 10.dp).graphicsLayer { alpha = if (blendAt >= 0) belowShown else 1f },
                ) {
                    Column {
                        BackgroundRow(vm)
                        PluginLayersRows(vm)
                    }
                }
            }
        }
        if (Pc.proShop) {
            ProShopLayersBottom(
                onAdd = { addMenu = true },
                onAdjustments = { filterList = true },
                onMask = { vm.layers.firstOrNull { it.current }?.let { vm.addMask(vm.ownerOf(it)) } },
                onFx = { vm.layers.firstOrNull { it.current }?.let { vm.openLayerEffects(vm.ownerOf(it)) } },
                onComps = { vm.openLayerComps() },
            )
        }
        floating?.let { FloatingBottom(it) }
    }
    // Delete on a locked layer's row: why not, OK alone
    Alert(
        if (vm.lockedDeleteTold) Unit else null,
        title = { tr("Locked layer selection") },
        message = { tr("A locked layer can’t be deleted. Unlock it first.") },
        action = tr("OK"),
        icon = PcIcons.PageLocked,
        destructive = false,
        alone = true,
        onCancel = { vm.lockedDeleteTold = false },
        onAction = { vm.lockedDeleteTold = false },
    )
    // the title menu's Delete asks first
    Alert(
        if (deletingChosen) Unit else null,
        title = { tr("Delete these layers?") },
        message = { tr("Undo brings them back.") },
        action = tr("Delete"),
        icon = PcIcons.Trash,
        onCancel = { deletingChosen = false },
        onAction = {
            // as measured, a locked one among them stops it, said why
            if (vm.chosenLocked()) vm.lockedDeleteTold = true else vm.deletePicked()
            deletingChosen = false
        },
    )
    FillSettingsDialog(vm)
    LayerCompsDialog(vm)
}

/** A fill layer's settings: its kind, the paint colours, angle and scale/pattern. */
@Composable
private fun FillSettingsDialog(vm: CanvasViewModel) {
    val info = vm.fillSettings ?: return
    AlertDialog(
        containerColor = if (Pc.proShop && !Pc.light) Color(0xFF141C28) else androidx.compose.material3.MaterialTheme.colorScheme.surface,
        onDismissRequest = { vm.closeFillSettings() },
        title = { Text(tr("Fill Settings")) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    listOf(tr("Solid Color Fill"), tr("Gradient Fill"), tr("Pattern Fill")).forEachIndexed { kind, label ->
                        TextButton(onClick = { vm.applyFillSettings(info.copy(kind = kind.toUInt())) }) {
                            Text(label, color = if (info.kind == kind.toUInt()) Pc.Accent else Pc.MenuInk)
                        }
                    }
                }
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    Box(Modifier.size(36.dp).clip(RoundedCornerShape(8.dp)).background(Color(info.r, info.g, info.b)))
                    Box(Modifier.size(36.dp).clip(RoundedCornerShape(8.dp)).background(Color(info.r2, info.g2, info.b2)))
                    TextButton(onClick = { vm.fillColoursFromPaint() }) { Text(tr("Use Paint Colors")) }
                }
                if (info.kind != 0u) {
                    // slid locally, applied (and redrawn) when let go: one undo step a drag
                    var angle by remember(info.angle) { mutableFloatStateOf(info.angle) }
                    var scale by remember(info.scale) { mutableFloatStateOf(info.scale) }
                    Text(tr("Angle") + " ${angle.roundToInt()}°", color = Pc.MenuInk)
                    Slider(
                        angle, { angle = it }, valueRange = 0f..360f,
                        onValueChangeFinished = { vm.applyFillSettings(info.copy(angle = angle)) },
                    )
                    Text(tr("Scale") + " ${scale.roundToInt()}", color = Pc.MenuInk)
                    Slider(
                        scale, { scale = it }, valueRange = 4f..256f,
                        onValueChangeFinished = { vm.applyFillSettings(info.copy(scale = scale)) },
                    )
                }
                if (info.kind == 2u) {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        listOf(tr("Checker"), tr("Dots"), tr("Stripes"), tr("Crosshatch")).forEachIndexed { pattern, label ->
                            TextButton(onClick = { vm.applyFillSettings(info.copy(pattern = pattern.toUInt())) }) {
                                Text(label, color = if (info.pattern == pattern.toUInt()) Pc.Accent else Pc.MenuInk)
                            }
                        }
                    }
                }
            }
        },
        confirmButton = { TextButton(onClick = { vm.closeFillSettings() }) { Text(tr("Done")) } },
    )
}

/** Layer comps: save the layers as they stand, apply, update or delete a saved comp. */
@Composable
private fun LayerCompsDialog(vm: CanvasViewModel) {
    if (!vm.layerCompsOpen) return
    AlertDialog(
        containerColor = if (Pc.proShop && !Pc.light) Color(0xFF141C28) else androidx.compose.material3.MaterialTheme.colorScheme.surface,
        onDismissRequest = { vm.closeLayerComps() },
        title = { Text(tr("Layer Comps")) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                if (vm.layerComps.isEmpty()) Text(tr("No layer comps yet."), color = Pc.MenuInk)
                for (comp in vm.layerComps) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(comp.name, color = Pc.MenuInk, modifier = Modifier.weight(1f))
                        TextButton(onClick = { vm.applyLayerComp(comp.id) }) { Text(tr("Apply")) }
                        TextButton(onClick = { vm.updateLayerComp(comp.id) }) { Text(tr("Update")) }
                        TextButton(onClick = { vm.deleteLayerComp(comp.id) }) { Text(tr("Delete"), color = Pc.MenuDanger) }
                    }
                }
                TextButton(onClick = { vm.addLayerComp() }) { Text(tr("New Layer Comp")) }
            }
        },
        confirmButton = { TextButton(onClick = { vm.closeLayerComps() }) { Text(tr("Done")) } },
    )
}

/**
 * A layer's smart filters under its row, last applied first as Photoshop lists them:
 * tap a name to edit its values, the eye shows or hides it, the chevrons move it in
 * the order they are applied, and the trash takes it away. Each is one undo step.
 */
@Composable
private fun SmartFilterRows(vm: CanvasViewModel, l: LayerInfo, indent: Dp) {
    Column(
        Modifier.fillMaxWidth().padding(start = indent + 42.dp, end = 6.dp, top = 3.dp, bottom = 3.dp),
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        Text(
            tr("Smart Filters"),
            color = Pc.PanelGlyph,
            fontSize = 12.sp,
            fontWeight = FontWeight.Bold,
            maxLines = 1,
            modifier = Modifier.padding(start = 8.dp, bottom = 1.dp),
        )
        val shown = l.smartFilters.reversed()
        for ((place, item) in shown.withIndex()) {
            Row(
                Modifier.fillMaxWidth().height(36.dp).clip(RoundedCornerShape(8.dp))
                    .background(Pc.LayerRow).padding(start = 4.dp, end = 2.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    Modifier.size(34.dp, 36.dp).clickable { vm.toggleSmartFilter(l, item.index, !item.enabled) },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        if (item.enabled) PcIcons.Tick else PcIcons.EyeStruck,
                        contentDescription = tr("Smart Filters"),
                        tint = if (item.enabled) Pc.Accent else Pc.PanelGlyph,
                        modifier = Modifier.size(19.dp),
                    )
                }
                Text(
                    item.name,
                    color = if (item.enabled) Pc.MenuInk else Pc.MenuDisabled,
                    fontSize = 15.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f).clickable { vm.editSmartFilter(l, item.index) }
                        .padding(vertical = 8.dp),
                )
                // up the list is applied later, down it earlier
                Box(
                    Modifier.size(30.dp, 36.dp).clickable(enabled = place > 0) {
                        vm.moveSmartFilter(l, item.index, 1)
                    },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        PcIcons.ChevronDown,
                        contentDescription = tr("Move Smart Filter Up"),
                        tint = if (place > 0) Pc.PanelGlyph else Pc.MenuDisabled,
                        modifier = Modifier.size(18.dp).graphicsLayer { rotationZ = 180f },
                    )
                }
                Box(
                    Modifier.size(30.dp, 36.dp).clickable(enabled = place < shown.size - 1) {
                        vm.moveSmartFilter(l, item.index, -1)
                    },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        PcIcons.ChevronDown,
                        contentDescription = tr("Move Smart Filter Down"),
                        tint = if (place < shown.size - 1) Pc.PanelGlyph else Pc.MenuDisabled,
                        modifier = Modifier.size(18.dp),
                    )
                }
                Box(
                    Modifier.size(34.dp, 36.dp).clickable { vm.removeSmartFilter(l, item.index) },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        PcIcons.Trash,
                        contentDescription = tr("Delete Smart Filter"),
                        tint = Pc.MenuDanger,
                        modifier = Modifier.size(18.dp),
                    )
                }
            }
        }
    }
}

/**
 * The title's menu, under it: Select All; Group and Merge (with layers picked); Share and
 * Duplicate; Delete.
 */
@Composable
private fun LayersTitleMenu(open: Boolean, vm: CanvasViewModel, onDismiss: () -> Unit, onShare: () -> Unit, onDelete: () -> Unit) {
    val picked = vm.anyPicked
    // mostly over the panel, whose rows the canvas's frosting doesn't blur: nearly solid
    LibraryMenu(
        open,
        androidx.compose.ui.graphics.TransformOrigin(0.5f, 0f),
        MenuPlace { a, size -> IntOffset(a.center.x - size.width / 2, a.bottom) },
        onDismiss,
        overPanel = true,
    ) {
        MenuItem(PcIcons.MenuSelectAll, tr("Select All")) {
            onDismiss()
            vm.pickAllLayers()
        }
        MenuDivider()
        if (picked) {
            MenuItem(PcIcons.MenuGroup, tr("Group")) {
                onDismiss()
                vm.groupPicked()
            }
            MenuItem(PcIcons.MenuMerge, tr("Merge")) {
                onDismiss()
                vm.mergePicked()
            }
            MenuDivider()
        }
        MenuItem(PcIcons.MenuShare, tr("Share")) {
            onDismiss()
            onShare()
        }
        MenuItem(PcIcons.MenuDuplicate, tr("Duplicate")) {
            onDismiss()
            vm.duplicatePicked()
        }
        MenuDivider()
        MenuItem(PcIcons.MenuTrash, tr("Delete"), Pc.MenuDanger) {
            onDismiss()
            onDelete()
        }
    }
}

/**
 * The + with plugins' kinds of layer on: a plain layer, or one of each kind, named as the plugin names it; with
 * filter layers offered ([filters]), a Filter Layer that lists them ([onFilters]).
 */
@Composable
private fun NewLayerMenu(
    open: Boolean,
    kinds: List<io.github.artcraftandroid.procraft.core.PluginKind>,
    filters: Boolean,
    vm: CanvasViewModel,
    onDismiss: () -> Unit,
    onFilters: () -> Unit,
    onAdjustments: () -> Unit = onFilters,
) {
    LibraryMenu(
        open,
        androidx.compose.ui.graphics.TransformOrigin(1f, 0f),
        MenuPlace { a, size -> IntOffset(a.right - size.width, a.bottom) },
        onDismiss,
        overPanel = true,
    ) {
        MenuItem(PcIcons.MenuNewLayer, tr("Layer")) {
            onDismiss()
            vm.addLayer()
        }
        for (kind in kinds) {
            // beside its badge, as its layers' thumbnails show it (a plug when it draws none)
            val badge = remember(kind) { io.github.artcraftandroid.procraft.core.pluginKindBadge(kind) }
            val ink = Pc.MenuInk
            MenuItem(kind.label, ink, null, onClick = {
                onDismiss()
                vm.addPluginLayer(kind.key)
            }) {
                androidx.compose.foundation.Canvas(Modifier.size(MenuBadgeWidth, MenuBadgeHeight)) { badgeDrawing(badge, ink, MenuBadgeLine.toPx()) }
            }
        }
        if (filters) {
            val badge = remember { io.github.artcraftandroid.procraft.core.filterLayerBadge() }
            val ink = Pc.MenuInk
            MenuItem(tr("Filter Layer"), ink, null, onClick = {
                onDismiss()
                onFilters()
            }) {
                androidx.compose.foundation.Canvas(Modifier.size(MenuBadgeWidth, MenuBadgeHeight)) { badgeDrawing(badge, ink, MenuBadgeLine.toPx()) }
            }
        }
        MenuDivider()
        MenuItem(tr("Solid Color Fill"), Pc.MenuInk, null, onClick = { onDismiss(); vm.addFillLayer(0u) }) {}
        MenuItem(tr("Gradient Fill"), Pc.MenuInk, null, onClick = { onDismiss(); vm.addFillLayer(1u) }) {}
        MenuItem(tr("Pattern Fill"), Pc.MenuInk, null, onClick = { onDismiss(); vm.addFillLayer(2u) }) {}
        MenuDivider()
        MenuItem(tr("Layer Comps"), Pc.MenuInk, null, onClick = { onDismiss(); vm.openLayerComps() }) {}
    }
}

/** A kind's badge as a menu row's glyph: its box 1.6 times a thumbnail's (18 by 14), its lines as thick as the menu glyphs'. */
private val MenuBadgeWidth = 28.8.dp
private val MenuBadgeHeight = 22.4.dp
private val MenuBadgeLine = 2.4.dp

/**
 * A row that slides left to show Lock, Duplicate (not for a mask) and Delete, or a little right to
 * pick it ([onPick]), springing back.
 */
@Composable
private fun SwipeRow(
    vm: CanvasViewModel,
    l: LayerInfo,
    open: Boolean,
    enabled: Boolean,
    onOpen: (Boolean) -> Unit,
    onPick: () -> Unit,
    content: @Composable () -> Unit,
) {
    SlidingLayerRow(l.id, if (l.kind == LayerType.MASK) 2 else 3, open, enabled, onOpen, onPick, actions = {
        SwipeAction(if (l.locked) tr("Unlock") else tr("Lock"), SwipeFill, SwipeInk) {
            vm.toggleLocked(l)
            onOpen(false)
        }
        if (l.kind != LayerType.MASK) SwipeAction(tr("Duplicate"), SwipeFill, SwipeInk) {
            vm.duplicate(l)
            onOpen(false)
        }
        // the only layer can't go: it is cleared instead
        val alone = vm.layers.count { it.kind != LayerType.MASK } == 1
        SwipeAction(if (alone) tr("Clear") else tr("Delete"), SwipeDelete, Color.White) {
            if (alone) vm.clear(l) else vm.deleteAsking(l)
            onOpen(false)
        }
    }, content = content)
}

/**
 * A layer's row ([key]) that slides left to show its [buttons] buttons ([actions]), or a little right to pick it
 * ([onPick]), springing back. Let go, [opens] tells from the finger's whole way across (points, left negative) and
 * whether it was [open] whether it is open now ([onOpen] when that changes). The row is told from the list's scroll
 * as the brushes' are ([detectRowSwipe]).
 */
@Composable
internal fun SlidingLayerRow(
    key: Any,
    buttons: Int,
    open: Boolean,
    enabled: Boolean,
    onOpen: (Boolean) -> Unit,
    onPick: () -> Unit,
    opens: (moved: Float, open: Boolean) -> Boolean = { moved, was -> io.github.artcraftandroid.procraft.core.layerRowOpens(moved, was) },
    actions: @Composable RowScope.() -> Unit,
    content: @Composable () -> Unit,
) {
    // the row slides 6 past the buttons
    val reach = with(LocalDensity.current) { (SwipeButton * buttons + SwipeGap * (buttons - 1) + 6.dp).toPx() }
    val pickReach = with(LocalDensity.current) { PickReach.toPx() }
    val offset = remember { Animatable(0f) }
    val scope = rememberCoroutineScope()
    LaunchedEffect(open, reach) { offset.animateTo(if (open) -reach else 0f, Motion.swipeSettle()) }
    var width by remember { mutableIntStateOf(0) }
    // the buttons show only where the row has slid off them, sliding in from the right (they
    // showed whole through its clear row, Delete first, as soon as it moved)
    val slid = { swipeShownAt(offset.value, false) }
    // the list only clips top and bottom; a slid row stops at its edge
    Box(Modifier.clipToBounds().onSizeChanged { width = it.width }) {
        if (swipeButtonsFrom(slid(), width) != null) {
            Row(
                Modifier.matchParentSize().drawWithContent {
                    val from = swipeButtonsFrom(slid(), size.width.roundToInt()) ?: return@drawWithContent
                    clipRect(left = from.toFloat()) { this@drawWithContent.drawContent() }
                },
                horizontalArrangement = Arrangement.spacedBy(SwipeGap, Alignment.End),
                content = actions,
            )
        }
        Box(
            Modifier.offset { IntOffset(offset.value.roundToInt(), 0) }.pointerInput(key, open, enabled, reach) {
                if (!enabled) return@pointerInput
                // where the row lay as the drag began
                var start = 0f
                // told from the list's scroll as the brushes' are (a slanted scroll slid rows open)
                detectRowSwipe(
                    onDragStart = { start = offset.value },
                    onHorizontalDrag = { change, amount ->
                        change.consume()
                        // closed, it goes right as far as picking takes
                        scope.launch { offset.snapTo((offset.value + amount).coerceIn(-reach, if (open) 0f else pickReach)) }
                    },
                    onDragEnd = {
                        if (offset.value > pickReach / 2f) {
                            onPick()
                            scope.launch { offset.animateTo(0f, Motion.swipeSettle()) }
                            return@detectRowSwipe
                        }
                        val moved = layerSwipeMoved(offset.value, start, RowSwipeSlop.toPx(), density)
                        val opened = opens(moved, open)
                        if (opened == open) scope.launch { offset.animateTo(if (open) -reach else 0f, Motion.swipeSettle()) } else onOpen(opened)
                    },
                    onDragCancel = { scope.launch { offset.animateTo(if (open) -reach else 0f, Motion.swipeSettle()) } },
                )
            },
        ) { content() }
    }
}

/**
 * How far (points, left negative) the finger went across a layer's row that lay at [start] and slid to [at]
 * (pixels, [density] a point): the drag's moves leave out its slop ([slop] pixels, [RowSwipeSlop]), added back here, so the
 * core's slight swipe (`layerRowOpens`) is the finger's whole way.
 */
internal fun layerSwipeMoved(at: Float, start: Float, slop: Float, density: Float): Float {
    val slid = at - start
    return (slid + Math.copySign(slop, slid)) / density
}

@Composable
private fun SwipeAction(label: String, fill: Color, ink: Color, onClick: () -> Unit) {
    Box(
        Modifier.width(SwipeButton).fillMaxHeight().clip(RoundedCornerShape(8.dp)).background(fill).clickable(onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Text(label, color = ink, fontSize = 15.sp, fontWeight = FontWeight.Medium, maxLines = 1)
    }
}

/** A panel's title row, [height] tall: the title [start] in, its menu chevron, and [action] [end] from the right. */
@Composable
internal fun PanelHeader(
    title: String,
    start: Dp = 24.dp,
    end: Dp = 18.dp,
    height: Dp = 64.dp,
    chevron: Boolean = true,
    chevronOn: Boolean = false,
    onTitle: (() -> Unit)? = null,
    menu: @Composable () -> Unit = {},
    action: @Composable () -> Unit,
) {
    Box(Modifier.fillMaxWidth().height(height)) {
        Row(
            Modifier.align(Alignment.TopStart).padding(start = start, top = 19.dp)
                .then(if (onTitle != null) Modifier.clickable(interactionSource = null, indication = null, onClick = onTitle) else Modifier),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(title, color = Pc.PanelTitle, fontSize = if (Pc.proShop) 20.sp else 24.sp, fontWeight = FontWeight.Bold, maxLines = 1)
            menu()
            if (chevron) {
                Box(
                    Modifier.padding(start = 10.dp).offset(y = (-1.5).dp).size(17.dp).clip(CircleShape)
                        .background(if (chevronOn) Pc.RowSelected else Pc.ChevronDisc),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(PcIcons.ChevronDown, contentDescription = null, tint = Pc.ChevronGlyph, modifier = Modifier.size(13.dp))
                }
            }
        }
        Box(Modifier.align(Alignment.TopEnd).padding(end = end)) { action() }
    }
}

/** A row's name, where it always is; locked, a small padlock in the gap before it. */
@Composable
private fun LockedName(l: LayerInfo, ink: Color, name: @Composable (Color, Modifier) -> Unit, modifier: Modifier) {
    Box(modifier, contentAlignment = Alignment.CenterStart) {
        // the padlock's glyph ends 12 short of the name
        if (l.locked) Icon(PcIcons.LockRow, contentDescription = tr("Locked"), tint = ink, modifier = Modifier.offset(x = 3.dp).size(17.dp))
        name(ink, Modifier.padding(start = 29.dp, end = 6.dp))
    }
}

/**
 * A group's row: where a thumbnail would be, a line while it is open or, closed (the row taller),
 * a window on its layers' rows drawn small; its name, its open or closed arrow and its box. Held
 * over by a dragged row long enough to take it ([held]), the line or window is outlined.
 */
@Composable
private fun GroupRow(
    vm: CanvasViewModel,
    l: LayerInfo,
    shape: Shape,
    name: @Composable (Color, Modifier) -> Unit,
    onTap: () -> Unit,
    indent: Dp,
    held: Boolean,
    onToggle: () -> Unit,
) {
    val height by androidx.compose.animation.core.animateDpAsState(
        if (l.collapsed) GroupClosedHeight else GroupHeight,
        androidx.compose.animation.core.tween(GROUP_TURN_MS, easing = androidx.compose.animation.core.LinearEasing),
        label = tr("group row"),
    )
    // 0 open, 1 closed: the line's 20 above and below become 4, the line the window between
    val closed = ((height - GroupHeight) / (GroupClosedHeight - GroupHeight)).coerceIn(0f, 1f)
    val inset = androidx.compose.ui.unit.lerp(GroupLineInset, GroupWindowInset, closed)
    val window = RoundedCornerShape(androidx.compose.ui.unit.lerp(2.dp, 4.dp, closed))
    Row(
        Modifier.fillMaxWidth().height(height).clip(shape)
            .background(if (Pc.proShop && l.current) Color(0xFF22314A) else if (l.current) Pc.RowSelected else if (l.picked) PickedRow else Pc.LayerRow)
            .then(if (Pc.proShop && l.current) Modifier.border(1.5.dp, Pc.ProAccent, shape) else Modifier)
            .labelled(l)
            .clickable(onClick = onTap)
            .padding(start = indent + GroupIndent * l.depth.toInt()),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        val ink = if (l.current || l.picked) Color.White else Pc.PanelTitle
        Box(
            Modifier.padding(start = 4.dp).size(93.dp, height - inset * 2).clip(window).background(GroupLine)
                .then(if (held) Modifier.border(2.dp, HeldOutline, window) else Modifier),
        ) {
            if (closed > 0f) GroupContents(vm, l)
        }
        LockedName(l, ink, name, Modifier.weight(1f))
        Box(Modifier.offset(x = 8.dp).size(44.dp, GroupHeight).clickable(onClick = onToggle), contentAlignment = Alignment.Center) {
            Icon(if (l.collapsed) PcIcons.ChevronRight else PcIcons.ChevronDown, contentDescription = if (l.collapsed) tr("Open") else tr("Close"), tint = ink, modifier = Modifier.size(16.dp))
        }
        Box(Modifier.size(44.dp, GroupHeight).visibilityTouch(vm, l), contentAlignment = Alignment.Center) {
            CheckBox(l.visible && !l.soloedOut, if (l.current || l.picked) Color.White else Pc.CheckFill)
        }
        Spacer(Modifier.width(8.dp))
    }
}

/**
 * A closed group's layers' rows as the panel would list them open, drawn small to fit its window's
 * width less 1 on each side, from its top: their fills, thumbnails, names, blend letters and boxes.
 */
@Composable
private fun GroupContents(vm: CanvasViewModel, group: LayerInfo) {
    // a group closed inside it keeps its own layers out
    val inside = vm.layers.filter { l ->
        vm.isInside(l, group.id) && vm.layers.none { it.kind == LayerType.GROUP && it.collapsed && it.id != group.id && vm.isInside(l, it.id) && vm.isInside(it, group.id) }
    }
    androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxSize()) {
        val scale = (maxWidth - 2.dp) / ListWidth
        Column(
            Modifier.wrapContentSize(Alignment.TopStart, unbounded = true).requiredWidth(ListWidth)
                .graphicsLayer {
                    scaleX = scale
                    scaleY = scale
                    transformOrigin = androidx.compose.ui.graphics.TransformOrigin(0f, 0f)
                    translationX = 1.dp.toPx()
                    translationY = 1.dp.toPx()
                },
            verticalArrangement = Arrangement.spacedBy(RowGap),
        ) {
            inside.forEach { MiniRow(vm, it, (it.depth.toInt() - group.depth.toInt() - 1).coerceAtLeast(0)) }
        }
    }
}

/** A row of a closed group's window, as its row in the list looks, without its controls. */
@Composable
private fun MiniRow(vm: CanvasViewModel, l: LayerInfo, depth: Int) {
    val mask = l.kind == LayerType.MASK
    val masked = vm.hasMask(l)
    val group = l.kind == LayerType.GROUP
    val ink = if (l.current || l.picked) Color.White else Pc.PanelTitle
    Row(
        Modifier.fillMaxWidth().height(if (group) GroupHeight else if (mask || masked) MaskedRowHeight else RowHeight)
            .background(if (l.current) Pc.RowSelected else if (l.picked) PickedRow else Pc.LayerRow)
            .labelled(l)
            .padding(start = GroupIndent * depth),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (group) {
            Box(Modifier.padding(start = 4.dp).size(93.dp, 4.dp).clip(RoundedCornerShape(2.dp)).background(GroupLine))
        } else {
            val corner = 4.dp
            val thumbShape = when {
                mask -> RoundedCornerShape(topStart = corner, topEnd = corner)
                masked -> RoundedCornerShape(bottomStart = corner, bottomEnd = corner)
                else -> RoundedCornerShape(corner)
            }
            Box(Modifier.padding(start = 4.dp).offset(y = if (mask) 2.dp else if (masked) (-2).dp else 0.dp)) {
                Thumb(vm, l, thumbShape)
                if (mask) MaskLinkBadge(vm, l, interactive = false, modifier = Modifier.align(Alignment.BottomEnd).offset(x = 12.dp, y = 4.dp))
            }
        }
        Text(l.name, color = ink, fontSize = 17.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f).padding(start = 29.dp, end = 6.dp))
        if (group) {
            Box(Modifier.offset(x = 8.dp).size(44.dp, GroupHeight), contentAlignment = Alignment.Center) {
                Icon(if (l.collapsed) PcIcons.ChevronRight else PcIcons.ChevronDown, contentDescription = null, tint = ink, modifier = Modifier.size(16.dp))
            }
        } else if (mask) {
            Spacer(Modifier.width(36.dp))
        } else {
            Box(Modifier.offset(x = 8.dp).size(44.dp, 47.dp), contentAlignment = Alignment.Center) {
                Text(blendCode(vm, l.blend), color = if (l.locked && !l.current && !l.picked) LockedLetter else ink, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
            }
        }
        Box(Modifier.size(44.dp, 47.dp), contentAlignment = Alignment.Center) {
            CheckBox(l.visible && !l.soloedOut, if (l.current || l.picked) Color.White else Pc.CheckFill)
        }
        Spacer(Modifier.width(8.dp))
    }
}

/**
 * The chain between a mask's thumbnail and its layer's, at the corner where the two meet:
 * filled blue while they are linked (a transform of either carries the other), grey and
 * struck through while they are not. Tapping it links or unlinks them; in a closed group's
 * window it only shows the state.
 */
@Composable
private fun MaskLinkBadge(vm: CanvasViewModel, l: LayerInfo, interactive: Boolean, modifier: Modifier = Modifier) {
    val linked = l.maskLinked
    Box(
        modifier.size(40.dp).then(if (interactive) Modifier.clickable { vm.toggleMaskLinked(l) } else Modifier),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            Modifier.size(28.dp).clip(CircleShape)
                .background(if (linked) Pc.Accent else Color(0xFF3A3A3C))
                .border(1.dp, if (linked) Color.White.copy(alpha = 0.65f) else Color(0xFF8A8A8E), CircleShape),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                PcIcons.Link,
                contentDescription = if (linked) tr("Layer and mask linked") else tr("Layer and mask unlinked"),
                tint = if (linked) Color.White else Color(0xFFB8B8BC),
                modifier = Modifier.size(18.dp),
            )
            if (!linked) {
                Box(
                    Modifier.size(20.dp).drawBehind {
                        drawLine(
                            Color(0xFFFF6B61),
                            Offset(2.dp.toPx(), 18.dp.toPx()),
                            Offset(18.dp.toPx(), 2.dp.toPx()),
                            strokeWidth = 2.dp.toPx(),
                        )
                    },
                )
            }
        }
    }
}

/**
 * ProShop's layer row, as the mockup draws it: a separate rounded card, the eye at its
 * left, the thumbnail, the name with what the layer is under it (smart, fill, adjustment,
 * clipped, locked, its smart filters), the mask chain where a mask joins, and the chosen
 * card navy with a blue outline. Every touch does what the original row's does.
 */
@Composable
private fun ProLayerRow(
    vm: CanvasViewModel,
    l: LayerInfo,
    shape: Shape,
    name: @Composable (Color, Modifier) -> Unit,
    owner: Boolean,
    onTap: () -> Unit,
    onBlend: () -> Unit,
    indent: Dp,
    subtitle: String?,
    selected: Boolean,
    held: Boolean,
) {
    val mask = l.kind == LayerType.MASK
    val ink = Color.White
    val dim = Color(0xFF8FA0B8)
    Row(
        Modifier.fillMaxWidth().height(72.dp).clip(shape)
            .background(if (selected) Color(0xFF22314A) else if (l.picked) PickedRow else if (owner) Color(0xFF1E2A3D) else Pc.ProCard)
            .then(if (selected) Modifier.border(1.5.dp, Pc.ProAccent, shape) else Modifier)
            .labelled(l)
            .clickable(onClick = onTap)
            .padding(start = indent + GroupIndent * l.depth.toInt() + 4.dp, end = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (l.clipped) Icon(PcIcons.Clip, contentDescription = tr("Clipped"), tint = dim, modifier = Modifier.size(16.dp))
        // the eye: shown or hidden, tapped and held as the original box is
        Box(Modifier.size(38.dp, 56.dp).visibilityTouch(vm, l), contentAlignment = Alignment.Center) {
            val shown = l.visible && !l.soloedOut
            androidx.compose.foundation.Canvas(Modifier.size(22.dp, 16.dp)) {
                val c = if (shown) Color(0xFFC9D4E3) else Color(0xFF5A6B84)
                val eye = Path().apply {
                    moveTo(0f, size.height / 2f)
                    quadraticTo(size.width / 2f, -size.height * 0.35f, size.width, size.height / 2f)
                    quadraticTo(size.width / 2f, size.height * 1.35f, 0f, size.height / 2f)
                    close()
                }
                drawPath(eye, c, style = androidx.compose.ui.graphics.drawscope.Stroke(1.6.dp.toPx()))
                if (shown) drawCircle(c, 3.2.dp.toPx(), center)
                else drawLine(c, Offset(2.dp.toPx(), size.height - 1.dp.toPx()), Offset(size.width - 2.dp.toPx(), 1.dp.toPx()), 1.6.dp.toPx())
            }
        }
        // the thumbnail, card-sized
        Box(Modifier.size(58.dp, 46.dp).clip(RoundedCornerShape(8.dp))) {
            Box(Modifier.graphicsLayer { scaleX = 0.62f; scaleY = 0.75f; transformOrigin = androidx.compose.ui.graphics.TransformOrigin(0f, 0f) }) {
                Thumb(vm, l, RoundedCornerShape(8.dp), held)
            }
        }
        val kind = when {
            mask -> tr("Mask")
            l.smart -> tr("Smart Layer")
            l.fill -> tr("Fill Layer")
            l.filter != null -> tr("Adjustment Layer")
            l.text -> tr("Text")
            l.clipped -> tr("Clipping Mask")
            else -> subtitle
        }
        val under = listOfNotNull(
            kind,
            if (l.locked) tr("Locked") else null,
            if (l.smartFilters.isNotEmpty()) "fx" else null,
        ).joinToString(" · ")
        Column(Modifier.weight(1f).padding(start = 12.dp)) {
            LockedName(l, ink, name, Modifier)
            if (under.isNotEmpty()) {
                Text(under, color = dim, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(start = 29.dp, top = 2.dp))
            }
        }
        if (mask) MaskLinkBadge(vm, l, interactive = true)
        if (!mask) {
            Box(Modifier.size(36.dp, 56.dp).clickable(onClick = onBlend), contentAlignment = Alignment.Center) {
                Text(blendCode(vm, l.blend), color = if (l.locked && !selected) LockedLetter else dim, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
            }
        }
    }
}

@Composable
private fun LayerRow(
    vm: CanvasViewModel,
    l: LayerInfo,
    shape: Shape,
    name: @Composable (Color, Modifier) -> Unit,
    owner: Boolean,
    onTap: () -> Unit,
    onBlend: () -> Unit,
    indent: Dp = 0.dp,
    subtitle: String? = null,
    onCube: (() -> Unit)? = null,
    cubeLit: Boolean = false,
    selected: Boolean = l.current,
    held: Boolean = false,
) {
    val mask = l.kind == LayerType.MASK
    val masked = vm.hasMask(l)
    if (Pc.proShop) {
        ProLayerRow(vm, l, shape, name, owner, onTap, onBlend, indent, subtitle, selected, held)
        return
    }
    Row(
        Modifier.fillMaxWidth().height(if (mask || masked) MaskedRowHeight else RowHeight).clip(shape)
            // the layer a selected mask belongs to shows a darker blue
            .background(if (selected) Pc.RowSelected else if (l.picked) PickedRow else if (owner) MaskOwnerRow else Pc.LayerRow)
            .labelled(l)
            .clickable(onClick = onTap)
            .padding(start = indent + (if (l.clipped) 18.dp else 0.dp) + GroupIndent * l.depth.toInt()),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        val ink = if (selected || l.picked) Color.White else Pc.PanelTitle
        if (l.clipped) Icon(PcIcons.Clip, contentDescription = tr("Clipped"), tint = ink, modifier = Modifier.size(16.dp))
        // a mask's thumbnail and its layer's join into one, rounded only at the outer corners
        val corner = 4.dp
        val thumbShape = when {
            mask -> RoundedCornerShape(topStart = corner, topEnd = corner)
            masked -> RoundedCornerShape(bottomStart = corner, bottomEnd = corner)
            else -> RoundedCornerShape(corner)
        }
        val shift = when {
            mask -> 2.dp
            masked -> (-2).dp
            else -> 0.dp
        }
        Box(Modifier.padding(start = 4.dp).offset(y = shift)) {
            Thumb(vm, l, thumbShape, held)
            // the chain where the mask's thumbnail meets its layer's below it: tap to link or
            // unlink them, as in Photoshop
            if (mask) MaskLinkBadge(vm, l, interactive = true, modifier = Modifier.align(Alignment.BottomEnd).offset(x = 12.dp, y = 4.dp))
        }
        // what the layer is, under its name (which stays in the middle): the reference layer, one
        // drawing assist is on for, a private one, a model's layer shared by its texture set's meshes
        val tag = when {
            l.reference && l.assisted -> tr("Assisted Reference")
            l.reference && subtitle != null -> tr("Shared Reference")
            l.reference -> tr("Reference layer")
            subtitle != null -> subtitle
            l.assisted -> tr("Assisted")
            l.private -> tr("Private")
            else -> null
        }
        Box(Modifier.weight(1f).fillMaxHeight(), contentAlignment = Alignment.CenterStart) {
            LockedName(l, ink, name, Modifier)
            if (tag != null) {
                Text(tag, color = ink, fontSize = 13.sp, maxLines = 1, modifier = Modifier.offset(y = 17.5.dp).padding(start = 29.dp))
            }
        }
        // a model's layer: the button that shows its channels, blue while one of them is painted;
        // laid out narrower than it is touched (36 from the blend letter, as before), so the name
        // keeps its room up to the icon
        if (onCube != null) {
            Spacer(Modifier.width(10.dp))
            Box(Modifier.width(12.dp).height(47.dp), contentAlignment = Alignment.Center) {
                Box(Modifier.requiredSize(44.dp, 47.dp).clickable(onClick = onCube), contentAlignment = Alignment.Center) {
                    Icon(PcIcons.Tab3D, contentDescription = tr("Channels"), tint = if (cubeLit) Pc.Accent else ink, modifier = Modifier.requiredSize(48.dp))
                }
            }
        }
        // the blend and visibility buttons overlap by 8, as measured; a mask has no blend
        if (mask) {
            Spacer(Modifier.width(36.dp))
        } else {
            Box(Modifier.offset(x = 8.dp).size(44.dp, 47.dp).clickable(onClick = onBlend), contentAlignment = Alignment.Center) {
                // a locked layer's mode is greyed
                val letter = if (l.locked && !l.current && !l.picked) LockedLetter else ink
                Text(blendCode(vm, l.blend), color = letter, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
            }
        }
        Box(Modifier.size(44.dp, 47.dp).visibilityTouch(vm, l), contentAlignment = Alignment.Center) {
            CheckBox(l.visible && !l.soloedOut, if (selected || l.picked) Color.White else Pc.CheckFill)
        }
        Spacer(Modifier.width(8.dp))
    }
}

private val TrayFill get() = if (Pc.proShop && !Pc.light) Color(0xFF1E2938) else Color(0xFF303032)
private val TileFill get() = if (Pc.proShop && !Pc.light) Color(0xFF232E41) else Color(0xFF3B3B3D)
/**
 * A model's layer's channels under its row: Color, Roughness and Metallic, each its picture of
 * the layer; the one painted on (of the current layer) blue. A tap paints on it.
 */
@Composable
@OptIn(ExperimentalFoundationApi::class)
private fun ChannelTray(vm: CanvasViewModel, l: LayerInfo) {
    Row(Modifier.fillMaxWidth().height(159.dp).background(TrayFill).padding(4.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        listOf(tr("Color"), tr("Roughness"), tr("Metallic")).forEachIndexed { c, label ->
            val chosen = l.current && vm.channelTileChosen && vm.modelChannel == c
            // held, a picture replaces what the channel holds
            val replace = androidx.activity.compose.rememberLauncherForActivityResult(
                androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia(),
            ) { uri -> uri?.let { vm.replaceMaterialMap(l, c, it) } }
            Column(
                Modifier.weight(1f).fillMaxHeight().clip(RoundedCornerShape(6.dp)).background(if (chosen) Pc.Accent else TileFill)
                    .combinedClickable(
                        onLongClick = {
                            val images = androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia.ImageOnly
                            replace.launch(androidx.activity.result.PickVisualMediaRequest(images))
                        },
                    ) {
                        if (!l.current) vm.selectLayer(l.id)
                        vm.chooseChannelTile(c)
                    }
                    .padding(6.dp),
            ) {
                Box(Modifier.fillMaxWidth().height(102.dp).clip(RoundedCornerShape(3.dp)).background(Pc.ThumbBackground)) {
                    vm.channelThumbnails[c to l.id]?.let { Image(it, contentDescription = null, contentScale = ContentScale.Fit, modifier = Modifier.fillMaxSize()) }
                }
                Text(label, color = if (chosen) Color.White else Pc.PanelTitle, fontSize = 15.sp, maxLines = 1, modifier = Modifier.padding(start = 2.dp, top = 9.dp))
            }
        }
    }
}

/** A layer's visibility box: filled with a check when shown, an outline when hidden. */
@Composable
private fun CheckBox(checked: Boolean, fill: Color) {
    val shape = RoundedCornerShape(5.dp)
    val tick = androidx.compose.ui.graphics.vector.rememberVectorPainter(PcIcons.Tick)
    Box(
        Modifier.size(18.dp)
            .graphicsLayer { compositingStrategy = androidx.compose.ui.graphics.CompositingStrategy.Offscreen }
            .clip(shape)
            .then(if (checked) Modifier.background(fill) else Modifier.border(1.5.dp, fill, shape))
            .drawWithContent {
                drawContent()
                if (!checked) return@drawWithContent
                // the tick is cut out of the box: the row shows through it
                val side = 14.dp.toPx()
                val inset = (size.width - side) / 2f
                val cut = androidx.compose.ui.graphics.Paint().apply { blendMode = androidx.compose.ui.graphics.BlendMode.DstOut }
                drawContext.canvas.saveLayer(Rect(Offset.Zero, size), cut)
                translate(inset, inset) { with(tick) { draw(Size(side, side)) } }
                drawContext.canvas.restore()
            },
    )
}

@Composable
private fun Thumb(vm: CanvasViewModel, l: LayerInfo, shape: Shape, held: Boolean = false) {
    Box(
        Modifier.size(width = 93.dp, height = 61.dp).clip(shape)
            // held over by a dragged row long enough to take it
            .then(if (held) Modifier.border(2.dp, HeldOutline, shape) else Modifier)
            // a mask's thumbnail sits on white
            .then(
                when {
                    l.alphaLock -> Modifier.drawBehind { checker() }
                    l.kind == LayerType.MASK -> Modifier.background(Color.White)
                    else -> Modifier.background(Pc.ThumbBackground)
                },
            ),
        contentAlignment = Alignment.Center,
    ) {
        // the thumbnail is what is drawn, fitted; small drawings show their pixels; a text layer's
        // is its glyph
        if (l.text) {
            Icon(PcIcons.TextLayer, contentDescription = null, tint = Pc.TextLayerGlyph, modifier = Modifier.fillMaxSize())
        } else {
            vm.thumbnails[l.id]?.let {
                Image(it, contentDescription = null, contentScale = ContentScale.Fit, filterQuality = FilterQuality.None, modifier = Modifier.fillMaxSize())
            }
        }
        // a plugin's layer: its kind's badge in its corner, as its manifest draws it
        l.pluginBadge?.let { ThumbnailBadge(it) }
        // a smart layer: a folded page in its corner, as Photoshop marks one
        if (l.smart) {
            Box(
                Modifier.align(Alignment.BottomEnd).padding(ThumbBadgeInset)
                    .size(ThumbBadgeWidth, ThumbBadgeHeight)
                    .background(ThumbBadgeBehind, RoundedCornerShape(4.dp))
                    .drawBehind {
                        val stroke = androidx.compose.ui.graphics.drawscope.Stroke(1.5.dp.toPx())
                        val page = Path().apply {
                            moveTo(size.width * 0.34f, size.height * 0.16f)
                            lineTo(size.width * 0.56f, size.height * 0.16f)
                            lineTo(size.width * 0.68f, size.height * 0.34f)
                            lineTo(size.width * 0.68f, size.height * 0.84f)
                            lineTo(size.width * 0.34f, size.height * 0.84f)
                            close()
                        }
                        drawPath(page, Color.White, style = stroke)
                        drawLine(
                            Color.White,
                            Offset(size.width * 0.56f, size.height * 0.16f),
                            Offset(size.width * 0.56f, size.height * 0.34f),
                            strokeWidth = 1.5.dp.toPx(),
                        )
                        drawLine(
                            Color.White,
                            Offset(size.width * 0.56f, size.height * 0.34f),
                            Offset(size.width * 0.68f, size.height * 0.34f),
                            strokeWidth = 1.5.dp.toPx(),
                        )
                    },
            )
        }
    }
}

/** The transparency checkerboard behind thumbnails. */
private fun androidx.compose.ui.graphics.drawscope.DrawScope.checker() {
    val cell = 6.dp.toPx()
    drawRect(Color(0xFFFFFFFF))
    var y = 0
    while (y * cell < size.height) {
        var x = 0
        while (x * cell < size.width) {
            if ((x + y) % 2 == 1) drawRect(Color(0xFFD6D6D6), Offset(x * cell, y * cell), Size(cell, cell))
            x++
        }
        y++
    }
}

/**
 * The letters on a layer's row for its mode: a two-word name's initials (the second small), a
 * one-word name's first letter, or its first two where one letter is already taken.
 */
private fun blendCode(vm: CanvasViewModel, blend: UInt): String {
    val name = vm.blendModeList.firstOrNull { it.id == blend }?.name ?: return "N"
    if (name in TWO_LETTER_BLENDS) return name.take(2)
    val words = name.split(' ')
    return if (words.size == 1) name.take(1) else words[0].take(1) + words[1].take(1).lowercase()
}

private val TWO_LETTER_BLENDS = setOf("Darken", "Shade", "Lighten", "Subtract", "Divide", "Saturation")

@Composable
private fun BlendEditor(vm: CanvasViewModel, l: LayerInfo, open: Boolean) {
    var opacity by remember(l.id) { mutableFloatStateOf(l.opacity) }
    // the header's opacity slider, undo/redo and the two-finger drag all write the same
    // layer opacity: follow it when it changes elsewhere (our own drag writes the same
    // value back through the refresh, so this is a no-op then)
    LaunchedEffect(l.opacity) { if (opacity != l.opacity) opacity = l.opacity }
    Column(Modifier.fillMaxWidth().padding(top = 22.dp, bottom = 15.dp)) {
        Row(Modifier.padding(horizontal = 13.dp).fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text(tr("Opacity"), color = Pc.PanelTitle, fontSize = 17.sp, modifier = Modifier.weight(1f))
            Text(if (opacity >= 0.995f) tr("Max") else "${(opacity * 100).roundToInt()}%", color = Pc.PanelTitle, fontSize = 17.sp)
        }
        OpacitySlider(
            opacity,
            onChange = {
                opacity = it
                vm.setLayerOpacity(l, it, done = false)
            },
            onDone = { vm.setLayerOpacity(l, opacity, done = true) },
        )
        // a picker: the rows slide under a band fixed in the middle, the row there the layer's mode
        // as it moves (one undo step a movement); let go, the list slows straight onto a row; a
        // tap on another row makes it the mode at once and scrolls it to the band, untouchable
        val modes = vm.blendModeList
        val owner = vm.session
        var shownMode by remember(owner, l.id) { mutableStateOf(l.blend) }
        var tapping by remember(owner, l.id) { mutableStateOf(false) }
        val list = rememberLazyListState(modes.indexOfFirst { it.id == l.blend }.coerceAtLeast(0))
        val scope = rememberCoroutineScope()
        val density = LocalDensity.current.density
        val (rowPx, before, after) = with(LocalDensity.current) {
            val height = BlendRow.roundToPx()
            val padding = BlendListHeight.roundToPx() - height
            // Divide the padding in pixels so the last row can center at every density.
            Triple(height, (padding / 2).toDp(), (padding - padding / 2).toDp())
        }
        val bandTop = with(LocalDensity.current) { before.roundToPx() }
        val position by remember(list, rowPx) {
            derivedStateOf { list.firstVisibleItemIndex * rowPx + list.firstVisibleItemScrollOffset }
        }
        val centered by remember(rowPx) { derivedStateOf { (position + rowPx / 2) / rowPx } }
        val fling = remember(rowPx, density, modes.size) { BlendFling(rowPx, density, modes.size) { position } }

        fun preview(index: Int) {
            val mode = modes.getOrNull(index) ?: return
            if (tapping || mode.id == shownMode) return
            shownMode = mode.id
            vm.previewBlend(owner, l.id, mode.id)
        }

        LaunchedEffect(open, owner, list, modes, rowPx) {
            if (!open) return@LaunchedEffect
            // the mode under the band as the list moves, by finger or by itself
            launch { snapshotFlow { centered }.collect { preview(it) } }
            snapshotFlow { if (list.isScrollInProgress) null else position }.collect { idlePosition ->
                if (idlePosition == null) return@collect
                // Give a fling starting as the drag ends a frame to take over the list.
                withFrameNanos { }
                if (list.isScrollInProgress || position != idlePosition || tapping) return@collect
                if (position % rowPx != 0) {
                    // stopped between rows (a touch caught it moving): onto the nearest
                    val coast = blendCoast(position / density, 0f, rowPx / density, modes.size.toUInt())
                    coroutineScope { launch { list.scroll { followBlend(rowPx, density, { position }) { blendCoastAt(coast, it) } } } }
                } else {
                    preview(centered)
                    vm.finishBlend(owner)
                }
            }
        }
        DisposableEffect(open, owner, l.id) {
            onDispose { if (open) vm.finishBlend(owner) }
        }
        LaunchedEffect(open, l.blend, rowPx) {
            if (!open || l.blend == shownMode) return@LaunchedEffect
            // Undo and redo can change the mode while the picker is open.
            shownMode = l.blend
            val index = modes.indexOfFirst { it.id == l.blend }
            if (index >= 0) list.scrollToItem(index)
        }

        val highlight = Pc.RowSelected
        Box(
            Modifier.padding(top = 11.dp).fillMaxWidth().height(BlendListHeight)
                .clip(RoundedCornerShape(12.dp)).background(Pc.LayerRow)
                .drawBehind { drawRect(highlight, Offset(0f, bandTop.toFloat()), Size(size.width, rowPx.toFloat())) },
        ) {
            LazyColumn(
                Modifier.dragScroll(list).fillMaxSize(),
                state = list,
                contentPadding = PaddingValues(top = before, bottom = after),
                flingBehavior = fling,
                userScrollEnabled = !tapping,
                overscrollEffect = rememberScrollEdges(),
            ) {
                itemsIndexed(modes) { i, m ->
                    Box(
                        Modifier.fillMaxWidth().height(BlendRow)
                            .clickable(enabled = !tapping) {
                                val from = position / density
                                val to = blendTap(i.toUInt(), from, rowPx / density, modes.size.toUInt()) ?: return@clickable
                                shownMode = m.id
                                vm.setBlend(l, m.id)
                                tapping = true
                                scope.launch {
                                    try {
                                        list.scroll(MutatePriority.PreventUserInput) {
                                            followBlend(rowPx, density, { position }) { blendTapAt(from, to, it) }
                                        }
                                    } finally {
                                        tapping = false
                                    }
                                }
                            },
                    ) {
                        // grey outside the band and white inside it: a name half under it is half and half
                        BlendLabel(
                            m.name, m.label, Pc.PanelTitle, BlendGlyphInk,
                            Modifier.drawWithContent {
                                val (top, bottom) = blendBandInRow(position, i, rowPx)
                                clipRect(top = top, bottom = bottom, clipOp = ClipOp.Difference) { this@drawWithContent.drawContent() }
                            },
                        )
                        BlendLabel(
                            m.name, m.label, Color.White, Color.White,
                            // (read out once, from the grey copy)
                            Modifier.clearAndSetSemantics { }.drawWithContent {
                                val (top, bottom) = blendBandInRow(position, i, rowPx)
                                clipRect(top = top, bottom = bottom) { this@drawWithContent.drawContent() }
                            },
                        )
                    }
                }
            }
        }
    }
}

/** A blend mode's name and glyph, in [ink] and [glyphInk]. */
@Composable
private fun BlendLabel(name: String, label: String, ink: Color, glyphInk: Color, modifier: Modifier = Modifier) {
    Row(modifier.fillMaxSize().padding(start = 12.dp, end = 18.5.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(label, color = ink, fontSize = 17.sp, maxLines = 1, modifier = Modifier.weight(1f))
        PcIcons.BlendGlyphs[name]?.let { Icon(it, contentDescription = null, tint = glyphInk, modifier = Modifier.size(26.dp)) }
    }
}

/** The layer's blend list: nine rows of [BlendRow] showing; its glyphs a darker grey than its names. */
private val BlendRow = 38.8.dp
private val BlendListHeight = 349.dp
private val BlendGlyphInk get() = if (Pc.proShop && !Pc.light) Color(0xFF5A6B84) else Color(0xFF808080)
/** A thin blue slider with a white knob, set by dragging anywhere along it. */
@Composable
internal fun OpacitySlider(value: Float, onChange: (Float) -> Unit, onDone: () -> Unit) {
    val change by rememberUpdatedState(onChange)
    val done by rememberUpdatedState(onDone)
    var typing by remember { mutableStateOf(false) }
    Row(Modifier.padding(horizontal = 8.dp, vertical = 2.dp).fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        StepButton("−", { change((value - 0.01f).coerceIn(0f, 1f)); done() }, size = 26.dp)
        Box(
        Modifier.weight(1f).height(16.dp).padding(horizontal = 4.dp)
            .pointerInput(Unit) {
                awaitEachGesture {
                    val down = awaitFirstDown()
                    down.consume()
                    change((down.position.x / size.width).coerceIn(0f, 1f))
                    while (true) {
                        val c = awaitPointerEvent().changes.firstOrNull { it.id == down.id } ?: break
                        if (!c.pressed) break
                        change((c.position.x / size.width).coerceIn(0f, 1f))
                        c.consume()
                    }
                    done()
                }
            }
            .drawBehind {
                val y = size.height / 2f
                val h = 3.dp.toPx()
                drawRoundRect(Pc.SliderRest, Offset(0f, y - h / 2f), Size(size.width, h), CornerRadius(h / 2f))
                drawRoundRect(Pc.Accent, Offset(0f, y - h / 2f), Size(size.width * value, h), CornerRadius(h / 2f))
                val knob = Size(26.dp.toPx(), 15.dp.toPx())
                val x = (size.width * value).coerceIn(knob.width / 2f, size.width - knob.width / 2f)
                drawRoundRect(Color.White, Offset(x - knob.width / 2f, y - knob.height / 2f), knob, CornerRadius(knob.height / 2f))
            },
        )
        StepButton("+", { change((value + 0.01f).coerceIn(0f, 1f)); done() }, size = 26.dp)
        Text(
            "${(value * 100).roundToInt()}%", color = Pc.PanelTitle, fontSize = 15.sp, maxLines = 1,
            modifier = Modifier.clickable { typing = true }.padding(horizontal = 6.dp, vertical = 4.dp),
        )
    }
    if (typing) {
        NumberInputDialog(tr("Opacity"), (value * 100f).toDouble(), 0.0, 100.0, unit = "%",
            onConfirm = { change((it / 100.0).toFloat()); done() }, onDismiss = { typing = false })
    }
}
/**
 * The current layer's options, left of the panel and centred on its row. What doesn't apply to
 * it is left out; lock, duplicate and delete are on the row's swipe.
 */
@Composable
private fun LayerOptions(open: Boolean, vm: CanvasViewModel, l: LayerInfo, rowY: Float, onRename: () -> Unit, onDone: () -> Unit) {
    val density = LocalDensity.current
    val place = remember(rowY, density) {
        with(density) { OptionsPlace((-183).dp.roundToPx(), rowY, OptionsTop.roundToPx(), OptionsShadowRoom.roundToPx()) }
    }
    val top = with(density) { OptionsTop.roundToPx() }
    MenuPresence(open, androidx.compose.ui.graphics.TransformOrigin(1f, 0.5f)) { look ->
        PcPopup(textScale = MATCHED_POPUP_TEXT, popupPositionProvider = place, onDismissRequest = onDone, properties = PopupProperties(focusable = true)) {
            val rows = vm.layerOptions(l)
            // a plugin's actions for the layer, after the app's own
            val actions = remember { vm.plugins.actionsIn(io.github.artcraftandroid.procraft.core.PluginPlace.LAYER) }
            // the core's rows: each closes the menu, a switch's too (it shows ticked next time)
            val lines = rows.map { r ->
                val act: () -> Unit = when (r.option) {
                    LayerOption.RENAME -> onRename
                    LayerOption.UNGROUP -> { { vm.ungroup(l) } }
                    LayerOption.FLATTEN -> { { vm.flattenGroup(l) } }
                    LayerOption.SELECT -> { { vm.selectLayerContents(l) } }
                    LayerOption.COPY -> { { vm.copyLayerContents(l) } }
                    LayerOption.FILL -> { { vm.fillLayer(l) } }
                    LayerOption.CLEAR -> { { vm.clear(l) } }
                    LayerOption.ALPHA_LOCK -> { { vm.toggleAlphaLock(l) } }
                    LayerOption.MASK -> { { vm.addMask(l) } }
                    LayerOption.CLIPPING_MASK -> { { vm.toggleClipped(l) } }
                    LayerOption.DRAWING_ASSIST -> { { vm.setGuideAssisted(!l.assisted) } }
                    LayerOption.INVERT -> { { vm.invertLayer(l) } }
                    LayerOption.REFERENCE -> { { vm.toggleReference(l) } }
                    LayerOption.EDIT_TEXT -> { { vm.editText(l) } }
                    LayerOption.FILTER_SETTINGS -> { { vm.startFilterLayerSettings(l) } }
                    LayerOption.LAYER_EFFECTS -> { { vm.openLayerEffects(l) } }
                    LayerOption.ADD_FILTER_LAYER -> { { vm.openFilterLayerList(l) } }
                    LayerOption.RASTERIZE -> { { vm.rasterize(l) } }
                    LayerOption.CONVERT_TO_SMART -> { { vm.convertToSmart(l) } }
                    LayerOption.CONVERT_TO_VECTOR -> { { vm.convertToVector(l) } }
                    LayerOption.RECOLOUR -> { { vm.restyleStrokes(l, colour = true) } }
                    LayerOption.APPLY_BRUSH -> { { vm.restyleStrokes(l, colour = false) } }
                    LayerOption.MERGE_DOWN -> { { vm.mergeDown(l) } }
                    LayerOption.COMBINE_DOWN -> { { vm.combineDown(l) } }
                    LayerOption.MERGE_MASK -> { { vm.mergeMask(l) } }
                    LayerOption.IMAGE_LOCK -> { { vm.toggleImageLock(l) } }
                    LayerOption.POSITION_LOCK -> { { vm.togglePositionLock(l) } }
                    LayerOption.LOCK_ALL -> { { vm.toggleLocked(l) } }
                    LayerOption.COPY_LAYER_STYLE -> { { vm.copyLayerStyle(l) } }
                    LayerOption.PASTE_LAYER_STYLE -> { { vm.pasteLayerStyle(l) } }
                    LayerOption.CLEAR_LAYER_STYLE -> { { vm.clearLayerStyle(l) } }
                    LayerOption.VECTOR_MASK -> { { vm.addVectorMask(l) } }
                    LayerOption.REMOVE_VECTOR_MASK -> { { vm.removeVectorMask(l) } }
                    LayerOption.INVERT_VECTOR_MASK -> { { vm.invertVectorMask(l) } }
                    LayerOption.FILL_SETTINGS -> { { vm.openFillSettings(l) } }
                }
                OptionLine(r.label, checked = r.switchOn, enabled = r.enabled) { act(); onDone() }
            } + actions.map { action -> OptionLine(action.label) { onDone(); vm.runPluginAction(action.key) } }
            LayerOptionsCard(look, lines, top, onDone)
        }
    }
}

/** A row of the options as shown: its words, a tick when it is on ([checked]), whether it may be chosen, what it does. */
internal class OptionLine(val label: String, val checked: Boolean? = null, val enabled: Boolean = true, val act: () -> Unit)

/**
 * The options' card as their popup holds it ([look]: its growing in): [lines] in a frosted column, frosted over the
 * canvas as the library's menus are; empty (a locked group's or mask's), as measured, a pill 64 tall with the frost
 * alone, untinted. The room round it is for its shadow: a tap there closes it ([onDone]), as one further out does.
 * Laid out in a window with less room than they need (a phone on its side: a plain layer's thirteen ran past its
 * foot, all after Mask out of reach), the card stands from their highest place ([top], the window's pixels) down to
 * its shadow's room above the foot ([optionsMost]) and the rows scroll in it ([scroll]).
 */
@Composable
internal fun LayerOptionsCard(look: Modifier, lines: List<OptionLine>, top: Int, onDone: () -> Unit, scroll: Modifier = Modifier.kineticVerticalScroll(androidx.compose.foundation.rememberScrollState())) {
    val density = LocalDensity.current
    val tint = if (lines.isEmpty()) Color.Transparent else Pc.GlassMenu
    val room = with(density) { OptionsShadowRoom.roundToPx() }
    // (as tall as the window at most, as a popup is laid out)
    androidx.compose.foundation.layout.BoxWithConstraints(
        look.pointerInput(Unit) {
            detectTapGestures { p ->
                if (p.x < room || p.y < room || p.x > size.width - room || p.y > size.height - room) onDone()
            }
        },
    ) {
        val most = if (constraints.hasBoundedHeight) with(density) { optionsMost(constraints.maxHeight, top, room, 64.dp.roundToPx()).toDp() } else Dp.Unspecified
        Box(Modifier.padding(OptionsShadowRoom).drawBehind { optionsShadow() }) {
            Column(Modifier.width(194.dp).heightIn(min = 64.dp, max = most).clip(RoundedCornerShape(24.dp)).then(rememberFrost(24.dp)).background(tint).then(scroll).padding(vertical = 7.dp)) {
                for (line in lines) Option(line.label, checked = line.checked, enabled = line.enabled, onClick = line.act)
            }
        }
    }
}

/**
 * The most the options' card may stand in a window [window] pixels tall: from their highest place ([top]) down to its
 * shadow's [room] above the foot, so that placed as high as they go ([OptionsPlace]) the card and its shadow are in
 * the window; never less than [least] (an empty card's pill).
 */
internal fun optionsMost(window: Int, top: Int, room: Int, least: Int): Int = maxOf(window - top - room, least)

/** Room round the options for their shadow, which has faded out by then. */
internal val OptionsShadowRoom = 52.dp

/**
 * The options' shadow round this (their size), as measured: black at 14%, blurred by 15 (its
 * sigma) and 6 lower. None of it under them: they show the frost alone when empty.
 */
private fun DrawScope.optionsShadow() {
    val outline = Path().apply {
        addRoundRect(RoundRect(0f, 0f, size.width, size.height, CornerRadius(24.dp.toPx())))
    }
    val shadow = Path().apply {
        addRoundRect(RoundRect(0f, 6.dp.toPx(), size.width, size.height + 6.dp.toPx(), CornerRadius(24.dp.toPx())))
    }
    // the blur's radius for that sigma, as the platform's blur takes it
    val radius = (15.dp.toPx() - 0.5f) / 0.57735f
    drawIntoCanvas { canvas ->
        val paint = androidx.compose.ui.graphics.Paint().apply {
            color = Color.Black.copy(alpha = 0.14f)
            asFrameworkPaint().maskFilter = BlurMaskFilter(radius, BlurMaskFilter.Blur.NORMAL)
        }
        canvas.save()
        canvas.clipPath(outline, ClipOp.Difference)
        canvas.drawPath(shadow, paint)
        canvas.restore()
    }
}

/**
 * Puts the options left of the panel, centred on the row tapped and kept below the top bar; the
 * popup is [room] bigger all round for their shadow.
 */
private class OptionsPlace(private val left: Int, private val rowY: Float, private val top: Int, private val room: Int) : PopupPositionProvider {
    override fun calculatePosition(anchorBounds: IntRect, windowSize: IntSize, layoutDirection: LayoutDirection, popupContentSize: IntSize): IntOffset {
        val bottom = (windowSize.height - popupContentSize.height + room).coerceAtLeast(top - room)
        val y = (rowY - popupContentSize.height / 2f).roundToInt().coerceIn(top - room, bottom)
        return IntOffset(anchorBounds.left + left - room, y)
    }
}

@Composable
private fun Option(label: String, checked: Boolean? = null, enabled: Boolean = true, destructive: Boolean = false, onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().height(38.dp).clickable(enabled = enabled, onClick = onClick).padding(start = 19.dp, end = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        val color = when {
            !enabled -> Pc.MenuDisabled
            destructive -> Color(0xFFFF453A)
            else -> Pc.MenuInk
        }
        Text(
            label, color = color, maxLines = 1, overflow = TextOverflow.Ellipsis,
            autoSize = TextAutoSize.StepBased(minFontSize = 12.sp, maxFontSize = 17.sp),
            modifier = Modifier.weight(1f),
        )
        if (checked == true) Icon(PcIcons.Tick, contentDescription = null, tint = color, modifier = Modifier.size(18.dp))
    }
}
/** A model's texture set's name, heading its meshes: 41 tall, 16 under the set before it. */
@Composable
private fun SetHeader(name: String, first: Boolean) {
    Column {
        if (!first) Spacer(Modifier.height(16.dp))
        Box(Modifier.fillMaxWidth().height(41.dp), contentAlignment = Alignment.TopStart) {
            Text(name, color = Pc.PanelTitle, fontSize = 14.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, modifier = Modifier.padding(start = 16.dp, top = 12.dp))
        }
    }
}

/** A model's mesh opened in the layers panel: its row darkened blue. */
private val SubmeshOpen = Color(0xFF25344A)
private val SubmeshTile get() = if (Pc.proShop && !Pc.light) Color(0xFF263248) else Color(0xFF434246)
/**
 * One of a model's meshes: its picture, its name, the arrow that opens it (its texture set's
 * layers under it) and its box (shown or hidden). A tap anywhere but the box opens or closes it.
 */
@Composable
private fun SubmeshRow(vm: CanvasViewModel, index: Int, name: String, open: Boolean, shape: Shape) {
    val hidden = vm.submeshesHidden.getOrNull(index) == true
    val locked = vm.submeshesLocked.getOrNull(index) == true
    val picked = index in vm.activeSubmeshes
    // slid left it shows Lock (or Unlock); a little right, it joins the meshes picked
    LockSlideRow(index, if (locked) tr("Unlock") else tr("Lock"), onLock = { vm.toggleSubmeshLocked(index) }, onPickMore = { vm.pickMoreSubmeshes(index) }) { slide ->
        Row(
            slide
                .fillMaxWidth().height(RowHeight).clip(shape).background(if (open || picked) SubmeshOpen else Pc.LayerRow)
                .clickable { vm.openSubmesh(index) },
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(Modifier.padding(start = 4.dp).size(93.dp, 61.dp).clip(RoundedCornerShape(4.dp)).background(SubmeshTile), contentAlignment = Alignment.Center) {
                vm.submeshThumbnails[index]?.let { Image(it, contentDescription = null, contentScale = ContentScale.Fit, modifier = Modifier.fillMaxSize().padding(4.dp)) }
            }
            Text(name, color = Pc.PanelTitle, fontSize = 17.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f).padding(start = 29.dp, end = 6.dp))
            if (locked) Icon(PcIcons.PageLocked, contentDescription = tr("Locked"), tint = Pc.PanelTitle, modifier = Modifier.size(16.dp))
            Box(Modifier.offset(x = 8.dp).size(44.dp, 51.dp).clickable { vm.openSubmesh(index) }, contentAlignment = Alignment.Center) {
                Icon(if (open) PcIcons.ChevronDown else PcIcons.ChevronRight, contentDescription = if (open) tr("Close") else tr("Open"), tint = Pc.PanelTitle, modifier = Modifier.size(16.dp))
            }
            Box(Modifier.size(44.dp, 47.dp).clickable { vm.toggleSubmeshHidden(index) }, contentAlignment = Alignment.Center) {
                CheckBox(!hidden, Pc.CheckFill)
            }
            Spacer(Modifier.width(8.dp))
        }
    }
}

/**
 * A row ([key]) that slides left to show one button, [lockLabel] ([onLock], closing it again), or a little right
 * to be picked with the others ([onPickMore]), springing back; let go past half the button it stays open. [row] is
 * the row itself, [Modifier] first: its slide and its drag, told from the list's scroll as the brushes' are
 * ([detectRowSwipe]).
 */
@Composable
internal fun LockSlideRow(key: Any, lockLabel: String, onLock: () -> Unit, onPickMore: () -> Unit, row: @Composable (Modifier) -> Unit) {
    val reach = with(LocalDensity.current) { (SwipeButton + 6.dp).toPx() }
    val pickReach = with(LocalDensity.current) { PickReach.toPx() }
    val offset = remember { Animatable(0f) }
    val scope = rememberCoroutineScope()
    var opened by remember { mutableStateOf(false) }
    Box(Modifier.clipToBounds()) {
        if (offset.value < 0f) {
            Row(Modifier.matchParentSize(), horizontalArrangement = Arrangement.End) {
                SwipeAction(lockLabel, SwipeFill, SwipeInk) {
                    onLock()
                    opened = false
                    scope.launch { offset.animateTo(0f, Motion.swipeSettle()) }
                }
            }
        }
        row(
            Modifier.offset { IntOffset(offset.value.roundToInt(), 0) }
                .pointerInput(key, opened, reach) {
                    detectRowSwipe(
                        onHorizontalDrag = { change, amount ->
                            change.consume()
                            scope.launch { offset.snapTo((offset.value + amount).coerceIn(-reach, if (opened) 0f else pickReach)) }
                        },
                        onDragEnd = {
                            if (offset.value > pickReach / 2f) {
                                onPickMore()
                                opened = false
                            } else {
                                opened = offset.value < -reach / 2f
                            }
                            scope.launch { offset.animateTo(if (opened) -reach else 0f, Motion.swipeSettle()) }
                        },
                        onDragCancel = { scope.launch { offset.animateTo(if (opened) -reach else 0f, Motion.swipeSettle()) } },
                    )
                },
        )
    }
}

@Composable
private fun BackgroundRow(vm: CanvasViewModel) {
    val bg = vm.background
    Row(
        Modifier.fillMaxWidth().height(50.dp).clip(RoundedCornerShape(17.dp)).background(Pc.BackgroundRow),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(Modifier.weight(1f).fillMaxHeight().clickable { vm.pickBackground() }, verticalAlignment = Alignment.CenterVertically) {
            // hidden, the swatch shows no colour: a faint white over the row
            val swatch = if (bg.visible) Color(bg.r, bg.g, bg.b) else Color.White.copy(alpha = 0.06f)
            Box(Modifier.padding(start = 4.dp).size(92.dp, 42.dp).clip(RoundedCornerShape(14.dp)).background(swatch))
            Text(tr("Background color"), color = Pc.PanelTitle, fontSize = 17.sp, maxLines = 1, modifier = Modifier.weight(1f).padding(start = 14.dp))
        }
        Box(Modifier.size(44.dp, 41.dp).clickable { vm.toggleBackground() }, contentAlignment = Alignment.Center) {
            CheckBox(bg.visible, Pc.CheckFill)
        }
        Spacer(Modifier.width(8.dp))
    }
}

/**
 * The actions the plugins that are on put in the Layers panel, under the background's row: a row
 * each, by its label, as the background's is drawn. A tap runs it, as one in the Canvas tab does.
 */
@Composable
private fun PluginLayersRows(vm: CanvasViewModel) {
    val actions = remember(vm.pluginList) { vm.plugins.actionsIn(io.github.artcraftandroid.procraft.core.PluginPlace.LAYERS) }
    for (action in actions) {
        Row(
            Modifier.padding(top = 10.dp).fillMaxWidth().height(50.dp).clip(RoundedCornerShape(17.dp)).background(Pc.BackgroundRow)
                .clickable { vm.runPluginAction(action.key) },
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(action.label, color = Pc.PanelTitle, fontSize = 17.sp, maxLines = 1, modifier = Modifier.weight(1f).padding(start = 18.dp, end = 18.dp))
        }
    }
}

/** A layer's visibility box: tapped, shown or hidden (or, with a layer shown alone, every layer again); held, shown alone (or every layer again). */
private fun Modifier.visibilityTouch(vm: CanvasViewModel, l: LayerInfo): Modifier =
    pointerInput(l) { detectTapGestures(onTap = { vm.toggleVisible(l) }, onLongPress = { vm.toggleSolo(l) }) }

/**
 * Two fingers on a row: tapping (down and up together, still) do [onTap], swiped right together do
 * [onSwipeRight], held still do [onHold]. One finger's touches go on to the rest as they are; once
 * a second is down they are the two fingers' alone.
 */
private fun Modifier.twoFingers(enabled: Boolean, onTap: () -> Unit, onSwipeRight: () -> Unit, onHold: () -> Unit): Modifier =
    if (!enabled) this else pointerInput(Unit) {
        awaitEachGesture {
            val first = awaitFirstDown(requireUnconsumed = false, pass = androidx.compose.ui.input.pointer.PointerEventPass.Initial)
            var two: Long? = null
            var middle: Offset? = null
            var moved = false
            var done = false
            while (true) {
                val e = withTimeoutOrNull(TWO_FINGER_HOLD_MS / 4) {
                    awaitPointerEvent(androidx.compose.ui.input.pointer.PointerEventPass.Initial)
                }
                // the touches' clock (uptime), also while no event comes
                val now = e?.changes?.maxOfOrNull { it.uptimeMillis } ?: android.os.SystemClock.uptimeMillis()
                if (e != null) {
                    val fingers = e.changes.filter { it.pressed }
                    if (fingers.size >= 2) {
                        val between = (fingers[0].position + fingers[1].position) / 2f
                        val start = middle ?: between.also { middle = it }
                        if (two == null) two = now
                        e.changes.forEach { it.consume() }
                        val d = between - start
                        if (d.getDistance() > viewConfiguration.touchSlop) moved = true
                        if (!done && d.x > TWO_FINGER_SWIPE.toPx() && d.x > 2f * kotlin.math.abs(d.y)) {
                            done = true
                            onSwipeRight()
                        }
                    } else if (two == null) {
                        e.changes.firstOrNull { it.id == first.id }?.let {
                            if ((it.position - first.position).getDistance() > viewConfiguration.touchSlop) moved = true
                        }
                    }
                    if (e.changes.none { it.pressed }) {
                        val since = two
                        if (!done && since != null && !moved && now - first.uptimeMillis <= TWO_FINGER_TAP_MS) onTap()
                        break
                    }
                }
                // two fingers kept still long enough: held
                val since = two
                if (!done && !moved && since != null && now - since >= TWO_FINGER_HOLD_MS) {
                    done = true
                    onHold()
                }
            }
        }
    }

/** How long two fingers may stay down and still tap, milliseconds. */
private const val TWO_FINGER_TAP_MS = 400L

/** How long two fingers kept still on a row hold it, milliseconds. */
private const val TWO_FINGER_HOLD_MS = 500L

/** How far two fingers go right together to swipe a row. */
private val TWO_FINGER_SWIPE = 40.dp

/** Two rows being pinched: each moved a share of its finger's way ([SQUEEZE_FOLLOW]), the upper on top. */
internal class Squeeze(val upper: ULong, val lower: ULong, val upperBy: Float, val lowerBy: Float) {
    fun offset(id: ULong): Float? = when (id) {
        upper -> upperBy * SQUEEZE_FOLLOW
        lower -> lowerBy * SQUEEZE_FOLLOW
        else -> null
    }

    fun above(id: ULong): Float? = if (id == upper) 1f else null
}

/**
 * Two fingers put on two rows of the list (their layers by [rowAt], from a window y; [origin] the
 * list's place in the window) and pinched together to [PinchRule.MERGE] of how far apart they were:
 * the list stays put from then, and as a finger lets go [onPinched] gets the two layers. Meanwhile
 * [onSqueeze] follows the two rows' fingers (none once they let go).
 */
internal fun Modifier.pinchRows(
    origin: () -> Offset,
    rowAt: (Float) -> ULong?,
    onSqueeze: (Squeeze?) -> Unit,
    onPinched: (ULong, ULong) -> Unit,
): Modifier = this.pointerInput(Unit) {
    val initial = androidx.compose.ui.input.pointer.PointerEventPass.Initial
    awaitEachGesture {
        awaitFirstDown(requireUnconsumed = false, pass = initial)
        var ends: Pair<ULong, ULong>? = null
        // the fingers on the upper and lower rows, and where they went down
        var fingers: Pair<androidx.compose.ui.input.pointer.PointerId, androidx.compose.ui.input.pointer.PointerId>? = null
        var starts = 0f to 0f
        var pinched = false
        while (true) {
            val e = awaitPointerEvent(initial)
            val down = e.changes.filter { it.pressed }
            if (ends == null && down.size == 2) {
                val (a, b) = down.sortedBy { it.position.y }
                val ra = rowAt(origin().y + a.position.y)
                val rb = rowAt(origin().y + b.position.y)
                if (ra != null && rb != null && ra != rb && PinchRule.mayStart(a.position.y, b.position.y, density)) {
                    ends = ra to rb
                    fingers = a.id to b.id
                    starts = a.position.y to b.position.y
                }
            }
            // something above took the touch before a pinch counted: it is not ours
            if (!pinched && e.changes.any { it.isConsumed }) {
                onSqueeze(null)
                break
            }
            val pair = ends
            val ids = fingers
            if (pair != null && ids != null && down.size >= 2) {
                val upper = down.firstOrNull { it.id == ids.first }?.position?.y ?: starts.first
                val lower = down.firstOrNull { it.id == ids.second }?.position?.y ?: starts.second
                if (PinchRule.counts(starts.first, starts.second, upper, lower, density)) pinched = true
                if (pinched) e.changes.forEach { it.consume() }
                onSqueeze(Squeeze(pair.first, pair.second, upper - starts.first, lower - starts.second))
            }
            if (pair != null && down.size < 2) {
                onSqueeze(null)
                // a touch the system cancels (a palm it rejects, the pen taking the screen) comes
                // as a lift already consumed, as a real lift doesn't: it merges nothing
                if (pinched && e.changes.none { !it.pressed && it.isConsumed }) onPinched(pair.first, pair.second)
                break
            }
            if (down.isEmpty()) {
                onSqueeze(null)
                break
            }
        }
    }
}

/** How much of its finger's way a pinched row moves (as measured, about a quarter to a third). */
private const val SQUEEZE_FOLLOW = 0.3f

/**
 * ProShop's layers header, Photoshop's spread as the mockup draws it: Layers / Channels /
 * Paths tabs (Channels and Paths show their strip over the list — the channels as they
 * stand, Paths opening the pen tool), then the current layer's blend mode as a wide
 * dropdown, and opacity and fill as blue tracks with the white triangle thumb and a value
 * box, both live sliders.
 */
@Composable
private fun ProShopLayersHeader(vm: CanvasViewModel, tab: Int, onTab: (Int) -> Unit, onBlend: () -> Unit) {
    val current = vm.layers.firstOrNull { it.current }
    Column(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 6.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for ((index, label) in listOf(tr("Layers"), tr("Channels"), tr("Paths"), tr("History"), qtr("Actions", "動作", "动作")).withIndex()) {
                Box(
                    Modifier.weight(1f).clip(RoundedCornerShape(12.dp))
                        .background(if (tab == index) Pc.ProAccentFill else Pc.ProCard)
                        .clickable { onTab(index) }.padding(vertical = 10.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(label, color = if (tab == index) Color.White else Pc.PanelTitle, fontSize = 14.sp, maxLines = 1)
                }
            }
        }
        when (tab) {
            3, 4 -> {}
            1 -> ProShopChannels(vm)
            2 -> ProShopPaths(vm)
            else -> {
                Row(
                    Modifier.fillMaxWidth().padding(top = 14.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(tr("Blend Mode"), color = Pc.PanelTitle, fontSize = 15.sp, modifier = Modifier.width(96.dp))
                    Row(
                        Modifier.weight(1f).clip(RoundedCornerShape(10.dp)).background(Color(0xFF10161F))
                            .clickable { onBlend() }.padding(horizontal = 14.dp, vertical = 9.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            vm.blendModeList.firstOrNull { it.id == current?.blend }?.label ?: tr("Normal"),
                            color = Pc.Text, fontSize = 15.sp, maxLines = 1, modifier = Modifier.weight(1f),
                        )
                        Text("▾", color = Pc.TextDim, fontSize = 13.sp, maxLines = 1)
                    }
                }
                if (current != null) {
                    ProPercentRow(tr("Opacity"), current.opacity,
                        onChange = { vm.setLayerOpacity(current, it, done = false) },
                        onDone = { vm.setLayerOpacity(current, it, done = true) })
                    var fill by remember(current.id) { mutableFloatStateOf(vm.fillOpacityOf(current)) }
                    // the fx panel's Fill Opacity and undo/redo write the same fill: follow
                    // it when it changes elsewhere (our own drag sets the session first, so
                    // the re-read below already matches then)
                    val fillNow = vm.fillOpacityOf(current)
                    LaunchedEffect(current.id, fillNow) { if (fill != fillNow) fill = fillNow }
                    ProPercentRow(tr("Fill"), fill,
                        onChange = { fill = it; vm.setFillOpacity(current, it, done = false) },
                        onDone = { vm.setFillOpacity(current, it, done = true) })
                }
            }
        }
    }
}

/**
 * Photoshop's channels panel: RGB / red / green / blue / alpha shown alone on the canvas
 * (tap RGB for the whole picture again), the selection saved as a channel, and each saved
 * channel loaded back as the selection (or deleted).
 */
@Composable
private fun ProShopChannels(vm: CanvasViewModel) {
    LaunchedEffect(Unit) { vm.refreshChannels() }
    Column(Modifier.fillMaxWidth().padding(top = 10.dp)) {
        val names = listOf("RGB", tr("Red"), tr("Green"), tr("Blue"), tr("Alpha"))
        for ((index, name) in names.withIndex()) {
            val chosen = vm.channelView == index
            Row(
                Modifier.fillMaxWidth().padding(bottom = 6.dp).clip(RoundedCornerShape(10.dp))
                    .background(if (chosen) Pc.ProAccentFill else Pc.ProCard)
                    .clickable { vm.chooseChannelView(index) }.padding(horizontal = 14.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(name, color = if (chosen) Color.White else Pc.PanelTitle, fontSize = 15.sp, maxLines = 1, modifier = Modifier.weight(1f))
                if (chosen) Text("●", color = Color.White, fontSize = 11.sp, maxLines = 1)
            }
        }
        Box(
            Modifier.fillMaxWidth().padding(top = 4.dp, bottom = 10.dp).clip(RoundedCornerShape(10.dp)).background(Pc.ProCard)
                .clickable { vm.saveSelection() }.padding(vertical = 11.dp),
            contentAlignment = Alignment.Center,
        ) { Text(tr("Save Selection as Channel"), color = Pc.ProAccent, fontSize = 15.sp, maxLines = 1) }
        for (row in 0 until vm.savedSelections) {
            val i = vm.savedSelections - 1 - row
            Row(
                Modifier.fillMaxWidth().padding(bottom = 6.dp).clip(RoundedCornerShape(10.dp)).background(Pc.ProCard)
                    .clickable { vm.loadSelection(i) }.padding(horizontal = 10.dp, vertical = 7.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(Modifier.size(52.dp, 38.dp).clip(RoundedCornerShape(6.dp)).background(Color.Black), contentAlignment = Alignment.Center) {
                    vm.savedThumbnails[i]?.let { Image(it, contentDescription = null, modifier = Modifier.fillMaxSize()) }
                }
                Column(Modifier.weight(1f).padding(start = 12.dp)) {
                    Text(tr("Selection Channel") + " " + (i + 1), color = Pc.PanelTitle, fontSize = 15.sp, maxLines = 1)
                    Text(tr("Load Channel as Selection"), color = Pc.TextDim, fontSize = 12.sp, maxLines = 1)
                }
                Text(
                    tr("Delete"), color = Pc.TextDim, fontSize = 14.sp, maxLines = 1,
                    modifier = Modifier.clip(RoundedCornerShape(8.dp)).clickable { vm.deleteSavedSelection(i) }.padding(horizontal = 8.dp, vertical = 6.dp),
                )
            }
        }
    }
}

/**
 * Photoshop's paths panel: every path kept in the artwork (its shape thumbnailed, the layer
 * it is kept with named under it), a new one begun in the pen tool, the selection traced
 * into a path, and each path edited, renamed, stroked, filled, made the selection, or
 * deleted.
 */
@Composable
private fun ProShopPaths(vm: CanvasViewModel) {
    LaunchedEffect(Unit) { vm.refreshPanelPaths() }
    var renaming by remember { mutableStateOf<ULong?>(null) }
    Column(Modifier.fillMaxWidth().padding(top = 10.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Box(
                Modifier.weight(1f).clip(RoundedCornerShape(10.dp)).background(Pc.ProCard)
                    .clickable { vm.toggle(Panel.NONE); vm.panelNewPath() }.padding(vertical = 11.dp),
                contentAlignment = Alignment.Center,
            ) { Text(tr("New Path"), color = Pc.ProAccent, fontSize = 15.sp, maxLines = 1) }
            Box(
                Modifier.weight(1f).clip(RoundedCornerShape(10.dp)).background(Pc.ProCard)
                    .clickable { vm.panelPathFromSelection() }.padding(vertical = 11.dp),
                contentAlignment = Alignment.Center,
            ) { Text(tr("Make Path from Selection"), color = Pc.ProAccent, fontSize = 15.sp, maxLines = 1) }
        }
        if (vm.panelPaths.isEmpty()) {
            Text(
                tr("No paths yet. Make one with the pen tool, or turn the selection into a path."),
                color = Pc.TextDim, fontSize = 14.sp, modifier = Modifier.padding(vertical = 12.dp),
            )
        }
        for (path in vm.panelPaths) {
            Column(
                Modifier.fillMaxWidth().padding(top = 6.dp).clip(RoundedCornerShape(10.dp)).background(Pc.ProCard)
                    .padding(horizontal = 10.dp, vertical = 7.dp),
            ) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Box(
                        Modifier.size(52.dp, 38.dp).clip(RoundedCornerShape(6.dp)).background(Color.Black)
                            .drawBehind {
                                if (path.anchors.size < 2) return@drawBehind
                                val xs = path.anchors.map { it.x }
                                val ys = path.anchors.map { it.y }
                                val spanX = (xs.max() - xs.min()).coerceAtLeast(1f)
                                val spanY = (ys.max() - ys.min()).coerceAtLeast(1f)
                                val scale = minOf((size.width - 8f) / spanX, (size.height - 8f) / spanY)
                                fun at(x: Float, y: Float) = Offset(
                                    4f + (x - xs.min()) * scale + (size.width - 8f - spanX * scale) / 2f,
                                    4f + (y - ys.min()) * scale + (size.height - 8f - spanY * scale) / 2f,
                                )
                                val line = androidx.compose.ui.graphics.Path()
                                val first = path.anchors.first()
                                line.moveTo(at(first.x, first.y).x, at(first.x, first.y).y)
                                val spans = if (path.closed) path.anchors.size else path.anchors.size - 1
                                for (span in 0 until spans) {
                                    val a = path.anchors[span]
                                    val b = path.anchors[(span + 1) % path.anchors.size]
                                    val out = at(a.outX, a.outY)
                                    val into = at(b.inX, b.inY)
                                    val end = at(b.x, b.y)
                                    line.cubicTo(out.x, out.y, into.x, into.y, end.x, end.y)
                                }
                                if (path.closed) line.close()
                                drawPath(line, Color.White, style = androidx.compose.ui.graphics.drawscope.Stroke(1.5f))
                            },
                    )
                    Column(Modifier.weight(1f).padding(start = 12.dp)) {
                        if (renaming == path.id) {
                            InlineName(path.name, Pc.PanelTitle, 15.sp, Modifier) {
                                vm.panelRenamePath(path.id, it)
                                renaming = null
                            }
                        } else {
                            Text(path.name, color = Pc.PanelTitle, fontSize = 15.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                        Text(
                            vm.layers.firstOrNull { it.id == path.layer }?.name ?: "",
                            color = Pc.TextDim, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
                Row(
                    Modifier.fillMaxWidth().padding(top = 4.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    for ((label, act) in listOf(
                        tr("Edit") to { vm.toggle(Panel.NONE); vm.panelEditPath(path.id) },
                        tr("Rename") to { renaming = path.id },
                        tr("Stroke Path") to { vm.panelStrokePath(path.id) },
                        tr("Fill Path") to { vm.panelFillPath(path.id) },
                        tr("Make Selection") to { vm.panelSelectPath(path.id) },
                        tr("Delete") to { vm.panelDeletePath(path.id) },
                    )) {
                        Text(
                            label, color = Pc.ProAccent, fontSize = 13.sp, maxLines = 1,
                            modifier = Modifier.clip(RoundedCornerShape(8.dp)).clickable { act() }
                                .padding(horizontal = 6.dp, vertical = 6.dp),
                        )
                    }
                }
            }
        }
    }
}


/**
 * Photoshop's actions panel: record a run of operations (layer add/duplicate/delete/merge/
 * fill/invert/clear, opacity, blend, visibility, rename, canvas flip, selection operations,
 * applied adjustments), stop, and play it back on any artwork; rename and delete in the list.
 * Brush strokes, transforms and tool drags are not recorded — the panel says so plainly.
 */
@Composable
private fun PsActionsPanel(vm: CanvasViewModel, modifier: Modifier = Modifier) {
    LaunchedEffect(Unit) { vm.refreshPsActions() }
    var renaming by remember { mutableStateOf<Int?>(null) }
    var expanded by remember { mutableStateOf<Int?>(null) }
    val recording = vm.psRecording
    Column(modifier.fillMaxWidth().padding(horizontal = 12.dp).verticalScroll(rememberScrollState())) {
        if (recording != null) {
            Row(
                Modifier.fillMaxWidth().padding(top = 4.dp).clip(RoundedCornerShape(10.dp))
                    .background(Color(0xFF5A1F24)).padding(horizontal = 12.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(Modifier.size(10.dp).clip(CircleShape).background(Color(0xFFFF4D4D)))
                Text(
                    qtr("Recording… ", "錄製中……", "录制中……") + recording.size +
                        qtr(" steps", " 步", " 步"),
                    color = Color.White, fontSize = 15.sp, maxLines = 1,
                    modifier = Modifier.weight(1f).padding(start = 10.dp),
                )
                Text(
                    qtr("Stop", "停止", "停止"), color = Color.White, fontSize = 15.sp, maxLines = 1,
                    modifier = Modifier.clip(RoundedCornerShape(8.dp)).background(Color(0xFF8A2A33))
                        .clickable { vm.stopPsRecording() }.padding(horizontal = 14.dp, vertical = 7.dp),
                )
                Text(
                    tr("Cancel"), color = Color(0xFFFFB3B3), fontSize = 14.sp, maxLines = 1,
                    modifier = Modifier.clip(RoundedCornerShape(8.dp)).clickable { vm.cancelPsRecording() }
                        .padding(horizontal = 10.dp, vertical = 7.dp),
                )
            }
            for (step in recording) {
                Text(
                    "· " + vm.psStepLabel(step), color = Pc.TextDim, fontSize = 14.sp, maxLines = 1,
                    modifier = Modifier.padding(start = 12.dp, top = 5.dp),
                )
            }
        } else {
            Box(
                Modifier.fillMaxWidth().padding(top = 4.dp).clip(RoundedCornerShape(10.dp))
                    .background(if (Pc.proShop) Pc.ProCard else Pc.LayerRow)
                    .clickable { vm.startPsRecording() }.padding(vertical = 11.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    "● " + qtr("Record new action", "錄製新動作", "录制新动作"),
                    color = if (Pc.proShop) Pc.ProAccent else Pc.Accent, fontSize = 15.sp, maxLines = 1,
                )
            }
        }
        Text(
            qtr(
                "Recordable: layer add/duplicate/delete/merge/fill/invert/clear, opacity, blend mode, visibility, rename, canvas flip, selection invert/deselect/copy to layer, applied adjustments. Steps act on the current layer when played. Brush strokes, transforms and tool drags are not recorded.",
                "可錄製：新增／複製／刪除／合併／填色／反相／清除圖層、不透明度、混合模式、顯示隱藏、重新命名、翻轉畫布、選區反選／取消／複製到圖層、套用的調整。播放時每步作用於當時的目前圖層。筆跡、變形與工具拖動不錄製。",
                "可录制：新增／复制／删除／合并／填充／反相／清除图层、不透明度、混合模式、显示隐藏、重命名、翻转画布、选区反选／取消／复制到图层、应用的调整。播放时每步作用于当时的当前图层。笔迹、变换与工具拖动不录制。"),
            color = Pc.TextDim, fontSize = 13.sp, modifier = Modifier.padding(vertical = 10.dp),
        )
        if (vm.psActions.isEmpty() && recording == null) {
            Text(
                qtr("No actions yet. Record one, then play it on any artwork.",
                    "還沒有動作。錄一個，就能在任何作品上播放。",
                    "还没有动作。录一个，就能在任何作品上播放。"),
                color = Pc.TextDim, fontSize = 14.sp, modifier = Modifier.padding(bottom = 12.dp),
            )
        }
        for ((index, action) in vm.psActions.withIndex()) {
            Column(
                Modifier.fillMaxWidth().padding(bottom = 6.dp).clip(RoundedCornerShape(10.dp))
                    .background(if (Pc.proShop) Pc.ProCard else Pc.LayerRow)
                    .padding(horizontal = 12.dp, vertical = 9.dp),
            ) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        if (renaming == index) {
                            InlineName(action.name, Pc.PanelTitle, 15.sp, Modifier) {
                                vm.renamePsAction(index, it)
                                renaming = null
                            }
                        } else {
                            Text(action.name, color = Pc.PanelTitle, fontSize = 15.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                        Text(
                            action.steps.size.toString() + qtr(" steps", " 步", " 步"),
                            color = Pc.TextDim, fontSize = 12.sp, maxLines = 1,
                        )
                    }
                    Text(
                        "▶ " + qtr("Play", "播放", "播放"),
                        color = if (Pc.proShop) Pc.ProAccent else Pc.Accent, fontSize = 15.sp, maxLines = 1,
                        modifier = Modifier.clip(RoundedCornerShape(8.dp))
                            .clickable(enabled = recording == null && vm.psPlaying == null) { vm.playPsAction(action) }
                            .padding(horizontal = 10.dp, vertical = 7.dp),
                    )
                }
                Row(
                    Modifier.fillMaxWidth().padding(top = 2.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    for ((label, act) in listOf(
                        qtr("Steps", "步驟", "步骤") to { expanded = if (expanded == index) null else index },
                        tr("Rename") to { renaming = index },
                        tr("Delete") to { vm.deletePsAction(index) },
                    )) {
                        Text(
                            label, color = if (Pc.proShop) Pc.ProAccent else Pc.Accent, fontSize = 13.sp, maxLines = 1,
                            modifier = Modifier.clip(RoundedCornerShape(8.dp)).clickable { act() }
                                .padding(horizontal = 6.dp, vertical = 6.dp),
                        )
                    }
                }
                if (expanded == index) {
                    for ((n, step) in action.steps.withIndex()) {
                        Text(
                            (n + 1).toString() + ". " + vm.psStepLabel(step),
                            color = Pc.TextDim, fontSize = 13.sp, maxLines = 1,
                            modifier = Modifier.padding(start = 4.dp, top = 4.dp),
                        )
                    }
                }
            }
        }
        Spacer(Modifier.height(12.dp))
    }
}

/**
 * Photoshop's history panel: snapshots taken this sitting (tap one to go back to it), then
 * every step newest first — tap a step to jump to just after it, the steps past where the
 * history stands greyed, the current step lit. The opening state jumps before the first step.
 */
@Composable
private fun HistoryPanel(vm: CanvasViewModel, modifier: Modifier = Modifier) {
    LaunchedEffect(Unit) { vm.refreshHistory() }
    Column(modifier.fillMaxWidth().padding(horizontal = 12.dp)) {
        Box(
            Modifier.fillMaxWidth().clip(RoundedCornerShape(10.dp)).background(Pc.LayerRow)
                .clickable { vm.newHistorySnapshot() }.padding(vertical = 10.dp),
            contentAlignment = Alignment.Center,
        ) { Text(tr("New Snapshot"), color = Pc.Accent, fontSize = 15.sp, maxLines = 1) }
        for (snapshot in vm.historySnapshots) {
            Row(
                Modifier.fillMaxWidth().padding(top = 6.dp).clip(RoundedCornerShape(10.dp)).background(Pc.LayerRow)
                    .padding(horizontal = 12.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    tr("Snapshot") + " " + snapshot.number,
                    color = Pc.PanelTitle, fontSize = 15.sp, maxLines = 1, modifier = Modifier.weight(1f),
                )
                Text(
                    tr("Restore Snapshot"), color = Pc.Accent, fontSize = 14.sp, maxLines = 1,
                    modifier = Modifier.clip(RoundedCornerShape(8.dp))
                        .clickable { vm.restoreHistorySnapshot(snapshot) }
                        .padding(horizontal = 8.dp, vertical = 6.dp),
                )
                Text(
                    tr("Delete"), color = Pc.TextDim, fontSize = 14.sp, maxLines = 1,
                    modifier = Modifier.clip(RoundedCornerShape(8.dp))
                        .clickable { vm.deleteHistorySnapshot(snapshot) }
                        .padding(horizontal = 8.dp, vertical = 6.dp),
                )
            }
        }
        Text(
            tr("Snapshots last only while this artwork stays open."),
            color = Pc.TextDim, fontSize = 12.sp, modifier = Modifier.padding(top = 8.dp, bottom = 4.dp),
        )
        if (vm.historyIds.isEmpty()) {
            Text(tr("No history steps yet."), color = Pc.TextDim, fontSize = 15.sp, modifier = Modifier.padding(vertical = 12.dp))
        }
        LazyColumn(Modifier.weight(1f).fillMaxWidth(), contentPadding = PaddingValues(bottom = 12.dp)) {
            // newest first, then the opening state under the oldest step
            itemsIndexed(vm.historyNames.asReversed()) { row, name ->
                val index = vm.historyNames.size - 1 - row
                val current = index == vm.historyCurrent - 1
                val ahead = index >= vm.historyCurrent
                Row(
                    Modifier.fillMaxWidth().padding(bottom = 6.dp).clip(RoundedCornerShape(10.dp))
                        .background(if (current) Pc.Accent else Pc.LayerRow)
                        .clickable { vm.jumpHistory(index + 1) }
                        .padding(horizontal = 14.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        if (name.isEmpty()) tr("Step") else tr(name),
                        color = when {
                            current -> Color.White
                            ahead -> Pc.TextDim
                            else -> Pc.PanelTitle
                        },
                        fontSize = 15.sp, maxLines = 1, overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f),
                    )
                    if (current) Text("●", color = Color.White, fontSize = 11.sp, maxLines = 1)
                }
            }
            item(key = "opening") {
                val current = vm.historyCurrent == 0
                Row(
                    Modifier.fillMaxWidth().padding(bottom = 6.dp).clip(RoundedCornerShape(10.dp))
                        .background(if (current) Pc.Accent else Pc.LayerRow)
                        .clickable { vm.jumpHistory(0) }
                        .padding(horizontal = 14.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        tr("Opening State"),
                        color = if (current) Color.White else Pc.PanelTitle,
                        fontSize = 15.sp, maxLines = 1, modifier = Modifier.weight(1f),
                    )
                    if (current) Text("●", color = Color.White, fontSize = 11.sp, maxLines = 1)
                }
            }
        }
    }
}

/** A ProShop percent slider row: label, blue track with the white triangle thumb, value box. */
@Composable
private fun ProPercentRow(label: String, value: Float, onChange: (Float) -> Unit, onDone: (Float) -> Unit) {
    // pointerInput(Unit) below never restarts, so it must call the latest callbacks:
    // captured as they first composed, onDone wrote the opacity the row opened with
    // back over the drag on release (and a layer switch left it writing the old layer)
    val change by rememberUpdatedState(onChange)
    val done by rememberUpdatedState(onDone)
    Row(Modifier.fillMaxWidth().padding(top = 10.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(label, color = Pc.PanelTitle, fontSize = 15.sp, maxLines = 1, modifier = Modifier.width(96.dp))
        Box(
            Modifier.weight(1f).height(28.dp)
                .pointerInput(Unit) {
                    awaitEachGesture {
                        val down = awaitFirstDown()
                        down.consume()
                        fun at(x: Float) = (x / size.width).coerceIn(0f, 1f)
                        var last = at(down.position.x)
                        change(last)
                        var up = false
                        while (!up) {
                            val c = awaitPointerEvent().changes.firstOrNull { it.id == down.id } ?: continue
                            if (!c.pressed) up = true else { last = at(c.position.x); change(last); c.consume() }
                        }
                        done(last)
                    }
                }
                .drawBehind {
                    val y = size.height / 2f + 4.dp.toPx()
                    val x = size.width * value.coerceIn(0f, 1f)
                    drawRoundRect(Color(0xFF333F52), Offset(0f, y - 2.dp.toPx()), Size(size.width, 4.dp.toPx()), CornerRadius(2.dp.toPx()))
                    drawRoundRect(Pc.ProAccent, Offset(0f, y - 2.dp.toPx()), Size(x.coerceAtLeast(4.dp.toPx()), 4.dp.toPx()), CornerRadius(2.dp.toPx()))
                    // the white triangle thumb, point down at the value, as Photoshop's
                    val tri = Path().apply {
                        moveTo(x, y - 3.dp.toPx())
                        lineTo(x - 7.dp.toPx(), y - 13.dp.toPx())
                        lineTo(x + 7.dp.toPx(), y - 13.dp.toPx())
                        close()
                    }
                    drawPath(tri, Color.White)
                },
        )
        Box(
            Modifier.padding(start = 10.dp).width(58.dp).clip(RoundedCornerShape(9.dp)).background(Color(0xFF10161F))
                .padding(vertical = 6.dp),
            contentAlignment = Alignment.Center,
        ) {
            Text("${(value * 100).roundToInt()}%", color = Pc.Text, fontSize = 14.sp, maxLines = 1)
        }
    }
}

/** ProShop's layers foot, as the mockup draws it: + layer, adjustment, mask and fx cards, layer comps under. */
@Composable
private fun ProShopLayersBottom(
    onAdd: () -> Unit,
    onAdjustments: () -> Unit,
    onMask: () -> Unit,
    onFx: () -> Unit,
    onComps: () -> Unit,
) {
    Column(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for ((label, act) in listOf(
                "+ " + tr("Layer") to onAdd,
                tr("Filters") to onAdjustments,
                tr("Mask") to onMask,
                "fx" to onFx,
            )) {
                Box(
                    Modifier.weight(1f).clip(RoundedCornerShape(12.dp)).background(Pc.ProCard)
                        .clickable { act() }.padding(vertical = 12.dp),
                    contentAlignment = Alignment.Center,
                ) { Text(label, color = Pc.Text, fontSize = 15.sp, maxLines = 1) }
            }
        }
        Text(tr("Layer Comps"), color = Pc.TextDim, fontSize = 14.sp, modifier = Modifier.padding(top = 14.dp, bottom = 8.dp))
        Row(
            Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(Pc.ProCard)
                .clickable { onComps() }.padding(horizontal = 14.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(tr("Layer Comps"), color = Pc.Text, fontSize = 15.sp, modifier = Modifier.weight(1f))
            Text(tr("More") + " ▾", color = Pc.TextDim, fontSize = 14.sp, maxLines = 1)
        }
    }
}

/**
 * Whether two fingers on two rows pinched them together. A pinch merges two layers for good, so a
 * palm or a sleeve touching the list with two contacts a few pixels apart, or a finger's pixel
 * jitter, must never count as one.
 */
internal object PinchRule {
    /** Two rows pinched to this share of how far apart they were merge (as measured: a pinch a third closed merges, opened again or not). */
    const val MERGE = 0.65f

    /**
     * The fingers must start at least this far apart: half a row (34.5 dp, about 5.5 mm). Two
     * fingertips pinching two rows are a good deal further apart than that; two contacts nearer,
     * on the two sides of a row's edge, are a palm's or a sleeve's, or one finger read twice.
     */
    val MIN_APART = RowHeight / 2

    /** And close by at least this much: twice the platform's touch slop (8 dp), so jitter, a finger rolling, never merges. At [MIN_APART] the [MERGE] share asks only 12.1 dp, so this binds for starts up to 46 dp apart; a pinch from a row's middle to the next row's asks 24.2. */
    val MIN_CLOSE = 16.dp

    /** Fingers [a] and [b] (window y, px) are far enough apart for a pinch to begin. */
    fun mayStart(a: Float, b: Float, density: Float): Boolean =
        kotlin.math.abs(b - a) >= MIN_APART.value * density

    /** The fingers started at [startUpper] and [startLower] and are at [upper] and [lower] (px): pinched. */
    fun counts(startUpper: Float, startLower: Float, upper: Float, lower: Float, density: Float): Boolean {
        val start = kotlin.math.abs(startLower - startUpper)
        val now = kotlin.math.abs(lower - upper)
        return mayStart(startUpper, startLower, density) &&
            start - now >= MIN_CLOSE.value * density &&
            now <= start * MERGE
    }
}
