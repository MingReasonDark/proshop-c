package io.github.artcraftandroid.procraft.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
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
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.artcraftandroid.procraft.canvas.CanvasViewModel
import io.github.artcraftandroid.procraft.canvas.Panel
import io.github.artcraftandroid.procraft.core.ToolKind
import io.github.artcraftandroid.procraft.tr

/**
 * The ProShop interface style's chrome (Prefs' Interface style, [Pc.proShop]): a minimal top
 * bar and a floating dock over the canvas, deep-navy frosted glass with a blue accent, as the
 * approved mockups draw them. Every entry of the original top bar lives here or in the dock —
 * Gallery (the wordmark), Undo, Redo, Paint, Erase, Transform, the drawing guide, Layers
 * and Colour on the bar; Brush, Adjustments, Selection, Add text, Layers and Filters in the dock, with Actions,
 * Smudge, Erase, Pen Tool, Transform, Colour and Gallery under its More — each doing exactly what its
 * original button does, holds included. The side bar (size and opacity) stays as it is, in
 * ProShop's colours. Off, none of this shows and the original bars return untouched.
 */

/** A tap target without a ripple, as the bars have. */
private fun Modifier.proTap(enabled: Boolean = true, onClick: () -> Unit): Modifier = composed {
    clickable(remember { MutableInteractionSource() }, indication = null, enabled = enabled, onClick = onClick)
}

/** A tap target that also does [onHold] when held instead, as the original tool buttons do. */
private fun Modifier.proTapOrHold(onClick: () -> Unit, onHold: () -> Unit): Modifier =
    pointerInput(Unit) { detectTapGestures(onLongPress = { onHold() }, onTap = { onClick() }) }

/**
 * The ProShop C wordmark: Pro in white (dark on the light interface), Shop in the accent
 * blue, and the C in the icon brushes' orange-pink-purple-blue gradient.
 */
@Composable
fun ProShopWordmark(fontSize: androidx.compose.ui.unit.TextUnit, modifier: Modifier = Modifier) {
    // The C is its own Text so its gradient spans the letter itself; as a span at the end of
    // "ProShop C" it only ever showed the blue tail of a whole-wordmark gradient.
    Row(modifier, verticalAlignment = Alignment.Bottom) {
        Text(
            buildAnnotatedString {
                withStyle(SpanStyle(color = if (Pc.light) Pc.BarText else Color.White)) { append("Pro") }
                withStyle(SpanStyle(color = Pc.ProAccent)) { append("Shop ") }
            },
            fontSize = fontSize,
            fontWeight = FontWeight.Bold,
            maxLines = 1,
            softWrap = false,
        )
        Text(
            "C",
            style = androidx.compose.ui.text.TextStyle(
                brush = androidx.compose.ui.graphics.Brush.linearGradient(
                    listOf(
                        Color(0xFFF0A868), Color(0xFFE87FA1),
                        Color(0xFF9A7BD8), Color(0xFF5B8DEF),
                    ),
                ),
                fontSize = fontSize,
                fontWeight = FontWeight.ExtraBold,
            ),
            maxLines = 1,
            softWrap = false,
        )
    }
}

/**
 * ProShop's top bar: the wordmark (Gallery) and Undo / Redo on the left; Paint and Erase
 * side by side, the hand, the drawing guide, Layers and the colour on the right. Its buttons [drop] lower, below a cutout
 * over them, its glass up over it — the original bar's arrangement, so panels and fit
 * insets keep their places.
 */
