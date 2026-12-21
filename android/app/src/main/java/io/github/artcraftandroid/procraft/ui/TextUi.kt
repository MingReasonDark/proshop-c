package io.github.artcraftandroid.procraft.ui

import io.github.artcraftandroid.procraft.tr
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isCtrlPressed
import androidx.compose.ui.input.key.isMetaPressed
import androidx.compose.ui.input.key.isShiftPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.PointerType
import androidx.compose.ui.input.pointer.isPrimaryPressed
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.artcraftandroid.procraft.canvas.CanvasViewModel
import io.github.artcraftandroid.procraft.canvas.TextRenderer
import io.github.artcraftandroid.procraft.canvas.styleNamed
import io.github.artcraftandroid.procraft.core.TextAlignment
import io.github.artcraftandroid.procraft.core.TextInfo
import io.github.artcraftandroid.procraft.core.TextRunInfo
import io.github.artcraftandroid.procraft.core.TextEffectsInfo
import io.github.artcraftandroid.procraft.core.TextStyleChange
import kotlin.math.roundToInt
import kotlinx.coroutines.delay
import kotlinx.coroutines.withTimeoutOrNull

private val SheetFill get() = if (Pc.light) Color(0xFFF3F6F7) else if (Pc.proShop) Color(0xFF313F57) else Color(0xFF535353)
private val SheetBar get() = if (Pc.light) Color(0xFFF3F6F7) else if (Pc.proShop) Color(0xFF2E3C53) else Color(0xFF4F4F4F)
private val SheetCapsule get() = if (Pc.light) Color(0xFFFBFBFB) else if (Pc.proShop) Color(0xFF243044) else Color(0xFF3E3E3E)
private val CardFill get() = if (Pc.light) Color(0xFFFAFAFA) else if (Pc.proShop) Color(0xFF212C3E) else Color(0xFF373737)
private val CardCorner = 22.dp
private val ButtonFill get() = if (Pc.light) Color(0xFFE6E6E6) else if (Pc.proShop) Color(0xFF28354C) else Color(0xFF474747)
private val SegmentTrack get() = if (Pc.light) Color(0xFFE3E3E3) else if (Pc.proShop) Color(0xFF3E4E67) else Color(0xFF646464)
private val CapsuleInk get() = if (Pc.light) Color(0xFF565656) else if (Pc.proShop) Color(0xFFCED8E6) else Color(0xFFC5C5C5)
private val KeyboardDisc get() = if (Pc.light) Color(0xFFFBFBFB) else if (Pc.proShop) Color(0xFF222D40) else Color(0xFF393939)
private val KeyboardBar get() = if (Pc.light) Color(0xFFE9ECED) else if (Pc.proShop) Color(0xFF1C2634) else Color(0xFF2B2B2B)
private val DoneBlue get() = Pc.tinted(Color(0xFF0190FF))
private val BoxLine get() = Pc.tinted(Color(0xFF0076FD))
/** The box's outline and the dots on its sides (as measured, a lighter blue than the caret's). */
private val BoxOutline = Color(0xFF0184FF)
/** A side's dot: how wide it is, and how near a finger takes it. */
private val SideDot = 7.5.dp
private val SideReach = 20.dp
/** A selection handle's centre this far from the caret end it belongs to, and how near a
 *  finger or mouse takes it, as a text field's handles stand clear of the letters. */
private val HandleOffset = 16.dp
private val HandleReach = 28.dp
private val HandleRadius = 10.dp
/** The caret's blink: lit this long, then dark as long, as a text field's caret blinks. */
private const val CaretBlinkMs = 530L
/** Fingers tapped outside the box this quickly (ms) undo or redo, as on the canvas. */
private const val EditTapMs = 300L
/** Taps on the text this near the last one (the platform's double-tap reach) count on from it. */
private val TapsReach = 100.dp
/** The sheet's words: white, black on the light interface. */
// a design row's track and the middle tick of one that runs both ways
private val DesignTrack get() = if (Pc.light) Color(0xFFE3E3E3) else if (Pc.proShop) Color(0xFF36455D) else Color(0xFF5A5A5A)
private val DesignTick get() = if (Pc.light) Color(0xFFC8C8C8) else if (Pc.proShop) Color(0xFF6B7C94) else Color(0xFF8A8A8A)
private val SheetInk get() = if (Pc.light) Color.Black else Color.White

/**
 * Text being edited: its box drawn over the canvas, a hidden field the keyboard types into, and a
 * bar with the style sheet's button, there for as long as the text is being edited whether an
 * on-screen keyboard is up or not. Tapping outside the box only cancels typing (the keyboard
 * away, the field's focus let go, the canvas's shortcuts its own again) — the box and the bar
 * stay and the edit goes on; tapping outside twice in a row, or Esc, ends the edit keeping the
 * text. Two fingers outside it move the canvas and the edit goes on.
 */