@Composable
fun ProShopTopBar(vm: CanvasViewModel, modifier: Modifier = Modifier, drop: Dp = 0.dp) {
    Row(
        modifier.fillMaxWidth().height(Pc.BarHeight + drop).background(Pc.Bar).keepsItsTouches()
            .padding(top = drop, start = 16.dp, end = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        // the wordmark leaves for the gallery, as the original bar's Gallery does
        Box(Modifier.height(Pc.BarButtonHeight).proTap { vm.closeArtwork() }.padding(end = 6.dp), contentAlignment = Alignment.CenterStart) {
            ProShopWordmark(fontSize = 19.sp)
        }
        ProBarButton(PcIcons.Undo, tr("Undo"), enabled = vm.canUndo) { vm.undoByPerson() }
        ProBarButton(PcIcons.Redo, tr("Redo"), enabled = vm.canRedo) { vm.redoByPerson() }
        Spacer(Modifier.weight(1f))
        ProBarButton(
            if (vm.adjustPencil) PcIcons.BrushPaintedOn else PcIcons.Brush,
            tr("Paint"),
            selected = vm.adjustPencil || (vm.panel == Panel.NONE && vm.tool == ToolKind.PAINT),
            panel = Panel.BRUSHES,
            onHold = { vm.toolHeld(ToolKind.PAINT) },
        ) { vm.toolPressed(ToolKind.PAINT) }
        // the eraser beside the brush, as the original bar has them side by side
        ProBarButton(
            PcIcons.Erase,
            tr("Erase"),
            selected = vm.panel == Panel.NONE && vm.tool == ToolKind.ERASE,
            panel = Panel.BRUSHES,
            onHold = { vm.toolHeld(ToolKind.ERASE) },
        ) { vm.toolPressed(ToolKind.ERASE) }
        // Lasso fill (the leaf): every stroke fills what it goes round, on or off in one tap,
        // the plugin chain brought with it (see CanvasViewModel.toggleLassoFill)
        ProBarButton(PcIcons.Leaf, tr("Lasso fill"), selected = vm.lassoFillOn) { vm.toggleLassoFill() }
        // the hand, as the mockup draws it: drags pan the canvas (Transform is in the dock's More)
        Box(
            Modifier.size(Pc.BarButtonWidth, Pc.BarButtonHeight).proTap { vm.toggleHandTool() }
                .then(if (vm.handTool) Modifier.clip(RoundedCornerShape(10.dp)).background(Pc.ProAccentFill.copy(alpha = 0.3f)) else Modifier),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                PcIcons.Hand,
                contentDescription = tr("Hand"),
                tint = if (vm.handTool) Pc.ProAccent else Pc.BarGlyph,
                modifier = Modifier.requiredSize(30.dp),
            )
        }
        ProBarButton(PcIcons.GuideGrid, tr("Drawing Guide"), selected = vm.guide?.on == true) {
            vm.setGuideOn(vm.guide?.on != true)
        }
        // Layers on the top bar too, beside the colour as the original bar has them; the
        // dock keeps its Layers entry as well, either opens the same panel from its button
        ProBarButton(
            PcIcons.Layers, tr("Layers"),
            selected = vm.panel == Panel.LAYERS,
            panel = Panel.LAYERS,
        ) { vm.toggle(Panel.LAYERS) }
        // the colour, as the original bar's: tapped its panel, held the previous colour,
        // dragged out onto the canvas it fills there
        var colourAt by remember { mutableStateOf<Rect?>(null) }
        Box(
            Modifier.size(Pc.BarButtonWidth, Pc.BarHeight)
                .onGloballyPositioned { colourAt = it.boundsInRoot() }
                .dropSource(vm, onHold = { vm.previousColor() }) {
                    colourAt?.let { PanelAnchors.bounds[Panel.COLOR] = it }
                    vm.toggle(Panel.COLOR)
                },
            contentAlignment = Alignment.Center,
        ) {
            // the colour wheel, as the mockup draws it: a rainbow ring round the colour now
            Box(
                Modifier.size(Pc.ColorDot + 4.dp).clip(CircleShape)
                    .background(
                        androidx.compose.ui.graphics.Brush.sweepGradient(
                            listOf(Color.Red, Color.Yellow, Color.Green, Color.Cyan, Color.Blue, Color.Magenta, Color.Red),
                        ),
                    )
                    .then(if (vm.panel == Panel.COLOR) Modifier.border(2.dp, Pc.ProAccent, CircleShape) else Modifier),
                contentAlignment = Alignment.Center,
            ) {
                Box(Modifier.size(Pc.ColorDot - 9.dp).clip(CircleShape).background(CanvasSpace.color(vm.colorRgb())).border(1.5.dp, Color(0xFF10161F), CircleShape))
            }
        }
    }
}