@Composable
fun BoxScope.TextEditor(vm: CanvasViewModel) {
    val info = vm.textInfo ?: return
    val focus = remember { FocusRequester() }
    val keyboard = LocalSoftwareKeyboardController.current
    val focusManager = LocalFocusManager.current
    // leaving the editor by any way (a tap on blank canvas, Done) lets the hidden field's
    // focus and the keyboard go with it, so the canvas's own keys — Space to pan among
    // them — work again at once instead of still typing into a field that is gone
    androidx.compose.runtime.DisposableEffect(Unit) {
        onDispose {
            focusManager.clearFocus(force = true)
            keyboard?.hide()
        }
    }
    fun finishEditing() {
        focusManager.clearFocus(force = true)
        keyboard?.hide()
        vm.endText(true)
    }
    // a tap outside the box cancels typing only: the keyboard away and the hidden field's
    // focus let go, so the canvas's own keys work again, while the box, the bar and the
    // edit itself stay; a touch on the text (or its keyboard button) brings typing back
    fun cancelTyping() {
        vm.textKeyboard = false
        focusManager.clearFocus(force = true)
        keyboard?.hide()
    }
    // taps outside the box in a row: the second ends the edit, as a double tap there does;
    // the first has already cancelled typing, so nothing waits on telling them apart
    val outsideTaps = remember { TextTaps() }
    // opening or closing the style sheet, or asking for the keyboard again from the bar,
    // is no part of a double tap outside
    LaunchedEffect(vm.textStyleOpen) { outsideTaps.count = 0 }
    LaunchedEffect(vm.textKeyboard) { if (vm.textKeyboard) outsideTaps.count = 0 }
    val box by rememberUpdatedState(windowBox(vm, info))
    val density = androidx.compose.ui.platform.LocalDensity.current
    val haptic = LocalHapticFeedback.current
    // the selection handles where they stand now, for the touch below and the drawing
    val handlesNow = remember(info, vm.textField.selection, vm.viewMatrix, vm.textMatrix) {
        selectionHandles(vm, info, with(density) { HandleOffset.toPx() })
    }
    val handles by rememberUpdatedState(handlesNow)
    // quick taps on the text one after another: one puts the caret there, two choose the word,
    // three all of it
    val taps = remember { TextTaps() }
    // a touch on the text brings the keyboard back if it was put away; not while the style sheet
    // has its place: the sheet stays (its keyboard button swaps them back), never under the keyboard
    fun touchedText() {
        // a touch on the text between two outside taps makes them no double tap
        outsideTaps.count = 0
        if (vm.textMoveMode) return
        if (!textTouchBringsKeyboard(vm.textStyleOpen)) return
        vm.textKeyboard = true
        focus.requestFocus()
        keyboard?.show()
    }
    // a tap outside the box cancels typing, two in a row end the edit keeping it; dragging
    // inside it moves the text, and dragging a side's dot (past the touch slop) moves that
    // side: the box's width
    Box(Modifier.fillMaxSize().pointerInput(Unit) {
        awaitEachGesture {
            val down = awaitFirstDown()
            // no input state and a canvas shortcut held (Space to pan, zoom, turn):
            // the drag moves the canvas, inside the box or out, and the edit goes on;
            // without this the editor's own touch layer ate the drag
            if (!vm.textKeyboard) {
                val mode = vm.keyDragMode(false)
                if (mode != null) {
                    down.consume()
                    vm.beginKeyDrag(mode, down.id.value.toInt(), down.position.x, down.position.y)
                    while (true) {
                        val e = awaitPointerEvent()
                        val c = e.changes.firstOrNull { it.id == down.id } ?: break
                        if (c.pressed) vm.moveKeyDrag(c.position.x, c.position.y, vm.keyDrag.shiftHeld)
                        c.consume()
                        if (!c.pressed) break
                    }
                    vm.endKeyDrag()
                    return@awaitEachGesture
                }
            }
            // let go at upAt (ms) without moving: a tap on the text, counted on from the last
            fun tapped(upAt: Long) {
                if (upAt - down.uptimeMillis > viewConfiguration.longPressTimeoutMillis) return
                taps.count = tapsCounted(
                    taps.count, taps.lastUp, taps.lastAt, down.uptimeMillis, down.position,
                    viewConfiguration.doubleTapTimeoutMillis, TapsReach.toPx(),
                )
                taps.lastUp = upAt
                taps.lastAt = down.position
                vm.tapText(down.position, taps.count)
            }
            // a selection handle taken: that end of the choice follows the drag, as in a
            // text field; a second finger landing moves the canvas instead
            handles?.let { h ->
                val reach = HandleReach.toPx()
                val startHandle = when {
                    (down.position - h.start).getDistance() <= reach -> true
                    (down.position - h.end).getDistance() <= reach -> false
                    else -> null
                }
                if (startHandle != null) {
                    down.consume()
                    touchedText()
                    val canvas = TextCanvasGesture(viewConfiguration.touchSlop) { step ->
                        vm.textCanvasGesture(step.pivot, step.pan, step.scale, step.rotation)
                    }
                    var twoFingers = false
                    while (true) {
                        val e = awaitPointerEvent()
                        if (e.changes.count { it.pressed } >= 2) twoFingers = true
                        if (twoFingers) {
                            canvas.onChanges(e.changes)
                            e.changes.forEach { it.consume() }
                            if (e.changes.none { it.pressed }) break
                            continue
                        }
                        val c = e.changes.firstOrNull { it.id == down.id } ?: break
                        if (c.pressed) vm.moveTextSelectionHandle(startHandle, c.position)
                        c.consume()
                        if (!c.pressed) break
                    }
                    return@awaitEachGesture
                }
            }
            vm.textSideAt(down.position, SideReach.toPx())?.let { side ->
                outsideTaps.count = 0
                down.consume()
                var dragging = false
                var upAt: Long? = null
                // a second finger landing ends the width drag and moves the canvas instead
                val canvas = TextCanvasGesture(viewConfiguration.touchSlop) { step ->
                    vm.textCanvasGesture(step.pivot, step.pan, step.scale, step.rotation)
                }
                var twoFingers = false
                while (true) {
                    val e = awaitPointerEvent()
                    if (e.changes.count { it.pressed } >= 2) {
                        if (!twoFingers && dragging) {
                            vm.endTextSide()
                            dragging = false
                        }
                        twoFingers = true
                    }
                    if (twoFingers) {
                        canvas.onChanges(e.changes)
                        e.changes.forEach { it.consume() }
                        if (e.changes.none { it.pressed }) break
                        continue
                    }
                    val c = e.changes.firstOrNull { it.id == down.id } ?: break
                    if (!dragging && (c.position - down.position).getDistance() > viewConfiguration.touchSlop) {
                        dragging = vm.beginTextSide(side, down.position)
                    }
                    if (dragging) vm.dragTextSide(c.position)
                    c.consume()
                    // after the move: a finger's lift can carry its last one
                    if (!c.pressed) {
                        upAt = c.uptimeMillis
                        break
                    }
                }
                if (twoFingers) return@awaitEachGesture
                // a tap on the dot is a tap on the text
                if (dragging) vm.endTextSide() else {
                    touchedText()
                    upAt?.let { tapped(it) }
                }
                return@awaitEachGesture
            }
            if (!box.contains(down.position)) {
                // one finger tapped there cancels typing only (the keyboard away, the focus
                // let go, the canvas's keys its own again; the box and bar stay), and a
                // second such tap in a row ends the edit keeping it; two fingers dragged,
                // pinched or turned move the canvas under the text and the edit goes on;
                // two tapped undo and three redo inside it (a width changed goes back a
                // step at a time), as on the canvas
                var most = 1
                var moved = false
                var lastAt = down.uptimeMillis
                // where each finger came down
                val from = mutableMapOf(down.id to down.position)
                val canvas = TextCanvasGesture(viewConfiguration.touchSlop) { step ->
                    vm.textCanvasGesture(step.pivot, step.pan, step.scale, step.rotation)
                }
                while (true) {
                    val e = awaitPointerEvent()
                    most = maxOf(most, e.changes.count { it.pressed })
                    for (c in e.changes) {
                        val at = from.getOrPut(c.id) { c.position }
                        moved = moved || (c.position - at).getDistance() > viewConfiguration.touchSlop
                        lastAt = maxOf(lastAt, c.uptimeMillis)
                        c.consume()
                    }
                    canvas.onChanges(e.changes)
                    if (e.changes.none { it.pressed }) break
                }
                val tapped = !moved && !canvas.gesturing && lastAt - down.uptimeMillis <= EditTapMs
                // how many single taps outside in a row this one makes, counted as taps on
                // the text are (within the double-tap time and reach of the last)
                val tapsInRow = if (most == 1 && tapped) {
                    tapsCounted(
                        outsideTaps.count, outsideTaps.lastUp, outsideTaps.lastAt,
                        down.uptimeMillis, down.position,
                        viewConfiguration.doubleTapTimeoutMillis, TapsReach.toPx(),
                    )
                } else {
                    0
                }
                when (outsideTextTouch(most, tapped, canvas.gesturing, tapsInRow)) {
                    OutsideTextTouch.END_EDITING -> {
                        outsideTaps.count = 0
                        finishEditing()
                    }
                    OutsideTextTouch.CANCEL_TYPING -> {
                        // a tap is remembered for a second one ending the edit; a drag or a
                        // long press outside only cancels typing and counts for nothing
                        if (tapped) {
                            outsideTaps.count = tapsInRow
                            outsideTaps.lastUp = lastAt
                            outsideTaps.lastAt = down.position
                        } else {
                            outsideTaps.count = 0
                        }
                        cancelTyping()
                    }
                    OutsideTextTouch.UNDO -> {
                        outsideTaps.count = 0
                        vm.undoByPerson()
                    }
                    OutsideTextTouch.REDO -> {
                        outsideTaps.count = 0
                        vm.redoByPerson()
                    }
                    OutsideTextTouch.NONE -> outsideTaps.count = 0
                }
                return@awaitEachGesture
            }
            touchedText()
            // As in a text field: a mouse's left button puts the caret down and dragging
            // chooses letters; a finger or pen held still chooses the word under it (a
            // long press) and dragging then chooses more. Otherwise, dragged past the
            // slop, the text follows (in move mode, every drag does); let go before
            // that, a tap chooses letters. A second finger landing turns it into the
            // canvas gesture instead, as outside the box: the text stops following and
            // the canvas moves under it
            var last = down.position
            var moving = false
            var selecting = false
            var selectDragged = false
            var anchorStart = 0
            var anchorEnd = 0
            if (down.type == PointerType.Mouse && currentEvent.buttons.isPrimaryPressed && !vm.textMoveMode) {
                vm.textCaretAt(down.position)?.let {
                    anchorStart = it
                    anchorEnd = it
                    selecting = true
                }
            }
            val longPressAt = down.uptimeMillis + viewConfiguration.longPressTimeoutMillis
            var lastEventAt = down.uptimeMillis
            val canvas = TextCanvasGesture(viewConfiguration.touchSlop) { step ->
                vm.textCanvasGesture(step.pivot, step.pan, step.scale, step.rotation)
            }
            var twoFingers = false
            while (true) {
                // held still with nothing chosen yet: the long press falls due
                val wait = if (!selecting && !moving && !twoFingers && !vm.textMoveMode) {
                    (longPressAt - lastEventAt).coerceAtLeast(1L)
                } else {
                    null
                }
                val e = if (wait == null) {
                    awaitPointerEvent()
                } else {
                    withTimeoutOrNull(wait) { awaitPointerEvent() }
                }
                if (e == null) {
                    vm.textWordAt(down.position)?.let {
                        anchorStart = it.first
                        anchorEnd = it.second
                        selecting = true
                        haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                    }
                    continue
                }
                lastEventAt = e.changes.maxOfOrNull { it.uptimeMillis } ?: lastEventAt
                if (e.changes.count { it.pressed } >= 2) twoFingers = true
                if (twoFingers) {
                    canvas.onChanges(e.changes)
                    e.changes.forEach { it.consume() }
                    if (e.changes.none { it.pressed }) break
                    continue
                }
                val c = e.changes.firstOrNull { it.id == down.id } ?: break
                if (!c.pressed) {
                    // a tap, unless the drag chose letters or a long press chose a word
                    if (!moving && !selectDragged && !(selecting && anchorStart != anchorEnd)) {
                        tapped(c.uptimeMillis)
                    }
                    break
                }
                if (selecting) {
                    if ((c.position - down.position).getDistance() > viewConfiguration.touchSlop) {
                        selectDragged = true
                        vm.dragSelectText(anchorStart, anchorEnd, c.position)
                    }
                    c.consume()
                    continue
                }
                moving = moving || (c.position - down.position).getDistance() > viewConfiguration.touchSlop
                if (moving) {
                    vm.moveText(last, c.position)
                    last = c.position
                }
                c.consume()
            }
        }
    })
    TextBox(vm, info, handlesNow)
    // undo and redo are the app's, not the field's (a width change goes back a step at a time);
    // Ctrl+Y redoes too, as on the canvas. Esc ends the edit keeping the text, as it does with
    // typing cancelled (the view model takes it there, the field holding no focus then)
    BasicTextField(
        vm.textField, vm::changeTextField,
        Modifier.size(1.dp).alpha(0f).focusRequester(focus).onPreviewKeyEvent { e ->
            if (e.key == Key.Escape) {
                if (e.type == KeyEventType.KeyDown) finishEditing()
                return@onPreviewKeyEvent true
            }
            val command = e.type == KeyEventType.KeyDown && (e.isCtrlPressed || e.isMetaPressed)
            val z = command && e.key == Key.Z
            val y = command && e.key == Key.Y && !e.isShiftPressed
            if (z && !e.isShiftPressed) vm.undo() else if (z || y) vm.redo()
            z || y
        },
    )
    LaunchedEffect(vm.textStyleOpen, vm.textKeyboard) {
        if (vm.textStyleOpen || !vm.textKeyboard) keyboard?.hide() else {
            focus.requestFocus()
            keyboard?.show()
        }
    }
    // the bar is there while the text is being edited, keyboard or none: on a docked keyboard it
    // rides above it, and with a floating or hardware keyboard (neither reports insets) or none
    // at all it sits at the window's bottom, clear of the navigation bar; only ending the edit
    // (textInfo gone, this not composed) or opening the style sheet takes it away
    val reach = rememberKeyboardReach()
    val bottomDp = with(density) { textBarBottom(reach, WindowInsets.navigationBars.getBottom(density)).toDp() }
    Column(Modifier.align(Alignment.BottomCenter).fillMaxWidth().padding(bottom = bottomDp)) {
        if (vm.textStyleOpen) TextStyleSheet(vm, info) else TextBar(vm)
    }
    // what is chosen can be cut, copied, pasted over or widened to all of it from a
    // small bar over the choice, as a text field offers; near the window's top it
    // stands under the text instead, clear of the handles
    if (handlesNow != null && !vm.textStyleOpen) {
        val wide = with(density) { 300.dp.toPx() }
        val margin = with(density) { 8.dp.toPx() }
        val midX = (handlesNow.start.x + handlesNow.end.x) / 2f
        val x = (midX - wide / 2f).coerceIn(margin, maxOf(margin, vm.windowSize.x - wide - margin))
        val above = minOf(handlesNow.startAnchor.y, handlesNow.endAnchor.y, box.top) -
            with(density) { 58.dp.toPx() }
        val y = if (above > with(density) { 56.dp.toPx() }) {
            above
        } else {
            box.bottom + with(density) { 36.dp.toPx() }
        }
        SelectionToolbar(
            vm,
            Modifier.align(Alignment.TopStart)
                .offset { IntOffset(x.roundToInt(), y.roundToInt()) },
        )
    }
}