/** One of ProShop's top bar buttons: its glyph, blue while [selected], dim while not [enabled]. */
@Composable
private fun ProBarButton(
    icon: ImageVector,
    label: String,
    selected: Boolean = false,
    enabled: Boolean = true,
    panel: Panel? = null,
    onHold: (() -> Unit)? = null,
    onClick: () -> Unit,
) {
    var at by remember { mutableStateOf<Rect?>(null) }
    val press = {
        if (panel != null) at?.let { PanelAnchors.bounds[panel] = it }
        onClick()
    }
    val touch = if (onHold != null) Modifier.proTapOrHold(press, onHold) else Modifier.proTap(enabled, press)
    Box(
        Modifier.size(Pc.BarButtonWidth, Pc.BarButtonHeight)
            .onGloballyPositioned { at = it.boundsInRoot() }.then(touch),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            icon,
            contentDescription = label,
            tint = when {
                !enabled -> Pc.Disabled
                selected -> Pc.ProAccent
                else -> Pc.BarGlyph
            },
            modifier = Modifier.requiredSize(30.dp),
        )
    }
}

/** One dock entry: its glyph and word, blue while [selected]. A [wide] glyph (the text
 *  layer's T) is drawn wider than tall, as it is drawn in the layers panel. */
private class DockEntry(
    val icon: ImageVector,
    val label: String,
    val selected: Boolean,
    val panel: Panel? = null,
    val onHold: (() -> Unit)? = null,
    val wide: Boolean = false,
    val onClick: () -> Unit,
)

/**
 * ProShop's floating dock: Brush, Adjustments, Selection, Add text, Layers and Filters, as the mockup
 * draws them, on frosted glass (the panels' own backdrop blur, [rememberFrost]). More opens
 * a second row with the rest of the original bar — Actions, Smudge, Erase, Pen Tool,
 * Transform, Colour and Gallery — so no entry is lost; each does what its original button
 * does, holds included.
 */