/** Over a choice of letters: Cut, Copy, Paste and Select All, as a text field offers. */
@Composable
private fun SelectionToolbar(vm: CanvasViewModel, modifier: Modifier) {
    Row(
        modifier.clip(RoundedCornerShape(12.dp)).background(SheetFill)
            .border(1.dp, Pc.ProEdge, RoundedCornerShape(12.dp))
            // a touch on the bar between its buttons stays on it, as on the text bar
            .pointerInput(Unit) { awaitEachGesture { awaitFirstDown().consume() } }
            .padding(horizontal = 4.dp, vertical = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        for ((label, act) in listOf<Pair<String, () -> Unit>>(
            tr("Cut") to { vm.copyText(cut = true) },
            tr("Copy") to { vm.copyText(cut = false) },
            tr("Paste") to { vm.pasteText() },
            tr("Select All") to { vm.selectAllText() },
        )) {
            Text(
                label, color = SheetInk, fontSize = 15.sp, maxLines = 1,
                modifier = Modifier.clip(RoundedCornerShape(8.dp)).clickable { act() }
                    .padding(horizontal = 12.dp, vertical = 8.dp),
            )
        }
    }
}

/**
 * Whether a touch on the text being edited brings the on-screen keyboard up: not while the style
 * sheet is open, as the sheet has the keyboard's place (its keyboard button swaps them back).
 */
internal fun textTouchBringsKeyboard(styleOpen: Boolean): Boolean = !styleOpen

/** What a touch outside the text box does, once it is let go. */
internal enum class OutsideTextTouch { CANCEL_TYPING, END_EDITING, UNDO, REDO, NONE }

/**
 * A touch outside the text box, [most] fingers at its most, [tapped] let go quickly without
 * moving, [gesturing] two fingers having moved the canvas, and [tapsInRow] single taps outside
 * in a row this one makes: one finger cancels typing only, a second such tap in a row ends the
 * edit keeping the text, two fingers tapped undo and three redo, and a canvas gesture (or a
 * multi-finger touch that was no tap) does nothing more.
 */
internal fun outsideTextTouch(most: Int, tapped: Boolean, gesturing: Boolean, tapsInRow: Int): OutsideTextTouch = when {
    gesturing -> OutsideTextTouch.NONE
    most == 1 && tapped && tapsInRow >= 2 -> OutsideTextTouch.END_EDITING
    most == 1 -> OutsideTextTouch.CANCEL_TYPING
    most == 2 && tapped -> OutsideTextTouch.UNDO
    most >= 3 && tapped -> OutsideTextTouch.REDO
    else -> OutsideTextTouch.NONE
}

/** One step of a two-finger canvas gesture: about [pivot], moved [pan], spread [scale] and
 *  turned [rotation] radians since the step before. */
internal data class TwoFingerStep(val pivot: Offset, val pan: Offset, val scale: Float, val rotation: Float)

/** The step from two fingers at [before] to the same two at [now]; none if either isn't two
 *  fingers or they stand on one spot. */
internal fun twoFingerStep(before: List<Offset>, now: List<Offset>): TwoFingerStep? {
    if (before.size != 2 || now.size != 2) return null
    val was = before[1] - before[0]
    val isNow = now[1] - now[0]
    val spreadWas = was.getDistance()
    val spreadNow = isNow.getDistance()
    if (spreadWas <= 0f || spreadNow <= 0f) return null
    val pivot = (now[0] + now[1]) / 2f
    val pan = pivot - (before[0] + before[1]) / 2f
    // the turn from the old direction to the new, signed
    val rotation = kotlin.math.atan2(
        was.x * isNow.y - was.y * isNow.x,
        was.x * isNow.x + was.y * isNow.y,
    )
    return TwoFingerStep(pivot, pan, spreadNow / spreadWas, rotation)
}

/** Whether two fingers at [now] have moved enough from [start] to be a canvas gesture rather
 *  than a tap: their middle or their spread past [slop], or a turn past about two degrees. */
internal fun twoFingerMoved(start: List<Offset>, now: List<Offset>, slop: Float): Boolean {
    val step = twoFingerStep(start, now) ?: return false
    val spread = (now[1] - now[0]).getDistance() - (start[1] - start[0]).getDistance()
    return step.pan.getDistance() > slop || kotlin.math.abs(spread) > slop ||
        kotlin.math.abs(step.rotation) > 0.035f
}

/**
 * Two fingers moving the canvas while text is being edited, fed each pointer event's changes:
 * once they have moved past [slop] (so a two-finger tap still undoes), each step goes to
 * [apply]; [gesturing] then says the touch was the canvas's, so its lift ends nothing.
 * A finger of the pair lifting or another landing restarts the pair where it stands, with
 * no jump.
 */
internal class TextCanvasGesture(
    private val slop: Float,
    private val apply: (TwoFingerStep) -> Unit,
) {
    var gesturing = false
        private set
    private var ids: List<androidx.compose.ui.input.pointer.PointerId>? = null
    private var start: List<Offset>? = null
    private var prev: List<Offset>? = null

    fun onChanges(changes: List<androidx.compose.ui.input.pointer.PointerInputChange>) {
        val pressed = changes.filter { it.pressed }.sortedBy { it.id.value }
        if (pressed.size < 2) {
            ids = null
            start = null
            prev = null
            return
        }
        val two = pressed.take(2)
        val now = two.map { it.position }
        val nowIds = two.map { it.id }
        if (nowIds != ids) {
            ids = nowIds
            start = now
            prev = now
            return
        }
        if (!gesturing && start?.let { twoFingerMoved(it, now, slop) } == true) gesturing = true
        if (gesturing) prev?.let { twoFingerStep(it, now)?.let(apply) }
        prev = now
    }
}

/**
 * How far up from the window's bottom (pixels) the text bar sits while text is being edited:
 * above a docked keyboard, which reaches [keyboardReach] up; with no docked keyboard — a
 * floating one, a hardware one, or none — just clear of the navigation bar, [navigationBar]
 * tall. The bar shows either way; this only places it.
 */
internal fun textBarBottom(keyboardReach: Int, navigationBar: Int): Int = maxOf(keyboardReach, navigationBar)

/** The taps on the text so far: how many in a row, and when (ms) and where the last was let go. */
private class TextTaps {
    var count = 0
    var lastUp = 0L
    var lastAt = Offset.Zero
}

/**
 * How many taps in a row a tap pressed at [downAt] (ms) at [at] makes, after [before] of them
 * the last of which was let go at [lastUp] at [lastAt]: one more when it comes within [timeout]
 * ms and [reach] pixels of that, else the first again; after three, the next is the first.
 */
internal fun tapsCounted(before: Int, lastUp: Long, lastAt: Offset, downAt: Long, at: Offset, timeout: Long, reach: Float): Int =
    if (before in 1..2 && downAt - lastUp in 0..timeout && (at - lastAt).getDistance() <= reach) before + 1 else 1

/** Less of the window than this share between its bottom and what shows above is a system bar, not a keyboard. */
private const val KEYBOARD_LEAST = 0.15f

/**
 * How far up from the bottom of a window ending at [windowBottom] (screen pixels, [windowHeight]
 * tall) the keyboard reaches, what shows of the screen ending at [visibleBottom]: none while that
 * gap is only a system bar's.
 */
internal fun keyboardReach(windowBottom: Int, visibleBottom: Int, windowHeight: Int): Int {
    val reach = windowBottom - visibleBottom
    return if (reach > windowHeight * KEYBOARD_LEAST) reach else 0
}

/**
 * How far up from the window's bottom the on-screen keyboard reaches, pixels (0 while it is put
 * away). Android 11 on says so itself. Before that a window that stays as it is under the keyboard,
 * as ours does, is told nothing of it (the bar never showed): there a strip of a window that does
 * make room for the keyboard, too narrow to see or touch, is measured instead.
 */
@Composable
private fun rememberKeyboardReach(): Int {
    val ime = WindowInsets.ime.getBottom(androidx.compose.ui.platform.LocalDensity.current)
    if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.R) return ime
    val view = androidx.compose.ui.platform.LocalView.current
    var reach by remember { mutableIntStateOf(0) }
    androidx.compose.runtime.DisposableEffect(view) {
        val strip = android.view.View(view.context)
        val popup = android.widget.PopupWindow(strip, 0, android.view.ViewGroup.LayoutParams.MATCH_PARENT).apply {
            softInputMode = android.view.WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE
            inputMethodMode = android.widget.PopupWindow.INPUT_METHOD_NEEDED
            isTouchable = false
        }
        val frame = android.graphics.Rect()
        val at = IntArray(2)
        val measure = android.view.ViewTreeObserver.OnGlobalLayoutListener {
            strip.getWindowVisibleDisplayFrame(frame)
            val root = view.rootView
            root.getLocationOnScreen(at)
            reach = keyboardReach(at[1] + root.height, frame.bottom, root.height)
        }
        strip.viewTreeObserver.addOnGlobalLayoutListener(measure)
        // once the window is there to hang it from
        val show = Runnable { runCatching { popup.showAtLocation(view, android.view.Gravity.NO_GRAVITY, 0, 0) } }
        view.post(show)
        onDispose {
            view.removeCallbacks(show)
            strip.viewTreeObserver.removeOnGlobalLayoutListener(measure)
            popup.dismiss()
        }
    }
    return maxOf(ime, reach)
}