@Composable
fun ProShopDock(vm: CanvasViewModel, modifier: Modifier = Modifier) {
    var more by remember { mutableStateOf(false) }
    val main = listOf(
        DockEntry(
            PcIcons.Brush, tr("Brush"),
            selected = vm.panel == Panel.BRUSHES || (vm.panel == Panel.NONE && vm.tool == ToolKind.PAINT),
            panel = Panel.BRUSHES,
            onHold = { vm.toolHeld(ToolKind.PAINT) },
        ) { vm.toolPressed(ToolKind.PAINT) },
        DockEntry(
            PcIcons.Adjustments, tr("Filters"),
            selected = (vm.panel == Panel.ADJUSTMENTS && !vm.filterGalleryShowing) || vm.adjustment != null || vm.opacityLayer != null || vm.recoloring,
            panel = Panel.ADJUSTMENTS,
        ) { vm.adjustmentsPressed() },
        DockEntry(
            PcIcons.Selection, tr("Selection"),
            selected = vm.selecting || vm.hasSelection,
            onHold = { vm.reloadSelection() },
        ) { vm.toggleSelecting() },
        // Add text stands in the main row, not under More: asked for where it is seen at once
        DockEntry(PcIcons.TextLayer, tr("Add text"), selected = vm.textInfo != null, wide = true) { vm.addText() },
        DockEntry(PcIcons.Layers, tr("Layers"), selected = vm.panel == Panel.LAYERS, panel = Panel.LAYERS) { vm.toggle(Panel.LAYERS) },
        DockEntry(PcIcons.AdjustBloom, tr("Filter Gallery"), selected = vm.panel == Panel.ADJUSTMENTS && vm.filterGalleryShowing, panel = Panel.ADJUSTMENTS) { vm.openFilterGallery() },
    )
    val rest = listOf(
        DockEntry(PcIcons.Actions, tr("Actions"), selected = vm.panel == Panel.ACTIONS, panel = Panel.ACTIONS) { vm.toggle(Panel.ACTIONS) },
        DockEntry(
            PcIcons.Smudge, tr("Smudge"),
            selected = vm.panel == Panel.NONE && vm.tool == ToolKind.SMUDGE,
            panel = Panel.BRUSHES,
            onHold = { vm.toolHeld(ToolKind.SMUDGE) },
        ) { vm.toolPressed(ToolKind.SMUDGE) },
        DockEntry(
            PcIcons.Erase, tr("Erase"),
            selected = vm.panel == Panel.NONE && vm.tool == ToolKind.ERASE,
            panel = Panel.BRUSHES,
            onHold = { vm.toolHeld(ToolKind.ERASE) },
        ) { vm.toolPressed(ToolKind.ERASE) },
        DockEntry(PcIcons.PenTool, tr("Pen Tool"), selected = vm.penOpen) { vm.togglePen() },
        DockEntry(PcIcons.Transform, tr("Transform"), selected = vm.transforming) { vm.toggleTransform() },
        DockEntry(PcIcons.ModeDisc, tr("Colour"), selected = vm.panel == Panel.COLOR, panel = Panel.COLOR) { vm.toggle(Panel.COLOR) },
        DockEntry(PcIcons.MenuPhoto, tr("Gallery"), selected = false) { vm.closeArtwork() },
    )
    Column(
        modifier.then(rememberFrost(28.dp)).clip(RoundedCornerShape(28.dp))
            .background(if (Pc.light) Pc.Capsule else Pc.ProGlass)
            .border(1.dp, Pc.ProEdge, RoundedCornerShape(28.dp))
            .keepsItsTouches().padding(horizontal = 10.dp, vertical = 8.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        if (more) {
            for (row in rest.chunked(4)) {
                Row(horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                    for (entry in row) DockButton(entry)
                }
                Spacer(Modifier.height(4.dp))
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(2.dp), verticalAlignment = Alignment.CenterVertically) {
            for (entry in main) DockButton(entry)
            DockButton(DockEntry(PcIcons.ChevronDown, tr("More"), selected = more) { more = !more })
        }
    }
}

/** One dock button: its glyph over its word, the chosen one's on a blue wash. */
@Composable
private fun DockButton(entry: DockEntry) {
    var at by remember { mutableStateOf<Rect?>(null) }
    val press = {
        // the panel this opens hangs from this button, its arrow pointing at it
        if (entry.panel != null) at?.let { PanelAnchors.bounds[entry.panel] = it }
        entry.onClick()
    }
    val touch = if (entry.onHold != null) Modifier.proTapOrHold(press, entry.onHold) else Modifier.proTap(onClick = press)
    Column(
        Modifier.width(54.dp).onGloballyPositioned { at = it.boundsInRoot() }.clip(RoundedCornerShape(18.dp))
            .background(if (entry.selected) Pc.ProAccentFill.copy(alpha = 0.28f) else Color.Transparent)
            .then(touch).padding(vertical = 6.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Icon(
            entry.icon,
            contentDescription = entry.label,
            tint = if (entry.selected) Pc.ProAccent else Pc.BarGlyph,
            modifier = if (entry.wide) Modifier.requiredSize(44.dp, 30.dp) else Modifier.requiredSize(30.dp),
        )
        Text(
            entry.label,
            color = if (entry.selected) Pc.ProAccent else Pc.BarText,
            fontSize = 12.sp,
            maxLines = 1,
            softWrap = false,
        )
    }
}