/**
 * A stroke on a text layer: it takes paint once rasterized, or its text is edited instead. On a
 * smart layer likewise, without the editing: rasterizing lets go of the picture kept whole.
 */
@Composable
fun RasterizePrompt(vm: CanvasViewModel) {
    val smart = vm.currentIsSmart()
    Alert(
        if (vm.askRasterize) Unit else null,
        title = { if (smart) tr("Rasterize this smart layer?") else tr("Rasterize this text layer?") },
        message = {
            if (smart) {
                tr("Its picture won't be kept whole afterwards; you can paint on it.")
            } else {
                tr("Its text can't be edited afterwards; you can paint on it.")
            }
        },
        action = if (smart) tr("Rasterize") else tr("Edit Text"),
        destructive = false,
        extra = if (smart) null else tr("Rasterize"),
        onExtra = {
            vm.askRasterize = false
            vm.layers.firstOrNull { it.current }?.let(vm::rasterize)
        },
        onCancel = { vm.askRasterize = false },
        onAction = {
            vm.askRasterize = false
            if (smart) {
                vm.layers.firstOrNull { it.current }?.let(vm::rasterize)
            } else {
                vm.layers.firstOrNull { it.current }?.let(vm::editText)
            }
        },
    )
}

/** The selection handles as they stand in the window: each handle's centre, and the caret
 *  end it hangs from (the start of the choice, then its end). */
internal class SelectionHandles(
    val start: Offset,
    val end: Offset,
    val startAnchor: Offset,
    val endAnchor: Offset,
)

/** The caret before character [index] of the text being edited, its two ends in the
 *  window: the top (vertical text: the right) end first. */
private fun caretEnds(vm: CanvasViewModel, info: TextInfo, index: Int): Pair<Offset, Offset>? {
    val caret = TextRenderer.caret(info, index) ?: return null
    return if (caret.size == 4) {
        vm.textToWindow(Offset(caret[0], caret[1])) to vm.textToWindow(Offset(caret[2], caret[3]))
    } else {
        vm.textToWindow(Offset(caret[0], caret[1])) to vm.textToWindow(Offset(caret[0], caret[2]))
    }
}

/**
 * Where the selection handles stand for the choice now made in the text being edited,
 * [offset] pixels clear of the caret ends they belong to: below them in horizontal
 * text, out to the sides of the column in vertical text, as a text field's handles
 * stand. None while only a caret stands (nothing chosen).
 */
private fun selectionHandles(vm: CanvasViewModel, info: TextInfo, offset: Float): SelectionHandles? {
    val selection = vm.textField.selection
    val length = info.text.length
    val start = selection.min.coerceIn(0, length)
    val end = selection.max.coerceIn(0, length)
    if (start == end) return null
    val startEnds = caretEnds(vm, info, start) ?: return null
    val endEnds = caretEnds(vm, info, end) ?: return null
    return if (info.vertical) {
        SelectionHandles(
            start = startEnds.first + Offset(offset, 0f),
            end = endEnds.second - Offset(offset, 0f),
            startAnchor = startEnds.first,
            endAnchor = endEnds.second,
        )
    } else {
        SelectionHandles(
            start = Offset(startEnds.first.x, startEnds.second.y + offset),
            end = Offset(endEnds.first.x, endEnds.second.y + offset),
            startAnchor = Offset(startEnds.first.x, startEnds.second.y),
            endAnchor = Offset(endEnds.first.x, endEnds.second.y),
        )
    }
}

/** The text's box in the window, as the smallest upright rectangle around it. */
private fun windowBox(vm: CanvasViewModel, info: TextInfo): androidx.compose.ui.geometry.Rect {
    val b = TextRenderer.bounds(info)
    val corners = listOf(Offset(b.left, b.top), Offset(b.right, b.top), Offset(b.right, b.bottom), Offset(b.left, b.bottom)).map(vm::textToWindow)
    return androidx.compose.ui.geometry.Rect(corners.minOf { it.x }, corners.minOf { it.y }, corners.maxOf { it.x }, corners.maxOf { it.y })
}

/** The text's box: a thin blue line around where it is drawn, a dot at the middle of each
 *  side (dragged, its width), the blinking caret where typing goes, and the selection
 *  handles at the ends of what is chosen. */
@Composable
private fun TextBox(vm: CanvasViewModel, info: TextInfo, handles: SelectionHandles?) {
    // the box's own corners, turned with the text as a PSD layer's may be, then through
    // the text's own space onto the canvas (as a transform left it) and the view
    val corners = remember(info) { TextRenderer.corners(info) }.map(vm::textToWindow)
    val selection = vm.textField.selection
    val length = info.text.length
    val (start, end) = selection.min.coerceIn(0, length) to selection.max.coerceIn(0, length)
    // the caret at each end, and the chosen letters ringed (the core's, on the canvas)
    val caretStart = remember(info, start) { TextRenderer.caret(info, start) }
    val caretEnd = remember(info, end) { TextRenderer.caret(info, end) }
    val chosen = remember(info, start, end) {
        if (start == end) null
        else TextRenderer.chosen(info, start, end, BoxLine.toArgb())?.let(::ringBitmap)
    }
    // the caret blinks as a text field's does, horizontal or vertical, starting lit
    // whenever it moves or the text changes; a choice's ends stand steady
    var caretOn by remember { mutableStateOf(true) }
    LaunchedEffect(start, end, info.text) {
        caretOn = true
        while (true) {
            delay(CaretBlinkMs)
            caretOn = !caretOn
        }
    }
    Canvas(Modifier.fillMaxSize()) {
        val path = Path().apply {
            moveTo(corners[0].x, corners[0].y)
            corners.drop(1).forEach { lineTo(it.x, it.y) }
            close()
        }
        // turned text keeps its own orientation; the canvas round its box dims a
        // little so the boundary reads against the artwork (user's boundary rule)
        if (info.rotation != 0f) {
            val veil = Path().apply {
                fillType = androidx.compose.ui.graphics.PathFillType.EvenOdd
                addRect(androidx.compose.ui.geometry.Rect(0f, 0f, size.width, size.height))
                addPath(path)
            }
            drawPath(veil, Color(0x2E000000))
        }
        drawPath(path, BoxOutline, style = Stroke(1.dp.toPx()))
        for (side in listOf(corners[0] + (corners[3] - corners[0]) / 2f, corners[1] + (corners[2] - corners[1]) / 2f)) {
            drawCircle(BoxOutline, SideDot.toPx() / 2f, side)
        }
        // the caret, or the selected letters ringed in blue with a handle at each end (the text as
        // the core lays it out; a vertical caret runs across its column, right end to left)
        val m = vm.viewMatrix
        val t = vm.textMatrix
        // the text's own space onto the canvas (turned and scaled as a transform left it), then the view
        val toWindow = android.graphics.Matrix().apply {
            setValues(floatArrayOf(m[0], m[2], m[4], m[1], m[3], m[5], 0f, 0f, 1f))
            preConcat(android.graphics.Matrix().apply { setValues(floatArrayOf(t[0], t[2], t[4], t[1], t[3], t[5], 0f, 0f, 1f)) })
        }
        fun ends(caret: FloatArray?): Pair<Offset, Offset>? = caret?.let {
            if (it.size == 4) vm.textToWindow(Offset(it[0], it[1])) to vm.textToWindow(Offset(it[2], it[3]))
            else vm.textToWindow(Offset(it[0], it[1])) to vm.textToWindow(Offset(it[0], it[2]))
        }
        if (start == end) {
            if (caretOn) {
                val (top, bottom) = ends(caretStart) ?: return@Canvas
                drawLine(BoxLine, top, bottom, 2.dp.toPx())
            }
            return@Canvas
        }
        chosen?.let { (bitmap, x, y) ->
            drawIntoCanvas { c ->
                val canvas = c.nativeCanvas
                canvas.save()
                canvas.concat(toWindow)
                canvas.drawBitmap(bitmap, x, y, android.graphics.Paint(android.graphics.Paint.FILTER_BITMAP_FLAG))
                canvas.restore()
            }
        }
        val startEnds = ends(caretStart) ?: return@Canvas
        val endEnds = ends(caretEnd) ?: return@Canvas
        drawLine(BoxLine, startEnds.first, startEnds.second, 2.dp.toPx())
        drawLine(BoxLine, endEnds.first, endEnds.second, 2.dp.toPx())
        // the handles: a stem from each caret end to a ringed disc clear of the letters,
        // dragged to move that end of the choice
        handles?.let { h ->
            for ((centre, anchor) in listOf(h.start to h.startAnchor, h.end to h.endAnchor)) {
                drawLine(BoxLine, anchor, centre, 2.dp.toPx())
                drawCircle(BoxLine, HandleRadius.toPx(), centre)
                drawCircle(Color.White, HandleRadius.toPx(), centre, style = Stroke(2.dp.toPx()))
            }
        }
    }
}

/**
 * The chosen letters' picture as a bitmap and where it goes; none when it can't be made (not as
 * many pixels as it says, or no memory for it): the letters then show without their ring.
 */
private fun ringBitmap(p: io.github.artcraftandroid.procraft.core.TextPicture): Triple<android.graphics.Bitmap, Float, Float>? {
    if (!picturePixelsFit(p.width.toLong(), p.height.toLong(), p.rgba.size)) return null
    return runCatching {
        val bitmap = android.graphics.Bitmap.createBitmap(p.width.toInt(), p.height.toInt(), android.graphics.Bitmap.Config.ARGB_8888)
        bitmap.copyPixelsFromBuffer(java.nio.ByteBuffer.wrap(p.rgba))
        Triple(bitmap, p.x.toFloat(), p.y.toFloat())
    }.getOrNull()
}

/** Whether a picture [width] × [height] can be a bitmap with [bytes] as its pixels (four bytes each). */
internal fun picturePixelsFit(width: Long, height: Long, bytes: Int): Boolean =
    width in 1L..Int.MAX_VALUE.toLong() && height in 1L..Int.MAX_VALUE.toLong() && bytes % 4 == 0 && width * height == bytes / 4L

/**
 * While text is being edited: the text style button, big and on the left where it is found at
 * once (font, size, colour, stroke, shadow, glow for the letters chosen), and a hint beside it.
 * Above a docked keyboard, else at the window's bottom (see [textBarBottom]).
 */
@Composable
private fun TextBar(vm: CanvasViewModel) {
    Row(
        Modifier.fillMaxWidth().height(52.dp).background(KeyboardBar)
            // a touch on the bar between its controls stays on it: it neither cancels typing
            // nor ends the editing, as a tap on the canvas outside the text box would
            .pointerInput(Unit) { awaitEachGesture { awaitFirstDown().consume() } }
            .padding(horizontal = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(
            Modifier.clip(CircleShape).background(Pc.Accent).clickable { vm.openTextStyle() }.padding(horizontal = 16.dp, vertical = 9.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text("Aa", color = Color.White, fontSize = 17.sp, fontWeight = FontWeight.Bold)
            Spacer(Modifier.width(8.dp))
            Text(tr("Text style"), color = Color.White, fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
        }
        Spacer(Modifier.width(12.dp))
        Text(
            tr(if (vm.textMoveMode) "Drag the text to move it" else "Select text, then style it"),
            color = SheetInk, fontSize = 14.sp, maxLines = 1, modifier = Modifier.weight(1f),
        )
        // put the keyboard away and move the text by dragging it; tap again to type
        Row(
            Modifier.clip(CircleShape).background(if (vm.textMoveMode) Pc.Accent else SheetCapsule)
                .clickable {
                    vm.textMoveMode = !vm.textMoveMode
                    vm.textKeyboard = !vm.textMoveMode
                }
                .padding(horizontal = 16.dp, vertical = 9.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                tr(if (vm.textMoveMode) "Keyboard" else "Move"),
                color = if (vm.textMoveMode) Color.White else CapsuleInk,
                fontSize = 16.sp, fontWeight = FontWeight.SemiBold, maxLines = 1,
            )
        }
    }
}

/**
 * The style sheet in the keyboard's place: a bar (the keyboard back, cut, copy and paste, import
 * a font, Cancel, Done); then Typeface (fonts and styles, each name in its own face) or Design
 * (size, spacing, opacity, and the attributes), switched at the bottom.
 */
@Composable
private fun TextStyleSheet(vm: CanvasViewModel, info: TextInfo) {
    var page by remember { mutableIntStateOf(0) }
    val sheetWide = androidx.compose.ui.platform.LocalConfiguration.current.screenWidthDp.dp >= WIDE_SHEET
    val importFont = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        if (uris.isNotEmpty()) vm.importFonts(uris)
    }
    // wide, the cards end 33 above the bottom
    Column(
        Modifier.fillMaxWidth().height(if (sheetWide) 521.dp else 561.dp).background(SheetFill)
            // a touch on the sheet between its controls stays in it: it doesn't end the editing
            .pointerInput(Unit) { awaitEachGesture { awaitFirstDown().consume() } },
    ) {
        Row(Modifier.fillMaxWidth().height(62.dp).background(SheetBar).padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            SheetIcon(PcIcons.Keyboard, tr("Keyboard"), Modifier.size(44.dp).clip(CircleShape).background(KeyboardDisc), 40.dp) { vm.textStyleOpen = false }
            Spacer(Modifier.width(13.dp))
            Row(Modifier.height(40.dp).clip(RoundedCornerShape(12.dp)).background(SheetCapsule)) {
                SheetIcon(PcIcons.TextCut, tr("Cut"), Modifier.size(41.dp, 40.dp), 40.dp) { vm.copyText(cut = true) }
                Spacer(Modifier.width(7.dp))
                SheetIcon(PcIcons.TextCopy, tr("Copy"), Modifier.size(41.dp, 40.dp), 40.dp) { vm.copyText(cut = false) }
                Spacer(Modifier.width(7.dp))
                SheetIcon(PcIcons.TextPaste, tr("Paste"), Modifier.size(41.dp, 40.dp), 40.dp) { vm.pasteText() }
            }
            Spacer(Modifier.weight(1f))
            Row(Modifier.height(43.dp).clip(CircleShape).background(SheetCapsule), verticalAlignment = Alignment.CenterVertically) {
                Text(
                    tr("Import"), color = CapsuleInk, fontSize = 15.sp,
                    modifier = Modifier.clickable { importFont.launch(arrayOf("font/ttf", "font/otf", "font/sfnt", "font/collection", "application/font-sfnt", "application/x-font-ttf", "application/x-font-otf", "application/octet-stream")) }.padding(horizontal = 14.dp),
                )
                Text(tr("Cancel"), color = CapsuleInk, fontSize = 15.sp, modifier = Modifier.clickable { vm.cancelTextStyle() }.padding(horizontal = 14.dp))
            }
            Spacer(Modifier.width(13.dp))
            Box(Modifier.size(44.dp, 45.dp).clip(CircleShape).background(DoneBlue).clickable { vm.endText(true) }, contentAlignment = Alignment.Center) {
                Icon(PcIcons.DoneTick, contentDescription = tr("Done"), tint = Color.White, modifier = Modifier.requiredSize(40.dp))
            }
        }
        // wide (landscape), the four cards side by side; narrow, Typeface or Design, switched below
        BoxWithConstraints(Modifier.fillMaxWidth().weight(1f)) {
            val wide = maxWidth >= WIDE_SHEET
            Row(Modifier.fillMaxSize().padding(horizontal = 10.dp)) {
                if (wide) {
                    FontCard(vm, info, Modifier.weight(263.5f))
                    Spacer(Modifier.width(2.dp))
                    StyleCard(vm, info, Modifier.weight(184.5f))
                    Spacer(Modifier.width(5.dp))
                    DesignCard(vm, info, Modifier.weight(328f))
                    Spacer(Modifier.width(5.dp))
                    AttributesCard(vm, info, Modifier.weight(325f), wide = true)
                } else if (page == 0) {
                    FontCard(vm, info, Modifier.weight(424.5f))
                    Spacer(Modifier.width(2.dp))
                    StyleCard(vm, info, Modifier.weight(297.5f))
                } else if (page == 1) {
                    DesignCard(vm, info, Modifier.weight(584f))
                    Spacer(Modifier.width(5.dp))
                    AttributesCard(vm, info, Modifier.weight(135f), wide = false)
                } else {
                    EffectsCard(vm, info, Modifier.weight(1f))
                }
            }
        }
        if (sheetWide) Spacer(Modifier.height(33.dp))
        // Typeface | Design, when the cards don't all fit
        if (!sheetWide) Box(Modifier.fillMaxWidth().height(81.dp).background(SheetFill)) {
            Row(
                Modifier.align(Alignment.TopCenter).padding(top = 11.dp).height(34.dp).clip(CircleShape).background(SegmentTrack).padding(2.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                for ((i, label) in listOf(tr("Typeface"), tr("Design"), tr("Effects")).withIndex()) {
                    Box(
                        Modifier.width(118.dp).height(30.dp).clip(CircleShape).background(if (i == page) Pc.Accent else Color.Transparent).clickable { page = i },
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(label, color = if (i == page) Color.White else CapsuleInk, fontSize = 13.sp)
                    }
                }
            }
        }
    }
}

/** Below this width the sheet shows its cards in two pages. */
private val WIDE_SHEET = 900.dp

/** The look the style sheet shows: the letters chosen's, else the text's own. */
private fun shownLook(vm: CanvasViewModel, info: TextInfo): TextRunInfo = vm.textLook ?: TextRunInfo(
    len = 0u, font = info.font, style = info.style, size = info.size, kerning = info.kerning, tracking = info.tracking,
    baseline = info.baseline, opacity = info.opacity, underline = info.underline, outline = info.outline,
    strikethrough = info.strikethrough, allCaps = info.allCaps, vertical = info.vertical, effects = info.effects,
    r = info.r, g = info.g, b = info.b,
)

/** The core style nearest a face's weight and slant (its list runs Thin to Black Italic). */
private fun coreStyleName(weight: Int, italic: Boolean): String =
    TextRenderer.styles.minWithOrNull(
        compareBy({ if (it.italic == italic) 0 else 1 }, { kotlin.math.abs(it.weight - weight) }),
    )?.name ?: "Regular"

@Composable
private fun FontCard(vm: CanvasViewModel, info: TextInfo, modifier: Modifier) {
    val look = shownLook(vm, info)
    // a font the list has no row for (a system face a PSD matched, or a
    // missing font whose name is kept) still stands at the top chosen, so
    // the sheet never shows only the style selected and no font
    val listed = TextRenderer.groups()
    val groups = if (look.font.isNotEmpty() && listed.none { group ->
            group.members.any { it.family == look.font } || (group.members.isEmpty() && group.family == look.font)
        }
    ) {
        listOf(TextRenderer.Group(look.font, emptyList(), look.font)) + listed
    } else {
        listed
    }
    // Font and Style are one card split by a line: square where they meet
    Card(tr("Font"), modifier, RoundedCornerShape(topStart = CardCorner, bottomStart = CardCorner)) {
        val dragState = rememberLazyListState()
        // bring the chosen font into view, not left below the fold
        LaunchedEffect(look.font, groups.size) {
            val at = groups.indexOfFirst { group ->
                group.members.any { it.family == look.font } || (group.members.isEmpty() && group.family == look.font)
            }
            if (at > 0) dragState.scrollToItem(at)
        }
        LazyColumn(
            Modifier.dragScroll(dragState).padding(start = 10.dp, end = 17.dp), contentPadding = PaddingValues(top = 6.dp), verticalArrangement = Arrangement.spacedBy(9.dp),
            state = dragState,
            flingBehavior = rememberScrollFling(),
            overscrollEffect = rememberScrollEdges(),
        ) {
            items(groups) { group ->
                // one row a family: its faces stand in the style list beside it, and
                // choosing the family takes the face nearest the style in use
                val chosen = group.members.any { it.family == look.font } ||
                    (group.members.isEmpty() && group.family == look.font)
                val face = group.members.minByOrNull {
                    kotlin.math.abs(it.weight - styleNamed(TextRenderer.styles, look.style).weight)
                }?.family ?: group.family
                Cell(group.name, chosen, TextRenderer.typeface(face, TextRenderer.regular.name)) {
                    vm.restyleText(TextStyleChange.Font(face))
                    group.members.firstOrNull { it.family == face }?.let { member ->
                        vm.restyleText(TextStyleChange.Style(coreStyleName(member.weight, member.italic)))
                    }
                }
            }
        }
    }
}

@Composable
private fun StyleCard(vm: CanvasViewModel, info: TextInfo, modifier: Modifier) {
    val look = shownLook(vm, info)
    Card(tr("Style"), modifier, RoundedCornerShape(topEnd = CardCorner, bottomEnd = CardCorner)) {
        val dragState = rememberLazyListState()
        LazyColumn(
            Modifier.dragScroll(dragState).padding(start = 10.dp, end = 17.dp), contentPadding = PaddingValues(top = 6.dp), verticalArrangement = Arrangement.spacedBy(9.dp),
            state = dragState,
            flingBehavior = rememberScrollFling(),
            overscrollEffect = rememberScrollEdges(),
        ) {
            val group = TextRenderer.groupOf(look.font)
            if (group != null) {
                // an imported family's own faces: Bold, ExtraLight, Heavy… each its file
                items(group.members) { member ->
                    Cell(
                        member.style, member.family == look.font,
                        TextRenderer.typeface(member.family, coreStyleName(member.weight, member.italic)),
                    ) {
                        vm.restyleText(TextStyleChange.Font(member.family))
                        vm.restyleText(TextStyleChange.Style(coreStyleName(member.weight, member.italic)))
                    }
                }
            } else {
                items(TextRenderer.styles) { st ->
                    Cell(st.name, st.name == look.style, TextRenderer.typeface(look.font, st.name)) { vm.restyleText(TextStyleChange.Style(st.name)) }
                }
            }
        }
    }
}

@Composable
private fun DesignCard(vm: CanvasViewModel, info: TextInfo, modifier: Modifier) {
    val dpi = vm.canvasDpi()
    val pt = { px: Float -> px * 72f / dpi }
    val px = { points: Double -> (points * dpi / 72.0).toFloat() }
    // the letters chosen's, but the leading the whole text's
    val look = shownLook(vm, info)
    Card(tr("Design"), modifier) {
        // its rows scroll in a sheet shorter than they are (a phone on its side: Baseline and Opacity out of reach)
        Column(Modifier.weight(1f, fill = false).padding(horizontal = 4.dp).kineticVerticalScroll(rememberScrollState())) {
            DesignRow(
                tr("Size"), sizeToSlider(look.size), "%.1fpt".format(pt(look.size)), fromMiddle = false,
                numeric = NumericSpec(pt(look.size).toDouble(), pt(1f).toDouble(), pt(2000f).toDouble(), 1, "pt") {
                    vm.restyleText(TextStyleChange.Size(px(it)))
                },
            ) { v -> vm.restyleText(TextStyleChange.Size(sliderToSize(v))) }
            ColourRow(vm, tr("Text colour"), look.r, look.g, look.b) { r, g, b ->
                vm.restyleText(TextStyleChange.Colour(r, g, b))
            }
            // kerning and tracking in Photoshop's thousandths of an em, as a PSD
            // carries them (35 there is 35 here, not a percent of a percent)
            DesignRow(
                tr("Kerning"), look.kerning / 2f + 0.5f, "%d".format((look.kerning * 1200f).roundToInt()),
                numeric = NumericSpec((look.kerning * 1200f).toDouble(), -1200.0, 1200.0, 0, "") {
                    vm.restyleText(TextStyleChange.Kerning((it / 1200.0).toFloat()))
                },
            ) { v -> vm.restyleText(TextStyleChange.Kerning(v * 2f - 1f)) }
            DesignRow(
                tr("Tracking"), look.tracking / 2f + 0.5f, "%d".format((look.tracking * 1200f).roundToInt()),
                numeric = NumericSpec((look.tracking * 1200f).toDouble(), -1200.0, 1200.0, 0, "") {
                    vm.restyleText(TextStyleChange.Tracking((it / 1200.0).toFloat()))
                },
            ) { v -> vm.restyleText(TextStyleChange.Tracking(v * 2f - 1f)) }
            // leading as Photoshop shows it: the whole line pitch, the font's
            // 1.2em plus the extra kept here (a PSD's 101.5 on 97 type, not the
            // negative extra alone)
            DesignRow(
                tr("Leading"), info.leading / 2f + 0.5f, tr("{0}pt", wholePoints(pt((1.2f + info.leading) * info.size))),
                numeric = NumericSpec(pt((1.2f + info.leading) * info.size).toDouble(), pt(0.2f * info.size).toDouble(), pt(2.2f * info.size).toDouble(), 1, "pt") {
                    vm.changeText { t -> t.copy(leading = px(it) / info.size - 1.2f) }
                },
            ) { v -> vm.changeText { it.copy(leading = v * 2f - 1f) } }
            DesignRow(
                tr("Baseline"), look.baseline / 2f + 0.5f, tr("{0}pt", wholePoints(pt(look.baseline * look.size))),
                numeric = NumericSpec(pt(look.baseline * look.size).toDouble(), -pt(look.size).toDouble(), pt(look.size).toDouble(), 1, "pt") {
                    vm.restyleText(TextStyleChange.Baseline(px(it) / look.size))
                },
            ) { v -> vm.restyleText(TextStyleChange.Baseline(v * 2f - 1f)) }
            DesignRow(tr("Opacity"), look.opacity, "%.1f%%".format(look.opacity * 100f), fromMiddle = false) { v -> vm.restyleText(TextStyleChange.Opacity(v)) }
            DesignRow(
                tr("Horizontal scale"), (look.effects.scaleX - 0.1f) / 3.9f, "%.0f%%".format(look.effects.scaleX * 100f), fromMiddle = false,
                numeric = NumericSpec((look.effects.scaleX * 100f).toDouble(), 10.0, 400.0, 0, "%") {
                    vm.restyleText(TextStyleChange.ScaleX((it / 100.0).toFloat()))
                },
            ) { v -> vm.restyleText(TextStyleChange.ScaleX(0.1f + v * 3.9f)) }
            DesignRow(
                tr("Vertical scale"), (look.effects.scaleY - 0.1f) / 3.9f, "%.0f%%".format(look.effects.scaleY * 100f), fromMiddle = false,
                numeric = NumericSpec((look.effects.scaleY * 100f).toDouble(), 10.0, 400.0, 0, "%") {
                    vm.restyleText(TextStyleChange.ScaleY((it / 100.0).toFloat()))
                },
            ) { v -> vm.restyleText(TextStyleChange.ScaleY(0.1f + v * 3.9f)) }
            // wide, the effects follow in the same card; narrow, they have their own page
            if (androidx.compose.ui.platform.LocalConfiguration.current.screenWidthDp.dp >= WIDE_SHEET) {
                EffectsContent(vm, info)
            }
        }
    }
}

/** How a design row's value is typed: its number, range, places, unit, and what a number does. */
internal class NumericSpec(
    val value: Double,
    val min: Double,
    val max: Double,
    val decimals: Int,
    val unit: String,
    val onNumeric: (Double) -> Unit,
)

/** A colour of the letters chosen: its swatch, a tap picks another. */
@Composable
internal fun ColourRow(vm: CanvasViewModel, label: String, r: Float, g: Float, b: Float, onPick: (Float, Float, Float) -> Unit) {
    var picking by remember { mutableStateOf(false) }
    Row(
        Modifier.fillMaxWidth().height(48.dp).padding(horizontal = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, color = SheetInk, fontSize = 15.sp, modifier = Modifier.weight(1f))
        Text(
            "#%02X%02X%02X".format((r.coerceIn(0f, 1f) * 255).roundToInt(), (g.coerceIn(0f, 1f) * 255).roundToInt(), (b.coerceIn(0f, 1f) * 255).roundToInt()),
            color = CapsuleInk, fontSize = 14.sp, maxLines = 1, modifier = Modifier.padding(end = 10.dp),
        )
        Box(
            Modifier.size(44.dp, 30.dp).clip(RoundedCornerShape(8.dp))
                .background(Color(r.coerceIn(0f, 1f), g.coerceIn(0f, 1f), b.coerceIn(0f, 1f)))
                .clickable { picking = true },
        )
    }
    if (picking) {
        ColourPickDialog(vm, label, r, g, b, onPick) { picking = false }
    }
}

/**
 * Picking a colour: the app's own colour panel in its compact form (disc, classic, harmony,
 * values and palettes, with the hex row), a little smaller than the panel itself, as every
 * effect's colour row opens it. The colour applies as it is picked, so the effect previews
 * live; Cancel puts the opening colour back.
 */
@Composable
internal fun ColourPickDialog(
    vm: CanvasViewModel,
    title: String,
    r: Float,
    g: Float,
    b: Float,
    onPick: (Float, Float, Float) -> Unit,
    onDismiss: () -> Unit,
) {
    val opening = remember {
        ((r.coerceIn(0f, 1f) * 255).roundToInt() shl 16) or
            ((g.coerceIn(0f, 1f) * 255).roundToInt() shl 8) or
            (b.coerceIn(0f, 1f) * 255).roundToInt()
    }
    val held = remember {
        HeldColor(opening) { rgb ->
            onPick(((rgb shr 16) and 0xFF) / 255f, ((rgb shr 8) and 0xFF) / 255f, (rgb and 0xFF) / 255f)
        }
    }
    androidx.compose.ui.window.Dialog(onDismissRequest = onDismiss) {
        Column(
            Modifier.width(292.dp).clip(RoundedCornerShape(20.dp)).background(CardFill).padding(16.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Text(title, color = SheetInk, fontSize = 17.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
                Box(
                    Modifier.size(44.dp, 30.dp).clip(RoundedCornerShape(8.dp))
                        .background(CanvasSpace.color(held.rgb())),
                )
            }
            Spacer(Modifier.height(10.dp))
            CompactColors(vm, held, arrowX = 130.dp, side = ArrowSide.NONE)
            Row(Modifier.fillMaxWidth().padding(top = 12.dp), horizontalArrangement = Arrangement.End) {
                Text(
                    tr("Cancel"), color = SheetInk, fontSize = 16.sp,
                    modifier = Modifier.clickable {
                        onPick(r, g, b)
                        onDismiss()
                    }.padding(10.dp),
                )
                Spacer(Modifier.width(8.dp))
                Box(
                    Modifier.clip(CircleShape).background(Pc.Accent).clickable { onDismiss() }
                        .padding(horizontal = 20.dp, vertical = 10.dp),
                ) {
                    Text(tr("Confirm"), color = Color.White, fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
                }
            }
        }
    }
}

/** The effects page (narrow): stroke, shadow and glow for the letters chosen. */
@Composable
private fun EffectsCard(vm: CanvasViewModel, info: TextInfo, modifier: Modifier) {
    Card(tr("Effects"), modifier) {
        Column(Modifier.padding(horizontal = 4.dp).kineticVerticalScroll(rememberScrollState())) {
            EffectsContent(vm, info)
        }
    }
}

/**
 * Stroke (width and colour, drawn behind the fill so both show), drop shadow (opacity, offset,
 * blur, colour) and outer glow (strength, radius, colour), for the letters chosen.
 */
@Composable
private fun EffectsContent(vm: CanvasViewModel, info: TextInfo) {
    val look = shownLook(vm, info)
    val e: TextEffectsInfo = look.effects
    Text(tr("Stroke"), color = SheetInk, fontSize = 16.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(start = 16.dp, top = 14.dp, bottom = 2.dp))
    DesignRow(
        tr("Stroke width"), e.strokeWidth / 50f, "%.0fpx".format(e.strokeWidth), fromMiddle = false,
        numeric = NumericSpec(e.strokeWidth.toDouble(), 0.0, 500.0, 0, "px") {
            vm.restyleText(TextStyleChange.StrokeWidth(it.toFloat()))
        },
    ) { v -> vm.restyleText(TextStyleChange.StrokeWidth(v * 50f)) }
    ColourRow(vm, tr("Stroke colour"), e.strokeR, e.strokeG, e.strokeB) { r, g, b ->
        vm.restyleText(TextStyleChange.StrokeColour(r, g, b))
    }
    Text(tr("Shadow"), color = SheetInk, fontSize = 16.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(start = 16.dp, top = 14.dp, bottom = 2.dp))
    DesignRow(tr("Shadow opacity"), e.shadowOpacity, "%.0f%%".format(e.shadowOpacity * 100f), fromMiddle = false) { v ->
        vm.restyleText(TextStyleChange.ShadowOpacity(v))
    }
    DesignRow(
        tr("Shadow offset X"), e.shadowDx / 200f + 0.5f, "%.0fpx".format(e.shadowDx),
        numeric = NumericSpec(e.shadowDx.toDouble(), -1000.0, 1000.0, 0, "px") {
            vm.restyleText(TextStyleChange.ShadowOffset(it.toFloat(), e.shadowDy))
        },
    ) { v -> vm.restyleText(TextStyleChange.ShadowOffset(v * 200f - 100f, e.shadowDy)) }
    DesignRow(
        tr("Shadow offset Y"), e.shadowDy / 200f + 0.5f, "%.0fpx".format(e.shadowDy),
        numeric = NumericSpec(e.shadowDy.toDouble(), -1000.0, 1000.0, 0, "px") {
            vm.restyleText(TextStyleChange.ShadowOffset(e.shadowDx, it.toFloat()))
        },
    ) { v -> vm.restyleText(TextStyleChange.ShadowOffset(e.shadowDx, v * 200f - 100f)) }
    DesignRow(
        tr("Shadow blur"), e.shadowBlur / 50f, "%.0fpx".format(e.shadowBlur), fromMiddle = false,
        numeric = NumericSpec(e.shadowBlur.toDouble(), 0.0, 500.0, 0, "px") {
            vm.restyleText(TextStyleChange.ShadowBlur(it.toFloat()))
        },
    ) { v -> vm.restyleText(TextStyleChange.ShadowBlur(v * 50f)) }
    ColourRow(vm, tr("Shadow colour"), e.shadowR, e.shadowG, e.shadowB) { r, g, b ->
        vm.restyleText(TextStyleChange.ShadowColour(r, g, b))
    }
    Text(tr("Glow"), color = SheetInk, fontSize = 16.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(start = 16.dp, top = 14.dp, bottom = 2.dp))
    DesignRow(tr("Glow strength"), e.glowOpacity, "%.0f%%".format(e.glowOpacity * 100f), fromMiddle = false) { v ->
        vm.restyleText(TextStyleChange.GlowOpacity(v))
    }
    DesignRow(
        tr("Glow radius"), e.glowRadius / 100f, "%.0fpx".format(e.glowRadius), fromMiddle = false,
        numeric = NumericSpec(e.glowRadius.toDouble(), 0.0, 500.0, 0, "px") {
            vm.restyleText(TextStyleChange.GlowRadius(it.toFloat()))
        },
    ) { v -> vm.restyleText(TextStyleChange.GlowRadius(v * 100f)) }
    ColourRow(vm, tr("Glow colour"), e.glowR, e.glowG, e.glowB) { r, g, b ->
        vm.restyleText(TextStyleChange.GlowColour(r, g, b))
    }
    // OpenType switches for the letters chosen: alternate glyphs and ligatures the
    // font itself carries (a tag the font hasn't simply does nothing). Variation
    // selectors (IVS) typed or pasted after a character need no switch.
    Text(tr("OpenType features"), color = SheetInk, fontSize = 16.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(start = 16.dp, top = 14.dp, bottom = 2.dp))
    val on = e.features.split(",").map { it.trim() }.filter { it.isNotEmpty() }.toSet()
    val tags = listOf(
        "salt" to tr("Stylistic alternates"), "ss01" to tr("Stylistic set 1"),
        "ss02" to tr("Stylistic set 2"), "liga" to tr("Ligatures"),
        "dlig" to tr("Discretionary ligatures"), "frac" to tr("Fractions"),
    )
    for (row in tags.chunked(2)) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 3.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for ((tag, label) in row) {
                val lit = tag in on
                Box(
                    Modifier.weight(1f).clip(RoundedCornerShape(10.dp))
                        .background(if (lit) Color(0xFF2E5FA3) else Color(0xFF232D3D))
                        .clickable {
                            val next = if (lit) on - tag else on + tag
                            vm.restyleText(TextStyleChange.Features(next.joinToString(",")))
                        }
                        .padding(horizontal = 10.dp, vertical = 8.dp),
                ) {
                    Text("$label $tag", color = if (lit) Color.White else SheetInk, fontSize = 13.sp, maxLines = 1)
                }
            }
        }
    }
    Spacer(Modifier.height(16.dp))
}

/**
 * Alignment (the whole text's), then the letters chosen's own: bold, italic, underline,
 * strikethrough, hollow outline, vertical running and all capitals, each labelled so it is
 * found without guessing the icon.
 */
@Composable
private fun AttributesCard(vm: CanvasViewModel, info: TextInfo, modifier: Modifier, wide: Boolean) {
    val aligns = listOf(
        TextAlignment.LEFT to PcIcons.AlignLeft, TextAlignment.CENTER to PcIcons.AlignCenter,
        TextAlignment.RIGHT to PcIcons.AlignRight, TextAlignment.JUSTIFY to PcIcons.AlignJustify,
    )
    val look = shownLook(vm, info)
    // bold and italic from the style's weight and slant, keeping the other
    val face = TextRenderer.styles.firstOrNull { it.name == look.style }
    val bold = (face?.weight ?: 400) >= 700
    val italic = face?.italic == true
    fun styleWith(weight: Int, slant: Boolean) {
        val name = TextRenderer.styles.firstOrNull { it.weight == weight && it.italic == slant }?.name
            ?: TextRenderer.styles.minByOrNull { kotlin.math.abs(it.weight - weight) + if (it.italic == slant) 0 else 1000 }?.name
        if (name != null) vm.restyleText(TextStyleChange.Style(name))
    }
    Card(tr("Attributes"), modifier) {
        // scrolling as Design's rows do
        Column(
            Modifier.weight(1f, fill = false).padding(horizontal = 10.dp, vertical = 6.dp).kineticVerticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            for (row in aligns.chunked(if (wide) 4 else 2)) {
                Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    for ((a, icon) in row) Attribute(icon, a.name, info.align == a, Modifier.weight(1f), 32.dp, 36.dp) { vm.changeText { it.copy(align = a) } }
                }
            }
            AttributeText("B", tr("Bold"), bold, Modifier.fillMaxWidth(), FontWeight.Bold) {
                styleWith(if (bold) 400 else 700, italic)
            }
            AttributeText("I", tr("Italic"), italic, Modifier.fillMaxWidth(), FontWeight.Normal, italic = true) {
                styleWith(face?.weight ?: 400, !italic)
            }
            AttributeText("U", tr("Underline"), look.underline, Modifier.fillMaxWidth(), FontWeight.Normal, underline = true) {
                vm.restyleText(TextStyleChange.Underline(!look.underline))
            }
            AttributeText("S", tr("Strikethrough"), look.strikethrough, Modifier.fillMaxWidth(), FontWeight.Normal, strikethrough = true) {
                vm.restyleText(TextStyleChange.Strikethrough(!look.strikethrough))
            }
            AttributeText("O", tr("Outline"), look.outline, Modifier.fillMaxWidth(), FontWeight.Normal) {
                vm.restyleText(TextStyleChange.Outline(!look.outline))
            }
            AttributeText("TT", tr("All caps"), look.allCaps, Modifier.fillMaxWidth(), FontWeight.Normal) {
                vm.restyleText(TextStyleChange.AllCaps(!look.allCaps))
            }
            AttributeText("↕", tr("Vertical"), look.vertical, Modifier.fillMaxWidth(), FontWeight.Normal) {
                vm.restyleText(TextStyleChange.Vertical(!look.vertical))
            }
        }
    }
}

/** An attribute as a labelled row: its letter, its name, blue when on. */
@Composable
private fun AttributeText(
    letter: String,
    label: String,
    on: Boolean,
    modifier: Modifier,
    weight: FontWeight,
    italic: Boolean = false,
    underline: Boolean = false,
    strikethrough: Boolean = false,
    onClick: () -> Unit,
) {
    Row(
        modifier.height(40.dp).clip(RoundedCornerShape(8.dp)).background(if (on) Pc.Accent else ButtonFill)
            .clickable(onClick = onClick).padding(horizontal = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            letter,
            color = if (on) Color.White else SheetInk,
            fontSize = 17.sp,
            fontWeight = weight,
            fontStyle = if (italic) androidx.compose.ui.text.font.FontStyle.Italic else androidx.compose.ui.text.font.FontStyle.Normal,
            textDecoration = when {
                underline -> androidx.compose.ui.text.style.TextDecoration.Underline
                strikethrough -> androidx.compose.ui.text.style.TextDecoration.LineThrough
                else -> androidx.compose.ui.text.style.TextDecoration.None
            },
            modifier = Modifier.width(34.dp),
        )
        Text(label, color = if (on) Color.White else SheetInk, fontSize = 15.sp, maxLines = 1)
    }
}

@Composable
private fun SheetIcon(icon: ImageVector, label: String, modifier: Modifier, iconSize: Dp, onClick: () -> Unit) {
    Box(modifier.clip(RoundedCornerShape(10.dp)).clickable(onClick = onClick), contentAlignment = Alignment.Center) {
        // drawn in a padded frame, shown [iconSize] across
        Icon(icon, contentDescription = label, tint = CapsuleInk, modifier = Modifier.requiredSize(iconSize))
    }
}

@Composable
private fun Card(title: String, modifier: Modifier, shape: RoundedCornerShape = RoundedCornerShape(CardCorner), content: @Composable ColumnScope.() -> Unit) {
    Column(modifier.fillMaxHeight().clip(shape).background(CardFill)) {
        Text(title, color = SheetInk, fontSize = 17.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(start = 20.dp, top = 16.5.dp, bottom = 9.dp))
        content()
    }
}

/** A font or style: its name drawn in that face, the chosen one a blue cell. */
@Composable
private fun Cell(name: String, selected: Boolean, face: android.graphics.Typeface, onClick: () -> Unit) {
    val family = remember(face) { FontFamily(face) }
    Box(
        Modifier.fillMaxWidth().height(33.dp).background(if (selected) Pc.Accent else Color.Transparent).clickable(onClick = onClick).padding(start = 12.dp),
        contentAlignment = Alignment.CenterStart,
    ) {
        Text(name, color = if (selected) Color.White else SheetInk, fontSize = 15.sp, fontFamily = family, maxLines = 1)
    }
}

/** An attribute's button: its icon, blue when on. */
@Composable
private fun Attribute(icon: ImageVector, label: String, on: Boolean, modifier: Modifier, iconSize: Dp, tall: Dp, onClick: () -> Unit) {
    Box(
        modifier.height(tall).clip(RoundedCornerShape(8.dp)).background(if (on) Pc.Accent else ButtonFill).clickable(onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Icon(icon, contentDescription = label, tint = if (on) Color.White else SheetInk, modifier = Modifier.requiredSize(iconSize))
    }
}

/**
 * A design setting: its name, its value in a pill (a tap types it exactly), and a thin bar
 * under them between − and ＋ step buttons (filled from the left, or a tick in the middle).
 */
@Composable
internal fun DesignRow(
    label: String,
    value: Float,
    shown: String,
    fromMiddle: Boolean = true,
    numeric: NumericSpec? = null,
    onChange: (Float) -> Unit,
) {
    val change by rememberUpdatedState(onChange)
    var typing by remember { mutableStateOf(false) }
    Column(Modifier.fillMaxWidth().height(58.5.dp).padding(horizontal = 10.dp)) {
        Row(Modifier.fillMaxWidth().padding(top = 1.5.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(label, color = SheetInk, fontSize = 15.sp, modifier = Modifier.weight(1f), maxLines = 1)
            Box(
                Modifier.height(24.dp).clip(CircleShape).background(ButtonFill).clickable { typing = true }
                    .padding(horizontal = 10.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(shown, color = SheetInk, fontSize = 13.sp, maxLines = 1)
            }
        }
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            StepButton("−", { change((value - 0.01f).coerceIn(0f, 1f)) }, size = 26.dp, ink = SheetInk, fill = ButtonFill)
            Box(
                Modifier.weight(1f).height(20.dp).padding(horizontal = 4.dp).pointerInput(Unit) {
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
                    }
                }.drawBehind {
                    val y = size.height / 2f
                    val h = 2.dp.toPx()
                    val v = value.coerceIn(0f, 1f)
                    drawRoundRect(DesignTrack, Offset(0f, y - h / 2f), Size(size.width, h), CornerRadius(h / 2f))
                    if (fromMiddle) {
                        drawLine(DesignTick, Offset(size.width / 2f, y - 5.dp.toPx()), Offset(size.width / 2f, y + 5.dp.toPx()), 1.dp.toPx())
                    } else {
                        drawRoundRect(Pc.Accent, Offset(0f, y - h / 2f), Size(size.width * v, h), CornerRadius(h / 2f))
                    }
                    val knob = Size(16.dp.toPx(), 10.dp.toPx())
                    val x = (size.width * v).coerceAtMost(size.width - knob.width / 2f).coerceAtLeast(knob.width / 2f)
                    drawRoundRect(Color.White, Offset(x - knob.width / 2f, y - knob.height / 2f), knob, CornerRadius(knob.height / 2f))
                },
            )
            StepButton("+", { change((value + 0.01f).coerceIn(0f, 1f)) }, size = 26.dp, ink = SheetInk, fill = ButtonFill)
        }
    }
    if (typing) {
        val spec = numeric ?: NumericSpec(
            value = if (fromMiddle) (value * 2f - 1f) * 100.0 else value * 100.0,
            min = if (fromMiddle) -100.0 else 0.0,
            max = 100.0,
            decimals = 0,
            unit = "%",
        ) { typed -> change(if (fromMiddle) ((typed / 100.0 + 1.0) / 2.0).toFloat() else (typed / 100.0).toFloat()) }
        NumberInputDialog(
            title = label,
            initial = spec.value, min = spec.min, max = spec.max,
            decimals = spec.decimals, unit = spec.unit,
            onConfirm = spec.onNumeric,
            onDismiss = { typing = false },
        )
    }
}

/** [points] to the nearest whole one for the sheet to show; 0 for what isn't a number (rounding it would stop the app). */
internal fun wholePoints(points: Float): Int = if (points.isFinite()) points.roundToInt() else 0

/** The size slider runs 1 to 2000 pixels, finer at the small end. */
private fun sliderToSize(v: Float) = 1f + 1999f * v * v

private fun sizeToSlider(size: Float) = kotlin.math.sqrt(((size - 1f) / 1999f).coerceIn(0f, 1f))
