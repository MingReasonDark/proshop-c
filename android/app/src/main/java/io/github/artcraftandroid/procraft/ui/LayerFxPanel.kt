package io.github.artcraftandroid.procraft.ui

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.isAltPressed
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import io.github.artcraftandroid.procraft.canvas.CanvasViewModel
import io.github.artcraftandroid.procraft.core.LayerFxInfo
import io.github.artcraftandroid.procraft.core.defaultLayerFx
import io.github.artcraftandroid.procraft.tr
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.pow
import kotlin.math.roundToInt
import kotlin.math.sin

private val FxCardFill get() = if (Pc.light) Color(0xFFFAFAFA) else if (Pc.proShop) Color(0xF2141C28) else Color(0xFF373737)
private val FxSheetInk get() = if (Pc.light) Color.Black else Color.White
private val FxDimInk get() = if (Pc.light) Color(0xFF666666) else if (Pc.proShop) Color(0xFFB5C2D4) else Color(0xFFB5B5B5)
private val FxSelectedFill get() = Pc.Accent.copy(alpha = if (Pc.light) 0.16f else 0.32f)
private val FxPillFill get() = if (Pc.light) Color(0xFFE8E8E8) else if (Pc.proShop) Pc.ProCard else Color(0xFF4A4A4A)

/** The pages of the layer style dialog, in Photoshop's list order. */
private enum class FxPage {
    BLENDING, BEVEL_CONTOUR, BEVEL_TEXTURE, STROKE, INNER_SHADOW, INNER_GLOW,
    SATIN, COLOUR_OVERLAY, GRADIENT_OVERLAY, PATTERN_OVERLAY, OUTER_GLOW, DROP_SHADOW,
}

/** One row of the effects list: its key, page, name, switch (none for Blending Options) and indent. */
private class FxListItem(
    val key: String,
    val page: FxPage,
    val label: String,
    val on: Boolean?,
    val indent: Boolean,
    val plus: Boolean = false,
    val toggle: ((Boolean) -> Unit)? = null,
)

/** A pending frame-coalesced preview apply: at most one job, latest values win. */
private class FxApplyGate {
    var job: Job? = null
    var fxDirty = false
    var opacityDirty = false
}

/**
 * The layer style dialog (fx): Photoshop's layout — the effects list with a checkbox each on
 * one side, the chosen effect's settings on the other; on a narrow screen the list stands in
 * two columns above the settings instead. Changes apply as they are made and are kept as one
 * undo step when the dialog closes (Cancel puts the layer, and its opacity, back).
 */
@Composable
internal fun LayerFxPanel(vm: CanvasViewModel) {
    val layer = vm.layerFxLayer ?: return
    val openingFx = vm.layerFx ?: return
    // the panel's own copy: with Preview off the canvas keeps the opening settings while
    // the controls still move (Photoshop's Preview checkbox)
    val fxState = remember(layer.id) { mutableStateOf(openingFx) }
    var fx by fxState
    var preview by remember(layer.id) { mutableStateOf(true) }
    var savedNote by remember(layer.id) { mutableStateOf<String?>(null) }
    val context = LocalContext.current

    // the first switched-on effect's page, or Blending Options when none is on yet;
    // Bevel and Emboss lives on the Blending Options page, so its row opens that page
    val openingPage = remember(layer.id) {
        when {
            fx.bevelOn -> FxPage.BLENDING to "Bevel and Emboss"
            fx.strokeOn -> FxPage.STROKE to "Stroke"
            fx.innerShadowOn -> FxPage.INNER_SHADOW to "Inner Shadow"
            fx.innerGlowOn -> FxPage.INNER_GLOW to "Inner Glow"
            fx.satinOn -> FxPage.SATIN to "Satin"
            fx.colorOverlayOn -> FxPage.COLOUR_OVERLAY to "Colour Overlay"
            fx.gradientOverlayOn -> FxPage.GRADIENT_OVERLAY to "Gradient Overlay"
            fx.patternOverlayOn -> FxPage.PATTERN_OVERLAY to "Pattern Overlay"
            fx.outerGlowOn -> FxPage.OUTER_GLOW to "Outer Glow"
            fx.dropShadowOn -> FxPage.DROP_SHADOW to "Drop Shadow"
            else -> FxPage.BLENDING to "Blending Options"
        }
    }
    var page by remember(layer.id) { mutableStateOf(openingPage.first) }
    var selectedKey by remember(layer.id) { mutableStateOf(openingPage.second) }
    val selectItem: (FxListItem) -> Unit = remember(layer.id) {
        { item ->
            page = item.page
            selectedKey = item.key
        }
    }
    // the layer's own opacity, shown on the Blending Options page; the snapshot in
    // layerFxLayer does not follow it, so it is kept here and settled on close
    val openingOpacity = remember(layer.id) { layer.opacity }
    var layerOpacity by remember(layer.id) { mutableFloatStateOf(layer.opacity) }
    // the layer's own blend mode, likewise: the snapshot in layerFxLayer does not follow it
    val openingBlend = remember(layer.id) { layer.blend }
    var layerBlend by remember(layer.id) { mutableStateOf(layer.blend) }

    // Preview applies are coalesced to one per frame, latest values winning: a drag can
    // fire far more pointer events than frames, and applying every one (a core render
    // each) is what made the panel stutter. The controls themselves still move at once,
    // and Confirm/Cancel/Preview settle synchronously below, so nothing is ever lost.
    val scope = rememberCoroutineScope()
    val applyGate = remember(layer.id) { FxApplyGate() }
    fun scheduleApply(fxDirty: Boolean, opacityDirty: Boolean) {
        if (fxDirty) applyGate.fxDirty = true
        if (opacityDirty) applyGate.opacityDirty = true
        if (applyGate.job?.isActive == true) return
        applyGate.job = scope.launch {
            withFrameNanos { }
            val applyFx = applyGate.fxDirty
            val applyOpacity = applyGate.opacityDirty
            applyGate.fxDirty = false
            applyGate.opacityDirty = false
            if (preview) {
                if (applyFx) vm.setLayerFx(fxState.value, done = false)
                if (applyOpacity) vm.setLayerOpacity(layer, layerOpacity, done = false)
            }
        }
    }
    fun cancelApply() {
        applyGate.job?.cancel()
        applyGate.job = null
        applyGate.fxDirty = false
        applyGate.opacityDirty = false
    }
    // one stable setter for the whole panel: rows whose value has not changed can then
    // skip recomposing during a drag instead of rebuilding on every pointer move
    val setFx: (LayerFxInfo) -> Unit = remember(layer.id) {
        { next ->
            if (next != fxState.value) {
                fxState.value = next
                if (preview) scheduleApply(fxDirty = true, opacityDirty = false)
            }
        }
    }
    val onLayerOpacity: (Float) -> Unit = remember(layer.id) {
        { v ->
            layerOpacity = v
            if (preview) scheduleApply(fxDirty = false, opacityDirty = true)
        }
    }
    val onLayerBlend: (UInt) -> Unit = remember(layer.id) {
        { id ->
            layerBlend = id
            if (preview) vm.setBlend(layer, id)
        }
    }
    // Preview off puts the canvas back to the opening settings (effects, blend mode and
    // opacity alike) while the controls still move; on applies the panel's settings again
    fun setPreview(on: Boolean) {
        cancelApply()
        preview = on
        vm.setLayerFx(if (on) fx else openingFx, done = false)
        vm.setBlend(layer, if (on) layerBlend else openingBlend)
        vm.setLayerOpacity(layer, if (on) layerOpacity else openingOpacity, done = false)
    }
    fun confirm() {
        cancelApply()
        // with Preview on the blend mode is already applied; off, it goes on now
        if (!preview && layerBlend != openingBlend) vm.setBlend(layer, layerBlend)
        if (layerOpacity != openingOpacity) vm.setLayerOpacity(layer, layerOpacity, done = true)
        vm.setLayerFx(fx, done = false)
        vm.closeLayerEffects()
    }
    fun cancel() {
        cancelApply()
        if (preview && layerBlend != openingBlend) vm.setBlend(layer, openingBlend)
        if (layerOpacity != openingOpacity) vm.setLayerOpacity(layer, openingOpacity, done = true)
        vm.cancelLayerEffects()
    }
    // a new global light angle: every effect using it follows at once
    val setGlobalAngle: (Float) -> Unit = remember(layer.id) {
        { degrees ->
            val cur = fxState.value
            setFx(
                cur.copy(
                    globalLightAngle = degrees,
                    dropShadowAngle = if (cur.dropShadowUseGlobalLight) degrees else cur.dropShadowAngle,
                    innerShadowAngle = if (cur.innerShadowUseGlobalLight) degrees else cur.innerShadowAngle,
                    bevelAngle = if (cur.bevelUseGlobalLight) degrees else cur.bevelAngle,
                ),
            )
        }
    }

    val items = remember(
        fx.bevelOn, fx.bevelContourOn, fx.bevelTextureOn, fx.strokeOn, fx.innerShadowOn,
        fx.innerGlowOn, fx.satinOn, fx.colorOverlayOn, fx.gradientOverlayOn,
        fx.patternOverlayOn, fx.outerGlowOn, fx.dropShadowOn,
    ) {
        listOf(
            FxListItem("Blending Options", FxPage.BLENDING, tr("Blending Options"), null, false),
            FxListItem("Bevel and Emboss", FxPage.BLENDING, tr("Bevel and Emboss"), fxState.value.bevelOn, false) { setFx(fxState.value.copy(bevelOn = it)) },
            FxListItem("Contour", FxPage.BEVEL_CONTOUR, tr("Contour"), fxState.value.bevelContourOn, true) { setFx(fxState.value.copy(bevelContourOn = it)) },
            FxListItem("Texture", FxPage.BEVEL_TEXTURE, tr("Texture"), fxState.value.bevelTextureOn, true) { setFx(fxState.value.copy(bevelTextureOn = it)) },
            FxListItem("Stroke", FxPage.STROKE, tr("Stroke"), fxState.value.strokeOn, false, plus = true) { setFx(fxState.value.copy(strokeOn = it)) },
            FxListItem("Inner Shadow", FxPage.INNER_SHADOW, tr("Inner Shadow"), fxState.value.innerShadowOn, false, plus = true) { setFx(fxState.value.copy(innerShadowOn = it)) },
            FxListItem("Inner Glow", FxPage.INNER_GLOW, tr("Inner Glow"), fxState.value.innerGlowOn, false) { setFx(fxState.value.copy(innerGlowOn = it)) },
            FxListItem("Satin", FxPage.SATIN, tr("Satin"), fxState.value.satinOn, false) { setFx(fxState.value.copy(satinOn = it)) },
            FxListItem("Colour Overlay", FxPage.COLOUR_OVERLAY, tr("Colour Overlay"), fxState.value.colorOverlayOn, false, plus = true) { setFx(fxState.value.copy(colorOverlayOn = it)) },
            FxListItem("Gradient Overlay", FxPage.GRADIENT_OVERLAY, tr("Gradient Overlay"), fxState.value.gradientOverlayOn, false, plus = true) { setFx(fxState.value.copy(gradientOverlayOn = it)) },
            FxListItem("Pattern Overlay", FxPage.PATTERN_OVERLAY, tr("Pattern Overlay"), fxState.value.patternOverlayOn, false, plus = true) { setFx(fxState.value.copy(patternOverlayOn = it)) },
            FxListItem("Outer Glow", FxPage.OUTER_GLOW, tr("Outer Glow"), fxState.value.outerGlowOn, false) { setFx(fxState.value.copy(outerGlowOn = it)) },
            FxListItem("Drop Shadow", FxPage.DROP_SHADOW, tr("Drop Shadow"), fxState.value.dropShadowOn, false, plus = true) { setFx(fxState.value.copy(dropShadowOn = it)) },
        )
    }

    val config = LocalConfiguration.current
    val wide = config.screenWidthDp >= 680
    val cardWidth = if (wide) minOf(1020, config.screenWidthDp - 32) else minOf(560, config.screenWidthDp - 20)
    val cardHeight = minOf(if (wide) 700 else 840, config.screenHeightDp - 28).coerceAtLeast(320)

    Dialog(onDismissRequest = { confirm() }, properties = DialogProperties(usePlatformDefaultWidth = false)) {
        Column(
            Modifier.width(cardWidth.dp).height(cardHeight.dp).clip(RoundedCornerShape(20.dp))
                .background(FxCardFill).padding(horizontal = 16.dp, vertical = 14.dp),
        ) {
            Text(tr("Layer Style"), color = FxSheetInk, fontSize = 18.sp, fontWeight = FontWeight.SemiBold)
            Text(
                layer.name, color = FxDimInk, fontSize = 13.sp, maxLines = 1,
                modifier = Modifier.padding(top = 2.dp, bottom = 10.dp),
            )
            if (wide) {
                Row(Modifier.weight(1f).fillMaxWidth()) {
                    Column(Modifier.width(216.dp).fillMaxHeight().padding(end = 8.dp)) {
                        Text(
                            tr("Styles"), color = FxSheetInk, fontSize = 15.sp,
                            fontWeight = FontWeight.SemiBold,
                            modifier = Modifier.padding(start = 6.dp, bottom = 6.dp),
                        )
                        Column(
                            Modifier.weight(1f).kineticVerticalScroll(rememberScrollState()),
                        ) {
                            for (item in items) FxListRow(item, selectedKey == item.key, compact = false, onSelect = selectItem)
                        }
                        FxListFooter(selectedKey, items, setFx)
                    }
                    Box(Modifier.width(1.dp).fillMaxHeight().background(Pc.Divider))
                    Column(Modifier.weight(1f).fillMaxHeight().padding(start = 12.dp, end = 12.dp)) {
                        FxParams(
                            vm, fxState, page, layerOpacity, onLayerOpacity,
                            layerBlend, onLayerBlend, setFx, setGlobalAngle,
                        )
                        FxDefaultButtons(context, fxState, page, setFx)
                    }
                    Box(Modifier.width(1.dp).fillMaxHeight().background(Pc.Divider))
                    Column(Modifier.width(168.dp).fillMaxHeight().padding(start = 12.dp)) {
                        FxRailButton(tr("OK"), primary = true) { confirm() }
                        FxRailButton(tr("Cancel"), primary = false) { cancel() }
                        FxRailButton(tr("New Style"), primary = false) {
                            saveFxStyle(context, fx)
                            savedNote = tr("Style saved")
                        }
                        Row(
                            Modifier.fillMaxWidth().padding(top = 10.dp)
                                .clickable { setPreview(!preview) },
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            FxCheckBox(preview) { setPreview(it) }
                            Spacer(Modifier.width(8.dp))
                            Text(tr("Preview"), color = FxSheetInk, fontSize = 15.sp)
                        }
                        FxPreviewThumb(
                            preview, fx.bevelOn,
                            Color(
                                fx.bevelHighlightR.coerceIn(0f, 1f), fx.bevelHighlightG.coerceIn(0f, 1f),
                                fx.bevelHighlightB.coerceIn(0f, 1f),
                            ),
                            fx.bevelHighlightOpacity,
                            Color(
                                fx.bevelShadowR.coerceIn(0f, 1f), fx.bevelShadowG.coerceIn(0f, 1f),
                                fx.bevelShadowB.coerceIn(0f, 1f),
                            ),
                            fx.bevelShadowOpacity,
                        )
                        savedNote?.let {
                            Text(it, color = FxDimInk, fontSize = 13.sp, modifier = Modifier.padding(top = 8.dp))
                        }
                    }
                }
            } else {
                Row(Modifier.fillMaxWidth().padding(bottom = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                    FxRailButton(tr("OK"), primary = true, compact = true) { confirm() }
                    Spacer(Modifier.width(8.dp))
                    FxRailButton(tr("Cancel"), primary = false, compact = true) { cancel() }
                    Spacer(Modifier.width(8.dp))
                    FxRailButton(tr("New Style"), primary = false, compact = true) {
                        saveFxStyle(context, fx)
                        savedNote = tr("Style saved")
                    }
                    Spacer(Modifier.weight(1f))
                    FxCheckBox(preview) { setPreview(it) }
                    Spacer(Modifier.width(6.dp))
                    Text(
                        tr("Preview"), color = FxSheetInk, fontSize = 14.sp,
                        modifier = Modifier.clickable { setPreview(!preview) }.padding(vertical = 6.dp),
                    )
                }
                Text(
                    tr("Styles"), color = FxSheetInk, fontSize = 15.sp,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.padding(start = 6.dp, bottom = 4.dp),
                )
                Column(Modifier.fillMaxWidth()) {
                    for (pair in items.chunked(2)) {
                        Row(Modifier.fillMaxWidth()) {
                            for (item in pair) {
                                Box(Modifier.weight(1f)) {
                                    FxListRow(item, selectedKey == item.key, compact = true, onSelect = selectItem)
                                }
                            }
                            if (pair.size == 1) Spacer(Modifier.weight(1f))
                        }
                    }
                }
                Box(Modifier.padding(vertical = 6.dp).fillMaxWidth().height(1.dp).background(Pc.Divider))
                Column(Modifier.weight(1f).fillMaxWidth()) {
                    FxParams(
                        vm, fxState, page, layerOpacity, onLayerOpacity,
                        layerBlend, onLayerBlend, setFx, setGlobalAngle,
                    )
                    FxDefaultButtons(context, fxState, page, setFx)
                    savedNote?.let {
                        Text(it, color = FxDimInk, fontSize = 13.sp, modifier = Modifier.padding(start = 10.dp, top = 6.dp))
                    }
                }
            }
            if (!wide && Pc.proShop) Row(
                Modifier.fillMaxWidth().padding(top = 12.dp),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Box(
                    Modifier.weight(1f).clip(RoundedCornerShape(12.dp)).background(Pc.ProCard)
                        .clickable { cancel() }.padding(vertical = 13.dp),
                    contentAlignment = Alignment.Center,
                ) { Text(tr("Cancel"), color = FxSheetInk, fontSize = 16.sp, maxLines = 1) }
                Box(
                    Modifier.weight(1f).clip(RoundedCornerShape(12.dp)).background(Pc.ProAccentFill)
                        .clickable { confirm() }.padding(vertical = 13.dp),
                    contentAlignment = Alignment.Center,
                ) { Text(tr("Confirm"), color = Color.White, fontSize = 16.sp, fontWeight = FontWeight.SemiBold, maxLines = 1) }
            } else if (!wide) Row(Modifier.fillMaxWidth().padding(top = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(
                    tr("Cancel"), color = FxSheetInk, fontSize = 16.sp,
                    modifier = Modifier.clickable { cancel() }.padding(10.dp),
                )
                Spacer(Modifier.weight(1f))
                Box(
                    Modifier.clip(CircleShape).background(Pc.Accent).clickable { confirm() }
                        .padding(horizontal = 22.dp, vertical = 10.dp),
                ) {
                    Text(tr("Confirm"), color = Color.White, fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
                }
            }
        }
    }
}

/** A list row: the checkbox switches the effect (and shows its page), the name shows its page. */
@Composable
private fun FxListRow(item: FxListItem, selected: Boolean, compact: Boolean, onSelect: (FxListItem) -> Unit) {
    Row(
        Modifier.fillMaxWidth().height(if (compact) 38.dp else 42.dp)
            .clip(RoundedCornerShape(if (Pc.proShop) 12.dp else 8.dp))
            .background(if (selected) FxSelectedFill else if (Pc.proShop && !Pc.light) Pc.ProCard else Color.Transparent)
            .then(if (Pc.proShop && selected) Modifier.border(1.5.dp, Pc.ProAccent, RoundedCornerShape(12.dp)) else Modifier)
            .clickable { onSelect(item) }
            .padding(start = if (item.indent) (if (compact) 14.dp else 24.dp) else 6.dp, end = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (item.on != null && item.toggle != null) {
            FxCheckBox(item.on) {
                item.toggle(it)
                onSelect(item)
            }
            Spacer(Modifier.width(8.dp))
        } else {
            Spacer(Modifier.width(30.dp))
        }
        Text(
            item.label, color = FxSheetInk, fontSize = if (compact) 14.sp else 15.sp, maxLines = 1,
            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
            modifier = Modifier.weight(1f),
        )
        if (item.plus) {
            // Photoshop adds another of this effect; one of each is kept here, so the
            // plus switches this one on and shows its page
            Box(
                Modifier.size(24.dp).clip(RoundedCornerShape(6.dp)).background(FxPillFill)
                    .clickable {
                        item.toggle?.invoke(true)
                        onSelect(item)
                    },
                contentAlignment = Alignment.Center,
            ) {
                Text("+", color = FxSheetInk, fontSize = 16.sp, fontWeight = FontWeight.Bold)
            }
        }
    }
}

/** The list's foot, as Photoshop's: the fx mark and deleting the chosen effect. */
@Composable
private fun FxListFooter(selectedKey: String, items: List<FxListItem>, set: (LayerFxInfo) -> Unit) {
    val item = items.firstOrNull { it.key == selectedKey }
    Row(
        Modifier.fillMaxWidth().padding(top = 8.dp, start = 6.dp, end = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text("fx", color = FxDimInk, fontSize = 15.sp, fontWeight = FontWeight.Bold)
        Spacer(Modifier.weight(1f))
        if (item?.toggle != null && item.on == true) {
            Box(
                Modifier.clip(CircleShape).background(FxPillFill)
                    .clickable { item.toggle.invoke(false) }
                    .padding(horizontal = 12.dp, vertical = 6.dp),
            ) {
                Text(tr("Delete Effect"), color = FxSheetInk, fontSize = 13.sp, maxLines = 1)
            }
        }
    }
}

/** A right-rail button (OK, Cancel, New Style), Photoshop's stack. */
@Composable
private fun FxRailButton(label: String, primary: Boolean, compact: Boolean = false, onClick: () -> Unit) {
    Box(
        Modifier.then(if (compact) Modifier else Modifier.fillMaxWidth())
            .padding(bottom = if (compact) 0.dp else 8.dp)
            .clip(CircleShape)
            .background(if (primary) Pc.Accent else FxPillFill)
            .clickable { onClick() }
            .padding(horizontal = 18.dp, vertical = 9.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            label, color = if (primary) Color.White else FxSheetInk, fontSize = 15.sp,
            fontWeight = if (primary) FontWeight.SemiBold else FontWeight.Normal, maxLines = 1,
        )
    }
}

/** The preview square, lit as the bevel's highlight and shadow would light it. */
@Composable
private fun FxPreviewThumb(
    preview: Boolean,
    bevelOn: Boolean,
    highlight: Color,
    highlightOpacity: Float,
    shadow: Color,
    shadowOpacity: Float,
) {
    val hi = if (preview && bevelOn) highlightOpacity else 0.25f
    val sh = if (preview && bevelOn) shadowOpacity else 0.25f
    Box(
        Modifier.padding(top = 12.dp).size(132.dp).clip(RoundedCornerShape(6.dp))
            .background(if (Pc.proShop && !Pc.light) Pc.ProGlass else Color(0xFF1A1A1A)),
        contentAlignment = Alignment.Center,
    ) {
        Canvas(Modifier.size(76.dp)) {
            val w = size.width
            val h = size.height
            drawRect(Color(0xFF8A8A8A), size = size)
            // highlight along the top and left, shadow along the bottom and right,
            // each at its own opacity (the two are separate settings)
            drawRect(
                highlight.copy(alpha = hi.coerceIn(0f, 1f)),
                size = Size(w, h * 0.16f),
            )
            drawRect(
                highlight.copy(alpha = hi.coerceIn(0f, 1f)),
                size = Size(w * 0.16f, h),
            )
            drawRect(
                shadow.copy(alpha = sh.coerceIn(0f, 1f)),
                topLeft = Offset(0f, h * 0.84f),
                size = Size(w, h * 0.16f),
            )
            drawRect(
                shadow.copy(alpha = sh.coerceIn(0f, 1f)),
                topLeft = Offset(w * 0.84f, 0f),
                size = Size(w * 0.16f, h),
            )
        }
    }
}

/** Make Default / Reset to Default for the page shown, Photoshop's pair under the settings. */
@Composable
private fun FxDefaultButtons(
    context: android.content.Context,
    fxState: State<LayerFxInfo>,
    page: FxPage,
    set: (LayerFxInfo) -> Unit,
) {
    Row(Modifier.fillMaxWidth().padding(horizontal = 10.dp, vertical = 10.dp)) {
        Box(
            Modifier.clip(CircleShape).background(FxPillFill)
                .clickable { saveFxDefault(context, page, fxState.value) }
                .padding(horizontal = 14.dp, vertical = 8.dp),
        ) {
            Text(tr("Make Default"), color = FxSheetInk, fontSize = 13.sp, maxLines = 1)
        }
        Spacer(Modifier.width(10.dp))
        Box(
            Modifier.clip(CircleShape).background(FxPillFill)
                .clickable { set(loadFxDefault(context, page, fxState.value)) }
                .padding(horizontal = 14.dp, vertical = 8.dp),
        ) {
            Text(tr("Reset to Default"), color = FxSheetInk, fontSize = 13.sp, maxLines = 1)
        }
    }
}

/** Whether [name] is one of [page]'s settings in [LayerFxInfo], by field-name prefix. */
private fun fxPageField(page: FxPage, name: String): Boolean = when (page) {
    // the Blending Options page carries the blending fields and Bevel and Emboss
    FxPage.BLENDING -> name.startsWith("fill") || name.startsWith("bevel") ||
        name.startsWith("blend") || name == "knockout" ||
        name.startsWith("transparency") || name.startsWith("layerMask")
    FxPage.BEVEL_CONTOUR, FxPage.BEVEL_TEXTURE -> name.startsWith("bevel")
    FxPage.STROKE -> name.startsWith("stroke")
    FxPage.INNER_SHADOW -> name.startsWith("innerShadow")
    FxPage.INNER_GLOW -> name.startsWith("innerGlow")
    FxPage.SATIN -> name.startsWith("satin")
    FxPage.COLOUR_OVERLAY -> name.startsWith("colorOverlay")
    FxPage.GRADIENT_OVERLAY -> name.startsWith("gradient")
    FxPage.PATTERN_OVERLAY -> name.startsWith("patternOverlay")
    FxPage.OUTER_GLOW -> name.startsWith("outerGlow")
    FxPage.DROP_SHADOW -> name.startsWith("dropShadow")
}

/** [base] with the fields [take] accepts replaced by [from]'s, by reflection over the record. */
private fun fxFieldsFrom(base: LayerFxInfo, from: LayerFxInfo, take: (String) -> Boolean): LayerFxInfo =
    runCatching {
        val fields = LayerFxInfo::class.java.declaredFields.filter { !it.isSynthetic }
        val ctor = LayerFxInfo::class.java.declaredConstructors
            .maxByOrNull { it.parameterCount } ?: return base
        val values = fields.map { field ->
            field.isAccessible = true
            if (take(field.name)) field.get(from) else field.get(base)
        }.toTypedArray()
        ctor.isAccessible = true
        ctor.newInstance(*values) as LayerFxInfo
    }.getOrDefault(base)

/** A whole style kept in the app's preferences (New Style), fields as name=value lines. */
private fun encodeFx(fx: LayerFxInfo): String =
    LayerFxInfo::class.java.declaredFields.filter { !it.isSynthetic }.joinToString("\n") { field ->
        field.isAccessible = true
        val value = field.get(fx)
        val text = if (value is List<*>) value.joinToString(",") else value.toString()
        "${field.name}=$text"
    }

private fun decodeFx(text: String, base: LayerFxInfo): LayerFxInfo {
    val given = text.lineSequence().mapNotNull {
        val at = it.indexOf('=')
        if (at <= 0) null else it.substring(0, at) to it.substring(at + 1)
    }.toMap()
    return runCatching {
        val fields = LayerFxInfo::class.java.declaredFields.filter { !it.isSynthetic }
        val ctor = LayerFxInfo::class.java.declaredConstructors
            .maxByOrNull { it.parameterCount } ?: return base
        val values = fields.map { field ->
            field.isAccessible = true
            val raw = given[field.name] ?: return@map field.get(base)
            when (field.type) {
                java.lang.Boolean.TYPE -> raw.toBoolean()
                java.lang.Float.TYPE -> raw.toFloatOrNull() ?: field.get(base)
                java.lang.Integer.TYPE -> raw.toIntOrNull() ?: field.get(base)
                java.lang.Long.TYPE -> raw.toLongOrNull() ?: field.get(base)
                java.lang.Byte.TYPE -> raw.toByteOrNull() ?: field.get(base)
                java.lang.Short.TYPE -> raw.toShortOrNull() ?: field.get(base)
                String::class.java -> raw
                else -> if (raw.isEmpty()) emptyList<Float>()
                else raw.split(",").mapNotNull { it.toFloatOrNull() }
            }
        }.toTypedArray()
        ctor.isAccessible = true
        ctor.newInstance(*values) as LayerFxInfo
    }.getOrDefault(base)
}

private fun fxPrefs(context: android.content.Context) =
    context.getSharedPreferences("layer_styles", android.content.Context.MODE_PRIVATE)

private fun saveFxStyle(context: android.content.Context, fx: LayerFxInfo) {
    val prefs = fxPrefs(context)
    val count = prefs.getInt("style_count", 0) + 1
    prefs.edit().putInt("style_count", count).putString("style_$count", encodeFx(fx)).apply()
}

private fun saveFxDefault(context: android.content.Context, page: FxPage, fx: LayerFxInfo) {
    fxPrefs(context).edit().putString("default_${page.name}", encodeFx(fx)).apply()
}

/** The page's settings reset: the user's Make Default where one was saved, else Photoshop's. */
private fun loadFxDefault(context: android.content.Context, page: FxPage, fx: LayerFxInfo): LayerFxInfo {
    val saved = fxPrefs(context).getString("default_${page.name}", null)
    val from = if (saved != null) decodeFx(saved, fx) else defaultLayerFx()
    // keep the effect's own switch as it stands, reset its settings under it
    return fxFieldsFrom(fx, from) { name ->
        fxPageField(page, name) && !name.endsWith("On")
    }
}

@Composable
private fun FxCheckBox(checked: Boolean, onChange: (Boolean) -> Unit) {
    Box(
        Modifier.size(22.dp).clip(RoundedCornerShape(5.dp))
            .background(if (checked) Pc.Accent else Color.Transparent)
            .border(1.5.dp, if (checked) Pc.Accent else FxDimInk, RoundedCornerShape(5.dp))
            .clickable { onChange(!checked) },
        contentAlignment = Alignment.Center,
    ) {
        if (checked) {
            Text("✓", color = Color.White, fontSize = 14.sp, fontWeight = FontWeight.Bold, textAlign = TextAlign.Center)
        }
    }
}

/** The chosen effect's settings page, scrolling on its own; the scroll starts over per page. */
@Composable
private fun FxParams(
    vm: CanvasViewModel,
    fxState: State<LayerFxInfo>,
    page: FxPage,
    layerOpacity: Float,
    onLayerOpacity: (Float) -> Unit,
    layerBlend: UInt,
    onLayerBlend: (UInt) -> Unit,
    set: (LayerFxInfo) -> Unit,
    setGlobalAngle: (Float) -> Unit,
) {
    val fx = fxState.value
    key(page) {
        Column(Modifier.fillMaxWidth().kineticVerticalScroll(rememberScrollState()).padding(end = 4.dp, bottom = 8.dp)) {
            Text(
                when (page) {
                    FxPage.BLENDING -> tr("Blending Options")
                    FxPage.BEVEL_CONTOUR -> tr("Contour")
                    FxPage.BEVEL_TEXTURE -> tr("Texture")
                    FxPage.STROKE -> tr("Stroke")
                    FxPage.INNER_SHADOW -> tr("Inner Shadow")
                    FxPage.INNER_GLOW -> tr("Inner Glow")
                    FxPage.SATIN -> tr("Satin")
                    FxPage.COLOUR_OVERLAY -> tr("Colour Overlay")
                    FxPage.GRADIENT_OVERLAY -> tr("Gradient Overlay")
                    FxPage.PATTERN_OVERLAY -> tr("Pattern Overlay")
                    FxPage.OUTER_GLOW -> tr("Outer Glow")
                    FxPage.DROP_SHADOW -> tr("Drop Shadow")
                },
                color = FxSheetInk, fontSize = 16.sp, fontWeight = FontWeight.SemiBold,
                modifier = Modifier.padding(start = 10.dp, top = 4.dp, bottom = 4.dp),
            )
            when (page) {
                FxPage.BLENDING -> BlendingPage(
                    vm, fxState, layerOpacity, onLayerOpacity, layerBlend, onLayerBlend, set, setGlobalAngle,
                )
                FxPage.BEVEL_CONTOUR -> {
                    ContourRow(
                        tr("Contour"), fx.bevelContourPreset.toInt(), fx.bevelContourPoints,
                        onPreset = { set(fxState.value.copy(bevelContourPreset = it.toUByte(), bevelContourPoints = emptyList())) },
                        onPoints = { set(fxState.value.copy(bevelContourPoints = it)) },
                    )
                    PercentRow(tr("Range"), fx.bevelContourRange) { set(fxState.value.copy(bevelContourRange = it)) }
                }
                FxPage.BEVEL_TEXTURE -> {
                    PatternImageRow(
                        vm, fx.bevelTextureImage, fx.bevelTextureImageName,
                        onClear = { set(fxState.value.copy(bevelTextureImage = "", bevelTextureImageName = "")) },
                    ) { current, id, name -> current.copy(bevelTextureImage = id, bevelTextureImageName = name) }
                    ChoiceRow(tr("Pattern"), patternNames(), fx.bevelTexturePattern.toInt()) {
                        set(fxState.value.copy(bevelTexturePattern = it.toUByte(), bevelTextureImage = "", bevelTextureImageName = ""))
                    }
                    AngleRow(tr("Angle"), fx.bevelTextureAngle) { set(fxState.value.copy(bevelTextureAngle = it)) }
                    PhaseRow(tr("Phase X"), fx.bevelTexturePhaseX) { set(fxState.value.copy(bevelTexturePhaseX = it)) }
                    PhaseRow(tr("Phase Y"), fx.bevelTexturePhaseY) { set(fxState.value.copy(bevelTexturePhaseY = it)) }
                    ScaleRow(tr("Scale"), fx.bevelTextureScale, sliderMaxPercent = 300f, maxPercent = 1000f) {
                        set(fxState.value.copy(bevelTextureScale = it))
                    }
                    SignedPercentRow(tr("Depth"), fx.bevelTextureDepth) { set(fxState.value.copy(bevelTextureDepth = it)) }
                    CheckRow(tr("Invert"), fx.bevelTextureInvert) { set(fxState.value.copy(bevelTextureInvert = it)) }
                }
                FxPage.STROKE -> StrokePage(vm, fxState, set)
                FxPage.INNER_SHADOW -> ShadowPage(
                    vm, fx.globalLightAngle, true, setGlobalAngle,
                    ShadowVals(
                        fx.innerShadowBlend, fx.innerShadowOpacity, fx.innerShadowR, fx.innerShadowG, fx.innerShadowB,
                        fx.innerShadowAngle, fx.innerShadowUseGlobalLight, fx.innerShadowDistance,
                        fx.innerShadowSpread, fx.innerShadowBlur, fx.innerShadowContour,
                        fx.innerShadowContourPoints, fx.innerShadowAntialias, fx.innerShadowNoise,
                    ),
                ) { v ->
                    set(
                        fxState.value.copy(
                            innerShadowBlend = v.blend, innerShadowOpacity = v.opacity,
                            innerShadowR = v.r, innerShadowG = v.g, innerShadowB = v.b,
                            innerShadowAngle = v.angle, innerShadowUseGlobalLight = v.useGlobalLight,
                            innerShadowDistance = v.distance, innerShadowSpread = v.spread,
                            innerShadowBlur = v.size, innerShadowContour = v.contour,
                            innerShadowContourPoints = v.contourPoints,
                            innerShadowAntialias = v.antialias, innerShadowNoise = v.noise,
                        ),
                    )
                }
                FxPage.DROP_SHADOW -> ShadowPage(
                    vm, fx.globalLightAngle, false, setGlobalAngle,
                    ShadowVals(
                        fx.dropShadowBlend, fx.dropShadowOpacity, fx.dropShadowR, fx.dropShadowG, fx.dropShadowB,
                        fx.dropShadowAngle, fx.dropShadowUseGlobalLight, fx.dropShadowDistance,
                        fx.dropShadowSpread, fx.dropShadowBlur, fx.dropShadowContour,
                        fx.dropShadowContourPoints, fx.dropShadowAntialias, fx.dropShadowNoise,
                    ),
                ) { v ->
                    set(
                        fxState.value.copy(
                            dropShadowBlend = v.blend, dropShadowOpacity = v.opacity,
                            dropShadowR = v.r, dropShadowG = v.g, dropShadowB = v.b,
                            dropShadowAngle = v.angle, dropShadowUseGlobalLight = v.useGlobalLight,
                            dropShadowDistance = v.distance, dropShadowSpread = v.spread,
                            dropShadowBlur = v.size, dropShadowContour = v.contour,
                            dropShadowContourPoints = v.contourPoints,
                            dropShadowAntialias = v.antialias, dropShadowNoise = v.noise,
                        ),
                    )
                }
                FxPage.INNER_GLOW -> GlowPage(
                    vm, true,
                    GlowVals(
                        fx.innerGlowBlend, fx.innerGlowOpacity, fx.innerGlowNoise, fx.innerGlowFillType,
                        fx.innerGlowR, fx.innerGlowG, fx.innerGlowB,
                        fx.innerGlowColorBR, fx.innerGlowColorBG, fx.innerGlowColorBB,
                        fx.innerGlowTechnique, fx.innerGlowSource, fx.innerGlowChoke, fx.innerGlowRadius,
                        fx.innerGlowContour, fx.innerGlowContourPoints,
                        fx.innerGlowAntialias, fx.innerGlowRange, fx.innerGlowJitter,
                    ),
                ) { v ->
                    set(
                        fxState.value.copy(
                            innerGlowBlend = v.blend, innerGlowOpacity = v.opacity, innerGlowNoise = v.noise,
                            innerGlowFillType = v.fillType, innerGlowR = v.r, innerGlowG = v.g, innerGlowB = v.b,
                            innerGlowColorBR = v.r2, innerGlowColorBG = v.g2, innerGlowColorBB = v.b2,
                            innerGlowTechnique = v.technique, innerGlowSource = v.source,
                            innerGlowChoke = v.choke, innerGlowRadius = v.size, innerGlowContour = v.contour,
                            innerGlowContourPoints = v.contourPoints,
                            innerGlowAntialias = v.antialias, innerGlowRange = v.range, innerGlowJitter = v.jitter,
                        ),
                    )
                }
                FxPage.OUTER_GLOW -> GlowPage(
                    vm, false,
                    GlowVals(
                        fx.outerGlowBlend, fx.outerGlowOpacity, fx.outerGlowNoise, fx.outerGlowFillType,
                        fx.outerGlowR, fx.outerGlowG, fx.outerGlowB,
                        fx.outerGlowColorBR, fx.outerGlowColorBG, fx.outerGlowColorBB,
                        fx.outerGlowTechnique, 0.toUByte(), fx.outerGlowChoke, fx.outerGlowRadius,
                        fx.outerGlowContour, fx.outerGlowContourPoints,
                        fx.outerGlowAntialias, fx.outerGlowRange, fx.outerGlowJitter,
                    ),
                ) { v ->
                    set(
                        fxState.value.copy(
                            outerGlowBlend = v.blend, outerGlowOpacity = v.opacity, outerGlowNoise = v.noise,
                            outerGlowFillType = v.fillType, outerGlowR = v.r, outerGlowG = v.g, outerGlowB = v.b,
                            outerGlowColorBR = v.r2, outerGlowColorBG = v.g2, outerGlowColorBB = v.b2,
                            outerGlowTechnique = v.technique, outerGlowChoke = v.choke,
                            outerGlowRadius = v.size, outerGlowContour = v.contour,
                            outerGlowContourPoints = v.contourPoints,
                            outerGlowAntialias = v.antialias, outerGlowRange = v.range, outerGlowJitter = v.jitter,
                        ),
                    )
                }
                FxPage.SATIN -> {
                    BlendRow(vm, tr("Blend Mode"), fx.satinBlend) { set(fxState.value.copy(satinBlend = it)) }
                    PercentRow(tr("Opacity"), fx.satinOpacity) { set(fxState.value.copy(satinOpacity = it)) }
                    ColourRow(vm, tr("Colour"), fx.satinR, fx.satinG, fx.satinB) { r, g, b ->
                        set(fxState.value.copy(satinR = r, satinG = g, satinB = b))
                    }
                    AngleRow(tr("Angle"), fx.satinAngle) { set(fxState.value.copy(satinAngle = it)) }
                    PxRow(tr("Distance"), fx.satinDistance, 100f) { set(fxState.value.copy(satinDistance = it)) }
                    PxRow(tr("Size"), fx.satinSize, 100f) { set(fxState.value.copy(satinSize = it)) }
                    ContourRow(
                        tr("Contour"), fx.satinContour.toInt(), fx.satinContourPoints,
                        onPreset = { set(fxState.value.copy(satinContour = it.toUByte(), satinContourPoints = emptyList())) },
                        onPoints = { set(fxState.value.copy(satinContourPoints = it)) },
                    )
                    CheckRow(tr("Anti-aliased"), fx.satinAntialias) { set(fxState.value.copy(satinAntialias = it)) }
                    CheckRow(tr("Invert"), fx.satinInvert) { set(fxState.value.copy(satinInvert = it)) }
                }
                FxPage.COLOUR_OVERLAY -> {
                    BlendRow(vm, tr("Blend Mode"), fx.colorOverlayBlend) { set(fxState.value.copy(colorOverlayBlend = it)) }
                    PercentRow(tr("Opacity"), fx.colorOverlayOpacity) { set(fxState.value.copy(colorOverlayOpacity = it)) }
                    ColourRow(vm, tr("Colour"), fx.colorOverlayR, fx.colorOverlayG, fx.colorOverlayB) { r, g, b ->
                        set(fxState.value.copy(colorOverlayR = r, colorOverlayG = g, colorOverlayB = b))
                    }
                }
                FxPage.GRADIENT_OVERLAY -> {
                    BlendRow(vm, tr("Blend Mode"), fx.gradientOverlayBlend) { set(fxState.value.copy(gradientOverlayBlend = it)) }
                    PercentRow(tr("Opacity"), fx.gradientOverlayOpacity) { set(fxState.value.copy(gradientOverlayOpacity = it)) }
                    ColourRow(vm, tr("Gradient Start Colour"), fx.gradientAR, fx.gradientAG, fx.gradientAB) { r, g, b ->
                        set(fxState.value.copy(gradientAR = r, gradientAG = g, gradientAB = b))
                    }
                    ColourRow(vm, tr("Gradient End Colour"), fx.gradientBR, fx.gradientBG, fx.gradientBB) { r, g, b ->
                        set(fxState.value.copy(gradientBR = r, gradientBG = g, gradientBB = b))
                    }
                    ChoiceRow(
                        tr("Style"),
                        listOf(tr("Linear"), tr("Radial"), tr("Angle"), tr("Reflected"), tr("Diamond")),
                        fx.gradientOverlayStyle.toInt(),
                    ) { set(fxState.value.copy(gradientOverlayStyle = it.toUByte())) }
                    AngleRow(tr("Angle"), fx.gradientOverlayAngle) { set(fxState.value.copy(gradientOverlayAngle = it)) }
                    ScaleRow(tr("Scale"), fx.gradientOverlayScale, sliderMaxPercent = 150f, maxPercent = 150f) {
                        set(fxState.value.copy(gradientOverlayScale = it))
                    }
                    CheckRow(tr("Reverse"), fx.gradientOverlayReverse) { set(fxState.value.copy(gradientOverlayReverse = it)) }
                    CheckRow(tr("Dither"), fx.gradientOverlayDither) { set(fxState.value.copy(gradientOverlayDither = it)) }
                    CheckRow(tr("Align with Layer"), fx.gradientOverlayAlignLayer) {
                        set(fxState.value.copy(gradientOverlayAlignLayer = it))
                    }
                }
                FxPage.PATTERN_OVERLAY -> {
                    BlendRow(vm, tr("Blend Mode"), fx.patternOverlayBlend) { set(fxState.value.copy(patternOverlayBlend = it)) }
                    PercentRow(tr("Opacity"), fx.patternOverlayOpacity) { set(fxState.value.copy(patternOverlayOpacity = it)) }
                    PatternImageRow(
                        vm, fx.patternOverlayImage, fx.patternOverlayImageName,
                        onClear = { set(fxState.value.copy(patternOverlayImage = "", patternOverlayImageName = "")) },
                    ) { current, id, name -> current.copy(patternOverlayImage = id, patternOverlayImageName = name) }
                    ChoiceRow(tr("Pattern"), patternNames(), fx.patternOverlayPatternId.toInt()) {
                        set(fxState.value.copy(patternOverlayPatternId = it.toUByte(), patternOverlayImage = "", patternOverlayImageName = ""))
                    }
                    ScaleRow(tr("Scale"), fx.patternOverlayScale, sliderMaxPercent = 300f, maxPercent = 1000f) {
                        set(fxState.value.copy(patternOverlayScale = it))
                    }
                    AngleRow(tr("Angle"), fx.patternOverlayAngle) { set(fxState.value.copy(patternOverlayAngle = it)) }
                    PhaseRow(tr("Phase X"), fx.patternOverlayPhaseX) { set(fxState.value.copy(patternOverlayPhaseX = it)) }
                    PhaseRow(tr("Phase Y"), fx.patternOverlayPhaseY) { set(fxState.value.copy(patternOverlayPhaseY = it)) }
                }
            }
        }
    }
}

/**
 * Blending Options, Photoshop's page: the layer's own blending, Bevel and Emboss,
 * Advanced Blending, and Blend If, in that order.
 */
@Composable
private fun BlendingPage(
    vm: CanvasViewModel,
    fxState: State<LayerFxInfo>,
    layerOpacity: Float,
    onLayerOpacity: (Float) -> Unit,
    layerBlend: UInt,
    onLayerBlend: (UInt) -> Unit,
    set: (LayerFxInfo) -> Unit,
    setGlobalAngle: (Float) -> Unit,
) {
    val fx = fxState.value
    SectionLabel(tr("Blending"))
    BlendRow(vm, tr("Blend Mode"), layerBlend, onLayerBlend)
    PercentRow(tr("Opacity"), layerOpacity) { onLayerOpacity(it) }
    PercentRow(tr("Fill Opacity"), fx.fillOpacity) { set(fxState.value.copy(fillOpacity = it)) }
    SectionLabel(tr("Bevel and Emboss"))
    BevelPage(vm, fxState, set, setGlobalAngle)
    SectionLabel(tr("Advanced Blending"))
    ChannelsRow(fxState, set)
    ChoiceRow(
        tr("Knockout"),
        listOf(tr("None"), tr("Shallow"), tr("Deep")),
        fx.knockout.toInt(),
    ) { set(fxState.value.copy(knockout = it.toUByte())) }
    CheckRow(tr("Blend Interior Effects as Group"), fx.blendInteriorAsGroup) {
        set(fxState.value.copy(blendInteriorAsGroup = it))
    }
    CheckRow(tr("Blend Clipped Layers as Group"), fx.blendClippedAsGroup) {
        set(fxState.value.copy(blendClippedAsGroup = it))
    }
    CheckRow(tr("Transparency Shapes Layer"), fx.transparencyShapesLayer) {
        set(fxState.value.copy(transparencyShapesLayer = it))
    }
    CheckRow(tr("Layer Mask Hides Effects"), fx.layerMaskHidesEffects) {
        set(fxState.value.copy(layerMaskHidesEffects = it))
    }
    SectionLabel(tr("Blend If"))
    ChoiceRow(
        tr("Channel"),
        listOf(tr("Gray"), tr("Red"), tr("Green"), tr("Blue")),
        fx.blendIfChannel.toInt(),
    ) { set(fxState.value.copy(blendIfChannel = it.toUByte())) }
    BlendIfRow(
        tr("This Layer"),
        listOf(fx.blendIfThis0, fx.blendIfThis1, fx.blendIfThis2, fx.blendIfThis3),
    ) { v ->
        set(
            fxState.value.copy(
                blendIfThis0 = v[0], blendIfThis1 = v[1],
                blendIfThis2 = v[2], blendIfThis3 = v[3],
            ),
        )
    }
    BlendIfRow(
        tr("Underlying Layer"),
        listOf(fx.blendIfUnder0, fx.blendIfUnder1, fx.blendIfUnder2, fx.blendIfUnder3),
    ) { v ->
        set(
            fxState.value.copy(
                blendIfUnder0 = v[0], blendIfUnder1 = v[1],
                blendIfUnder2 = v[2], blendIfUnder3 = v[3],
            ),
        )
    }
    Text(
        tr("Drag a handle to move the pair; hold Alt or long-press a handle to split it."),
        color = FxDimInk, fontSize = 13.sp,
        modifier = Modifier.padding(horizontal = 10.dp, vertical = 2.dp),
    )
    Spacer(Modifier.height(8.dp))
}

/** Advanced Blending's Channels: the R, G and B boxes on one row. */
@Composable
private fun ChannelsRow(fxState: State<LayerFxInfo>, set: (LayerFxInfo) -> Unit) {
    val fx = fxState.value
    Row(
        Modifier.fillMaxWidth().heightIn(min = 42.dp).padding(horizontal = 10.dp, vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(tr("Channels"), color = FxSheetInk, fontSize = 15.sp, maxLines = 1, modifier = Modifier.weight(1f))
        ChannelCheck("R", fx.blendChannelR) { set(fxState.value.copy(blendChannelR = it)) }
        Spacer(Modifier.width(12.dp))
        ChannelCheck("G", fx.blendChannelG) { set(fxState.value.copy(blendChannelG = it)) }
        Spacer(Modifier.width(12.dp))
        ChannelCheck("B", fx.blendChannelB) { set(fxState.value.copy(blendChannelB = it)) }
    }
}

@Composable
private fun ChannelCheck(label: String, checked: Boolean, onChange: (Boolean) -> Unit) {
    Row(
        Modifier.clip(RoundedCornerShape(6.dp)).clickable { onChange(!checked) }
            .padding(horizontal = 4.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        FxCheckBox(checked, onChange)
        Spacer(Modifier.width(6.dp))
        Text(label, color = FxSheetInk, fontSize = 15.sp, maxLines = 1)
    }
}

/**
 * One Blend If band: a black-to-white bar with four triangle handles under it (dark
 * outer/inner, light inner/outer), as Photoshop's sliders: a pair drags together
 * keeping its gap, and Alt — or a long press, for touch — splits it so one handle
 * drags alone, clamped between its neighbours so the four stay in order. The values
 * read as the two pairs, dark then light.
 */
@Composable
private fun BlendIfRow(label: String, values: List<UByte>, onChange: (List<UByte>) -> Unit) {
    // the row's own copy while dragging: the handles follow the finger at once, but
    // the panel state (and with it the whole dialog's recomposition and the canvas
    // preview) is committed at most once a frame, latest values winning, and once
    // more on release so nothing is lost
    var local by remember { mutableStateOf(values) }
    var dragging by remember { mutableStateOf(false) }
    if (!dragging && local != values) local = values
    val current by rememberUpdatedState(local)
    val change by rememberUpdatedState(onChange)
    val scope = rememberCoroutineScope()
    val commitGate = remember { FxApplyGate() }
    fun commit(next: List<UByte>, settle: Boolean = false) {
        local = next
        if (settle) {
            commitGate.job?.cancel()
            commitGate.job = null
            change(next)
            return
        }
        if (commitGate.job?.isActive == true) return
        commitGate.job = scope.launch {
            withFrameNanos { }
            commitGate.job = null
            change(local)
        }
    }
    var active by remember { mutableStateOf<Int?>(null) }
    Column(Modifier.fillMaxWidth().padding(horizontal = 10.dp, vertical = 6.dp)) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text(label, color = FxSheetInk, fontSize = 15.sp, maxLines = 1, modifier = Modifier.weight(1f))
            Text(
                "${local[0].toInt()}/${local[1].toInt()} · ${local[2].toInt()}/${local[3].toInt()}",
                color = FxDimInk, fontSize = 13.sp, maxLines = 1,
            )
        }
        Canvas(
            Modifier.fillMaxWidth().height(46.dp).padding(top = 4.dp)
                .pointerInput(Unit) {
                    val inset = 9.dp.toPx()
                    fun valueAt(x: Float): Float =
                        ((x - inset) / (size.width - 2f * inset).coerceAtLeast(1f) * 255f)
                            .coerceIn(0f, 255f)
                    fun move(index: Int, x: Float) {
                        val vals = current
                        val low = if (index > 0) vals[index - 1].toInt() else 0
                        val high = if (index < 3) vals[index + 1].toInt() else 255
                        val next = valueAt(x).roundToInt().coerceIn(low, high)
                        if (next != vals[index].toInt()) {
                            commit(vals.mapIndexed { i, v -> if (i == index) next.toUByte() else v })
                        }
                    }
                    awaitEachGesture {
                        val firstEvent = awaitPointerEvent(PointerEventPass.Initial)
                        val down = firstEvent.changes.firstOrNull { it.pressed } ?: return@awaitEachGesture
                        down.consume()
                        dragging = true
                        val at = valueAt(down.position.x)
                        val nearest = current.indices.minOf { abs(current[it].toInt() - at) }
                        val tied = current.indices.filter { abs(current[it].toInt() - at) == nearest }
                        // Photoshop's handles: a pair drags together, keeping its gap,
                        // and only Alt (or a long press, for touch) splits it so one
                        // handle drags alone. Stacked handles (an unsplit pair) split
                        // by the drag's direction, right taking the inner one and left
                        // the outer, so neither is stuck against the other.
                        val stacked = tied.size > 1 &&
                            tied.all { current[it] == current[tied.first()] }
                        var split = firstEvent.keyboardModifiers.isAltPressed
                        var index: Int? = when {
                            stacked -> null
                            at >= current[tied.first()].toInt() -> tied.last()
                            else -> tied.first()
                        }
                        // the pair the nearest handle belongs to, and where the finger
                        // took it, so the pair does not jump to the finger
                        val pair = if ((index ?: tied.first()) < 2) 0 else 2
                        val pairStart = current[pair].toInt()
                        var moved = false
                        val longPressAt = down.uptimeMillis + viewConfiguration.longPressTimeoutMillis
                        fun movePair(x: Float) {
                            val vals = current
                            val gap = vals[pair + 1].toInt() - vals[pair].toInt()
                            val low = if (pair == 0) 0 else vals[1].toInt()
                            val high = (if (pair == 0) vals[2].toInt() else 255) - gap
                            val first = (pairStart + valueAt(x) - at)
                                .roundToInt().coerceIn(low, high.coerceAtLeast(low))
                            if (first != vals[pair].toInt()) {
                                commit(
                                    vals.mapIndexed { i, v ->
                                        when (i) {
                                            pair -> first.toUByte()
                                            pair + 1 -> (first + gap).toUByte()
                                            else -> v
                                        }
                                    },
                                )
                            }
                        }
                        if (split) {
                            active = index
                            index?.let { move(it, down.position.x) }
                        }
                        while (true) {
                            // a still finger held past the long-press time splits the
                            // pair for this drag, as Alt does
                            val event = if (!split && !moved) {
                                val wait = longPressAt - System.currentTimeMillis()
                                if (wait <= 0) null
                                else withTimeoutOrNull(wait) { awaitPointerEvent() }
                            } else {
                                awaitPointerEvent()
                            }
                            if (event == null) {
                                split = true
                                active = index
                                continue
                            }
                            val c = event.changes.firstOrNull { it.id == down.id } ?: break
                            if (!c.pressed) break
                            if (event.keyboardModifiers.isAltPressed) split = true
                            if (abs(c.position.x - down.position.x) > viewConfiguration.touchSlop) {
                                moved = true
                            }
                            if (split) {
                                if (index == null) {
                                    val dx = c.position.x - down.position.x
                                    if (abs(dx) > 2.dp.toPx()) {
                                        index = if (dx > 0f) tied.last() else tied.first()
                                        active = index
                                    }
                                }
                                index?.let { move(it, c.position.x) }
                            } else if (moved) {
                                active = index
                                movePair(c.position.x)
                            }
                            c.consume()
                        }
                        active = null
                        dragging = false
                        commit(local, settle = true)
                    }
                },
        ) {
            val inset = 9.dp.toPx()
            val barTop = 2.dp.toPx()
            val barHeight = 16.dp.toPx()
            val barWidth = (size.width - 2f * inset).coerceAtLeast(1f)
            drawRect(
                Brush.horizontalGradient(
                    listOf(Color.Black, Color.White),
                    startX = inset, endX = inset + barWidth,
                ),
                topLeft = Offset(inset, barTop),
                size = Size(barWidth, barHeight),
            )
            drawRect(
                Pc.Divider, topLeft = Offset(inset, barTop), size = Size(barWidth, barHeight),
                style = Stroke(width = 1.dp.toPx()),
            )
            local.forEachIndexed { index, v ->
                val cx = inset + barWidth * (v.toInt() / 255f)
                val apexY = barTop + barHeight + 2.dp.toPx()
                val baseY = apexY + 13.dp.toPx()
                val half = 7.dp.toPx()
                val path = Path().apply {
                    moveTo(cx, apexY)
                    lineTo(cx - half, baseY)
                    lineTo(cx + half, baseY)
                    close()
                }
                drawPath(path, if (index < 2) Color(0xFF2A2A2A) else Color.White)
                drawPath(
                    path,
                    if (active == index) Pc.Accent else FxDimInk,
                    style = Stroke(width = if (active == index) 2.dp.toPx() else 1.dp.toPx()),
                )
            }
        }
    }
}

@Composable
private fun BevelPage(
    vm: CanvasViewModel,
    fxState: State<LayerFxInfo>,
    set: (LayerFxInfo) -> Unit,
    setGlobalAngle: (Float) -> Unit,
) {
    val fx = fxState.value
    SectionLabel(tr("Structure"))
    ChoiceRow(
        tr("Style"),
        listOf(
            tr("Outer Bevel"), tr("Inner Bevel"), tr("Emboss"),
            tr("Pillow Emboss"), tr("Stroke Emboss"),
        ),
        fx.bevelStyle.toInt(),
    ) { set(fxState.value.copy(bevelStyle = it.toUByte())) }
    ChoiceRow(
        tr("Technique"),
        listOf(tr("Smooth"), tr("Chisel Hard"), tr("Chisel Soft")),
        fx.bevelTechnique.toInt(),
    ) { set(fxState.value.copy(bevelTechnique = it.toUByte())) }
    // depth is 0..10 in the core, shown as Photoshop's 0..1000%
    FxSliderRow(
        tr("Depth"), (fx.bevelDepth / 10f).coerceIn(0f, 1f), "%.0f%%".format(fx.bevelDepth * 100f),
        fromMiddle = false,
        numeric = remember(fx.bevelDepth, set) {
            NumericSpec((fx.bevelDepth * 100f).toDouble(), 0.0, 1000.0, 0, "%") {
                set(fxState.value.copy(bevelDepth = (it / 100.0).toFloat()))
            }
        },
    ) { v -> set(fxState.value.copy(bevelDepth = v * 10f)) }
    RadioRow(tr("Direction"), listOf(tr("Up"), tr("Down")), if (fx.bevelDirectionUp) 0 else 1) {
        set(fxState.value.copy(bevelDirectionUp = it == 0))
    }
    PxRow(tr("Size"), fx.bevelSize, 50f) { set(fxState.value.copy(bevelSize = it)) }
    PxRow(tr("Soften"), fx.bevelSoften, 50f) { set(fxState.value.copy(bevelSoften = it)) }
    SectionLabel(tr("Shading"))
    // Angle with its dial and Use Global Light beside it, as Photoshop lays them out
    Row(Modifier.fillMaxWidth().padding(horizontal = 10.dp), verticalAlignment = Alignment.CenterVertically) {
        AngleDial(if (fx.bevelUseGlobalLight) fx.globalLightAngle else fx.bevelAngle) { degrees ->
            if (fxState.value.bevelUseGlobalLight) setGlobalAngle(degrees) else set(fxState.value.copy(bevelAngle = degrees))
        }
        Column(Modifier.weight(1f)) {
            AngleRow(tr("Angle"), if (fx.bevelUseGlobalLight) fx.globalLightAngle else fx.bevelAngle) { degrees ->
                if (fxState.value.bevelUseGlobalLight) setGlobalAngle(degrees) else set(fxState.value.copy(bevelAngle = degrees))
            }
            CheckRow(tr("Use Global Light"), fx.bevelUseGlobalLight) { use ->
                set(fxState.value.copy(bevelUseGlobalLight = use, bevelAngle = if (use) fxState.value.globalLightAngle else fxState.value.bevelAngle))
            }
        }
    }
    AngleRow(tr("Altitude"), fx.bevelAltitude, maxDegrees = 90f) { set(fxState.value.copy(bevelAltitude = it)) }
    ContourRow(
        tr("Gloss Contour"), fx.bevelGlossContour.toInt(), fx.bevelGlossContourPoints,
        onPreset = { set(fxState.value.copy(bevelGlossContour = it.toUByte(), bevelGlossContourPoints = emptyList())) },
        onPoints = { set(fxState.value.copy(bevelGlossContourPoints = it)) },
    )
    CheckRow(tr("Anti-aliased"), fx.bevelAntialias) { set(fxState.value.copy(bevelAntialias = it)) }
    // Highlight and Shadow are two groups of their own: mode and colour on one row,
    // and under each its own Opacity slider — not one shared opacity
    BlendColourRow(
        vm, tr("Highlight Mode"), fx.bevelHighlightBlend,
        fx.bevelHighlightR, fx.bevelHighlightG, fx.bevelHighlightB,
        onBlend = { set(fxState.value.copy(bevelHighlightBlend = it)) },
    ) { r, g, b -> set(fxState.value.copy(bevelHighlightR = r, bevelHighlightG = g, bevelHighlightB = b)) }
    PercentRow(tr("Opacity"), fx.bevelHighlightOpacity) { set(fxState.value.copy(bevelHighlightOpacity = it)) }
    BlendColourRow(
        vm, tr("Shadow Mode"), fx.bevelShadowBlend,
        fx.bevelShadowR, fx.bevelShadowG, fx.bevelShadowB,
        onBlend = { set(fxState.value.copy(bevelShadowBlend = it)) },
    ) { r, g, b -> set(fxState.value.copy(bevelShadowR = r, bevelShadowG = g, bevelShadowB = b)) }
    PercentRow(tr("Opacity"), fx.bevelShadowOpacity) { set(fxState.value.copy(bevelShadowOpacity = it)) }
}

@Composable
private fun StrokePage(vm: CanvasViewModel, fxState: State<LayerFxInfo>, set: (LayerFxInfo) -> Unit) {
    val fx = fxState.value
    PxRow(tr("Size"), fx.strokeSize, 50f) { set(fxState.value.copy(strokeSize = it)) }
    ChoiceRow(
        tr("Position"),
        listOf(tr("Outside"), tr("Inside"), tr("Center")),
        fx.strokePosition.toInt(),
    ) { set(fxState.value.copy(strokePosition = it.toUByte())) }
    BlendRow(vm, tr("Blend Mode"), fx.strokeBlend) { set(fxState.value.copy(strokeBlend = it)) }
    PercentRow(tr("Opacity"), fx.strokeOpacity) { set(fxState.value.copy(strokeOpacity = it)) }
    ChoiceRow(
        tr("Fill Type"),
        listOf(tr("Colour"), tr("Gradient"), tr("Pattern")),
        fx.strokeFillType.toInt(),
    ) { set(fxState.value.copy(strokeFillType = it.toUByte())) }
    when (fx.strokeFillType.toInt()) {
        1 -> {
            ColourRow(vm, tr("Gradient Start Colour"), fx.strokeGradientAR, fx.strokeGradientAG, fx.strokeGradientAB) { r, g, b ->
                set(fxState.value.copy(strokeGradientAR = r, strokeGradientAG = g, strokeGradientAB = b))
            }
            ColourRow(vm, tr("Gradient End Colour"), fx.strokeGradientBR, fx.strokeGradientBG, fx.strokeGradientBB) { r, g, b ->
                set(fxState.value.copy(strokeGradientBR = r, strokeGradientBG = g, strokeGradientBB = b))
            }
            AngleRow(tr("Angle"), fx.strokeGradientAngle) { set(fxState.value.copy(strokeGradientAngle = it)) }
            ScaleRow(tr("Scale"), fx.strokeGradientScale, sliderMaxPercent = 150f, maxPercent = 150f) {
                set(fxState.value.copy(strokeGradientScale = it))
            }
            CheckRow(tr("Reverse"), fx.strokeGradientReverse) { set(fxState.value.copy(strokeGradientReverse = it)) }
        }
        2 -> {
            PatternImageRow(
                vm, fx.strokePatternImage, fx.strokePatternImageName,
                onClear = { set(fxState.value.copy(strokePatternImage = "", strokePatternImageName = "")) },
            ) { current, id, name -> current.copy(strokePatternImage = id, strokePatternImageName = name) }
            ChoiceRow(tr("Pattern"), patternNames(), fx.strokePatternId.toInt()) {
                set(fxState.value.copy(strokePatternId = it.toUByte(), strokePatternImage = "", strokePatternImageName = ""))
            }
            ScaleRow(tr("Scale"), fx.strokePatternScale, sliderMaxPercent = 300f, maxPercent = 1000f) {
                set(fxState.value.copy(strokePatternScale = it))
            }
            AngleRow(tr("Angle"), fx.strokePatternAngle) { set(fxState.value.copy(strokePatternAngle = it)) }
            PhaseRow(tr("Phase X"), fx.strokePatternPhaseX) { set(fxState.value.copy(strokePatternPhaseX = it)) }
            PhaseRow(tr("Phase Y"), fx.strokePatternPhaseY) { set(fxState.value.copy(strokePatternPhaseY = it)) }
        }
        else -> ColourRow(vm, tr("Colour"), fx.strokeR, fx.strokeG, fx.strokeB) { r, g, b ->
            set(fxState.value.copy(strokeR = r, strokeG = g, strokeB = b))
        }
    }
}

/** A shadow's settings as the page shows them (inner and drop share the shape). */
private data class ShadowVals(
    val blend: UInt, val opacity: Float, val r: Float, val g: Float, val b: Float,
    val angle: Float, val useGlobalLight: Boolean, val distance: Float, val spread: Float,
    val size: Float, val contour: UByte, val contourPoints: List<Float>,
    val antialias: Boolean, val noise: Float,
)

@Composable
private fun ShadowPage(
    vm: CanvasViewModel,
    globalLightAngle: Float,
    inner: Boolean,
    setGlobalAngle: (Float) -> Unit,
    v: ShadowVals,
    apply: (ShadowVals) -> Unit,
) {
    SectionLabel(tr("Structure"))
    BlendRow(vm, tr("Blend Mode"), v.blend) { apply(v.copy(blend = it)) }
    PercentRow(tr("Opacity"), v.opacity) { apply(v.copy(opacity = it)) }
    ColourRow(vm, tr("Colour"), v.r, v.g, v.b) { r, g, b -> apply(v.copy(r = r, g = g, b = b)) }
    AngleGlobalRows(
        v.angle, v.useGlobalLight, globalLightAngle, setGlobalAngle,
        onOwnAngle = { apply(v.copy(angle = it)) },
        onUseGlobal = { use ->
            apply(v.copy(useGlobalLight = use, angle = if (use) globalLightAngle else v.angle))
        },
    )
    PxRow(tr("Distance"), v.distance, 100f) { apply(v.copy(distance = it)) }
    // Photoshop calls the inner shadow's spread Choke, the drop shadow's Spread
    PercentRow(if (inner) tr("Choke") else tr("Spread"), v.spread) { apply(v.copy(spread = it)) }
    PxRow(tr("Size"), v.size, 50f) { apply(v.copy(size = it)) }
    SectionLabel(tr("Quality"))
    ContourRow(
        tr("Contour"), v.contour.toInt(), v.contourPoints,
        onPreset = { apply(v.copy(contour = it.toUByte(), contourPoints = emptyList())) },
        onPoints = { apply(v.copy(contourPoints = it)) },
    )
    CheckRow(tr("Anti-aliased"), v.antialias) { apply(v.copy(antialias = it)) }
    PercentRow(tr("Noise"), v.noise) { apply(v.copy(noise = it)) }
}

/** A glow's settings as the page shows them (inner and outer share the shape). */
private data class GlowVals(
    val blend: UInt, val opacity: Float, val noise: Float, val fillType: UByte,
    val r: Float, val g: Float, val b: Float, val r2: Float, val g2: Float, val b2: Float,
    val technique: UByte, val source: UByte, val choke: Float, val size: Float,
    val contour: UByte, val contourPoints: List<Float>,
    val antialias: Boolean, val range: Float, val jitter: Float,
)

@Composable
private fun GlowPage(
    vm: CanvasViewModel,
    inner: Boolean,
    v: GlowVals,
    apply: (GlowVals) -> Unit,
) {
    SectionLabel(tr("Structure"))
    BlendRow(vm, tr("Blend Mode"), v.blend) { apply(v.copy(blend = it)) }
    PercentRow(tr("Opacity"), v.opacity) { apply(v.copy(opacity = it)) }
    PercentRow(tr("Noise"), v.noise) { apply(v.copy(noise = it)) }
    ChoiceRow(tr("Fill Type"), listOf(tr("Colour"), tr("Gradient")), v.fillType.toInt()) {
        apply(v.copy(fillType = it.toUByte()))
    }
    if (v.fillType.toInt() == 1) {
        ColourRow(vm, tr("Gradient Start Colour"), v.r, v.g, v.b) { r, g, b -> apply(v.copy(r = r, g = g, b = b)) }
        ColourRow(vm, tr("Gradient End Colour"), v.r2, v.g2, v.b2) { r, g, b -> apply(v.copy(r2 = r, g2 = g, b2 = b)) }
    } else {
        ColourRow(vm, tr("Colour"), v.r, v.g, v.b) { r, g, b -> apply(v.copy(r = r, g = g, b = b)) }
    }
    SectionLabel(tr("Elements"))
    ChoiceRow(tr("Technique"), listOf(tr("Softer"), tr("Precise")), v.technique.toInt()) {
        apply(v.copy(technique = it.toUByte()))
    }
    if (inner) {
        RadioRow(tr("Source"), listOf(tr("Edge"), tr("Centre")), v.source.toInt()) {
            apply(v.copy(source = it.toUByte()))
        }
    }
    // Photoshop calls the outer glow's choke Spread, the inner glow's Choke
    PercentRow(if (inner) tr("Choke") else tr("Spread"), v.choke) { apply(v.copy(choke = it)) }
    PxRow(tr("Size"), v.size, 100f) { apply(v.copy(size = it)) }
    SectionLabel(tr("Quality"))
    ContourRow(
        tr("Contour"), v.contour.toInt(), v.contourPoints,
        onPreset = { apply(v.copy(contour = it.toUByte(), contourPoints = emptyList())) },
        onPoints = { apply(v.copy(contourPoints = it)) },
    )
    CheckRow(tr("Anti-aliased"), v.antialias) { apply(v.copy(antialias = it)) }
    PercentRow(tr("Range"), v.range) { apply(v.copy(range = it)) }
    PercentRow(tr("Jitter"), v.jitter) { apply(v.copy(jitter = it)) }
}

/** The contour presets, by their index in the core. */
@Composable
private fun contourNames(): List<String> = listOf(
    tr("Linear"), tr("Cone"), tr("Inverted Cone"),
    tr("Ring"), tr("Double Ring"), tr("Rolling Slope"),
)

/** The built-in patterns, by their index in the core. */
@Composable
private fun patternNames(): List<String> = listOf(
    tr("Dots"), tr("Diagonal Stripes"), tr("Cross Lines"),
    tr("Checkerboard"), tr("Brick"), tr("Noise"),
)

/** Photoshop's light-angle dial: the dot stands where the light comes from, drag to turn it. */
@Composable
private fun AngleDial(degrees: Float, onChange: (Float) -> Unit) {
    val shown = ((degrees % 360f) + 360f) % 360f
    val rad = shown * PI.toFloat() / 180f
    val ink = FxSheetInk
    val dim = FxDimInk
    val accent = Pc.Accent
    Canvas(
        Modifier.size(56.dp).pointerInput(Unit) {
            detectDragGestures { change, _ ->
                change.consume()
                val dx = change.position.x - size.width / 2f
                val dy = change.position.y - size.height / 2f
                if (dx != 0f || dy != 0f) {
                    // 90° is from above, 120° from the upper left, 0° from the right
                    val turned = atan2(-dy, dx) * 180f / PI.toFloat()
                    onChange(((turned % 360f) + 360f) % 360f)
                }
            }
        },
    ) {
        val radius = size.minDimension / 2f - 4f
        drawCircle(dim, radius = radius, style = Stroke(width = 1.5f))
        drawCircle(
            accent, radius = 5f,
            center = Offset(
                center.x + radius * cos(rad),
                center.y - radius * sin(rad),
            ),
        )
        drawCircle(ink, radius = 2.5f, center = center)
    }
}

/** A blend mode dropdown with its colour swatch on the same row (Highlight/Shadow Mode). */
@Composable
private fun BlendColourRow(
    vm: CanvasViewModel,
    label: String,
    blend: UInt,
    r: Float, g: Float, b: Float,
    onBlend: (UInt) -> Unit,
    onColour: (Float, Float, Float) -> Unit,
) {
    val modes = vm.blendModeList
    val selected = modes.indexOfFirst { it.id == blend }.coerceAtLeast(0)
    var open by remember { mutableStateOf(false) }
    var picking by remember { mutableStateOf(false) }
    Row(
        Modifier.fillMaxWidth().height(48.dp).padding(horizontal = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, color = FxSheetInk, fontSize = 15.sp, maxLines = 1, modifier = Modifier.weight(1f))
        Box {
            Row(
                Modifier.clip(CircleShape).background(FxPillFill).clickable { open = true }
                    .padding(horizontal = 14.dp, vertical = 7.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(modes.getOrElse(selected) { modes.first() }.label, color = FxSheetInk, fontSize = 14.sp, maxLines = 1)
                Text("  ▾", color = FxDimInk, fontSize = 13.sp)
            }
            DropdownMenu(
                expanded = open, onDismissRequest = { open = false },
                modifier = Modifier.heightIn(max = 380.dp).background(FxCardFill),
            ) {
                modes.forEachIndexed { index, mode ->
                    DropdownMenuItem(
                        text = {
                            Text(
                                mode.label,
                                color = if (index == selected) Pc.Accent else FxSheetInk,
                                fontSize = 15.sp,
                                fontWeight = if (index == selected) FontWeight.SemiBold else FontWeight.Normal,
                            )
                        },
                        onClick = {
                            open = false
                            onBlend(mode.id)
                        },
                    )
                }
            }
        }
        Spacer(Modifier.width(10.dp))
        Box(
            Modifier.size(44.dp, 30.dp).clip(RoundedCornerShape(8.dp))
                .background(Color(r.coerceIn(0f, 1f), g.coerceIn(0f, 1f), b.coerceIn(0f, 1f)))
                .border(1.dp, Pc.Divider, RoundedCornerShape(8.dp))
                .clickable { picking = true },
        )
    }
    if (picking) {
        ColourPickDialog(vm, label, r, g, b, onColour) { picking = false }
    }
}

@Composable
private fun SectionLabel(label: String) {
    Text(
        label, color = FxDimInk, fontSize = 13.sp, fontWeight = FontWeight.SemiBold,
        modifier = Modifier.padding(start = 10.dp, top = 12.dp, bottom = 2.dp),
    )
}

@Composable
private fun CheckRow(label: String, checked: Boolean, onChange: (Boolean) -> Unit) {
    Row(
        Modifier.fillMaxWidth().heightIn(min = 42.dp).clickable { onChange(!checked) }
            .padding(horizontal = 10.dp, vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        FxCheckBox(checked, onChange)
        Spacer(Modifier.width(10.dp))
        Text(label, color = FxSheetInk, fontSize = 15.sp, modifier = Modifier.weight(1f))
    }
}

/** A labelled dropdown: the value in a pill, a tap lists the choices under it. */
@Composable
private fun ChoiceRow(label: String, options: List<String>, selected: Int, onSelect: (Int) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Row(
        Modifier.fillMaxWidth().height(46.dp).padding(horizontal = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, color = FxSheetInk, fontSize = 15.sp, maxLines = 1, modifier = Modifier.weight(1f))
        Box {
            Row(
                Modifier.clip(CircleShape).background(FxPillFill).clickable { open = true }
                    .padding(horizontal = 14.dp, vertical = 7.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(options.getOrElse(selected) { options.firstOrNull() ?: "" }, color = FxSheetInk, fontSize = 14.sp, maxLines = 1)
                Text("  ▾", color = FxDimInk, fontSize = 13.sp)
            }
            DropdownMenu(
                expanded = open, onDismissRequest = { open = false },
                modifier = Modifier.heightIn(max = 380.dp).background(FxCardFill),
            ) {
                options.forEachIndexed { index, name ->
                    DropdownMenuItem(
                        text = {
                            Text(
                                name,
                                color = if (index == selected) Pc.Accent else FxSheetInk,
                                fontSize = 15.sp,
                                fontWeight = if (index == selected) FontWeight.SemiBold else FontWeight.Normal,
                            )
                        },
                        onClick = {
                            open = false
                            onSelect(index)
                        },
                    )
                }
            }
        }
    }
}

/** A blend mode dropdown, named and numbered as the layers panel's list. */
@Composable
private fun BlendRow(vm: CanvasViewModel, label: String, current: UInt, onSelect: (UInt) -> Unit) {
    val modes = vm.blendModeList
    val labels = remember(modes) { modes.map { it.label } }
    val selected = modes.indexOfFirst { it.id == current }.coerceAtLeast(0)
    ChoiceRow(label, labels, selected) { index ->
        modes.getOrNull(index)?.let { onSelect(it.id) }
    }
}

/** A labelled pair of radio choices (Direction Up/Down, Source Edge/Center). */
@Composable
private fun RadioRow(label: String, options: List<String>, selected: Int, onSelect: (Int) -> Unit) {
    Row(
        Modifier.fillMaxWidth().height(46.dp).padding(horizontal = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, color = FxSheetInk, fontSize = 15.sp, maxLines = 1, modifier = Modifier.weight(1f))
        options.forEachIndexed { index, name ->
            Row(
                Modifier.clip(CircleShape)
                    .background(if (index == selected) FxSelectedFill else Color.Transparent)
                    .clickable { onSelect(index) }.padding(horizontal = 10.dp, vertical = 7.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    Modifier.size(18.dp).clip(CircleShape)
                        .border(1.5.dp, if (index == selected) Pc.Accent else FxDimInk, CircleShape),
                    contentAlignment = Alignment.Center,
                ) {
                    if (index == selected) {
                        Box(Modifier.size(10.dp).clip(CircleShape).background(Pc.Accent))
                    }
                }
                Spacer(Modifier.width(6.dp))
                Text(name, color = FxSheetInk, fontSize = 14.sp, maxLines = 1)
            }
        }
    }
}

/**
 * An effect's light angle with its Use Global Light switch: while the switch is on the angle
 * shown and changed is the global one, so every effect using it moves together.
 */
@Composable
private fun AngleGlobalRows(
    angle: Float,
    useGlobalLight: Boolean,
    globalLightAngle: Float,
    setGlobalAngle: (Float) -> Unit,
    onOwnAngle: (Float) -> Unit,
    onUseGlobal: (Boolean) -> Unit,
) {
    AngleRow(tr("Angle"), if (useGlobalLight) globalLightAngle else angle) { degrees ->
        if (useGlobalLight) setGlobalAngle(degrees) else onOwnAngle(degrees)
    }
    CheckRow(tr("Use Global Light"), useGlobalLight, onUseGlobal)
}

/**
 * The fx panel's slider, Photoshop's shape: label at the left, a thin track with a
 * downward triangle thumb riding over it in the middle, the value at the right (tap it
 * to type a number), and ibisPaint's − / ＋ step buttons flanking the track. [value]
 * runs 0..1; [fromMiddle] centres the fill on none, for signed settings.
 */
@Composable
private fun FxSliderRow(
    label: String,
    value: Float,
    shown: String,
    fromMiddle: Boolean = true,
    numeric: NumericSpec? = null,
    onChange: (Float) -> Unit,
) {
    val change by rememberUpdatedState(onChange)
    var typing by remember { mutableStateOf(false) }
    var dragging by remember { mutableStateOf(false) }
    val v = value.coerceIn(0f, 1f)
    Row(
        Modifier.fillMaxWidth().height(48.dp).padding(horizontal = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, color = FxSheetInk, fontSize = 15.sp, maxLines = 1, modifier = Modifier.weight(1.15f))
        StepButton(
            "−", { change((v - 0.01f).coerceIn(0f, 1f)) },
            size = 24.dp, ink = FxSheetInk, fill = FxPillFill,
        )
        Canvas(
            Modifier.weight(1.45f).height(40.dp).padding(horizontal = 2.dp)
                .pointerInput(Unit) {
                    val inset = 9.dp.toPx()
                    fun valueAt(x: Float): Float =
                        ((x - inset) / (size.width - 2f * inset).coerceAtLeast(1f)).coerceIn(0f, 1f)
                    awaitEachGesture {
                        val firstEvent = awaitPointerEvent(PointerEventPass.Initial)
                        val down = firstEvent.changes.firstOrNull { it.pressed } ?: return@awaitEachGesture
                        down.consume()
                        dragging = true
                        change(valueAt(down.position.x))
                        while (true) {
                            val c = awaitPointerEvent().changes.firstOrNull { it.id == down.id } ?: break
                            if (!c.pressed) break
                            change(valueAt(c.position.x))
                            c.consume()
                        }
                        dragging = false
                    }
                },
        ) {
            val inset = 9.dp.toPx()
            val trackWidth = (size.width - 2f * inset).coerceAtLeast(1f)
            val trackY = size.height * 0.72f
            val x = inset + trackWidth * v
            // the thin track, with the filled part in the accent (from the centre
            // for signed settings, whose none stands in the middle)
            drawLine(
                FxDimInk, Offset(inset, trackY), Offset(inset + trackWidth, trackY),
                strokeWidth = 2.dp.toPx(),
            )
            val fillFrom = if (fromMiddle) inset + trackWidth / 2f else inset
            drawLine(
                Pc.Accent, Offset(fillFrom, trackY), Offset(x, trackY),
                strokeWidth = 2.dp.toPx(),
            )
            if (fromMiddle) {
                val mid = inset + trackWidth / 2f
                drawLine(
                    FxDimInk, Offset(mid, trackY - 4.dp.toPx()), Offset(mid, trackY + 4.dp.toPx()),
                    strokeWidth = 1.dp.toPx(),
                )
            }
            // the downward triangle thumb, its point on the track, as Photoshop's
            val half = 8.dp.toPx()
            val apexY = trackY - 2.dp.toPx()
            val baseY = apexY - 13.dp.toPx()
            val path = Path().apply {
                moveTo(x, apexY)
                lineTo(x - half, baseY)
                lineTo(x + half, baseY)
                close()
            }
            drawPath(path, Color.White)
            drawPath(
                path,
                if (dragging) Pc.Accent else FxDimInk,
                style = Stroke(width = if (dragging) 2.dp.toPx() else 1.dp.toPx()),
            )
        }
        StepButton(
            "+", { change((v + 0.01f).coerceIn(0f, 1f)) },
            size = 24.dp, ink = FxSheetInk, fill = FxPillFill,
        )
        Spacer(Modifier.width(8.dp))
        Box(
            Modifier.width(62.dp).height(26.dp).clip(CircleShape).background(FxPillFill)
                .clickable { typing = true },
            contentAlignment = Alignment.Center,
        ) {
            Text(shown, color = FxSheetInk, fontSize = 13.sp, maxLines = 1)
        }
    }
    if (typing) {
        val spec = numeric ?: NumericSpec(
            value = if (fromMiddle) (v * 2f - 1f) * 100.0 else v * 100.0,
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

@Composable
private fun PercentRow(label: String, value: Float, onChange: (Float) -> Unit) {
    FxSliderRow(label, value, "%.0f%%".format(value * 100f), fromMiddle = false) { onChange(it) }
}

@Composable
private fun PxRow(label: String, value: Float, full: Float, onChange: (Float) -> Unit) {
    val spec = remember(value, onChange) {
        NumericSpec(value.toDouble(), 0.0, 500.0, 0, "px") { onChange(it.toFloat()) }
    }
    FxSliderRow(
        label, value / full, "%.0f px".format(value), fromMiddle = false, numeric = spec,
    ) { v -> onChange(v * full) }
}

@Composable
private fun AngleRow(label: String, degrees: Float, maxDegrees: Float = 360f, onChange: (Float) -> Unit) {
    val shown = ((degrees % 360f) + 360f) % 360f
    val spec = remember(shown, maxDegrees, onChange) {
        NumericSpec(shown.toDouble(), -180.0, maxDegrees.toDouble(), 0, "°") {
            onChange(((it % 360.0) + 360.0).rem(360.0).toFloat().coerceAtMost(maxDegrees))
        }
    }
    FxSliderRow(
        label, (shown / maxDegrees).coerceIn(0f, 1f), "%.0f°".format(shown), fromMiddle = false,
        numeric = spec,
    ) { v -> onChange(v * maxDegrees) }
}

/** A scale kept as a ratio (1 is 100%), shown in percent; the slider stops short of the typed most. */
@Composable
private fun ScaleRow(
    label: String,
    ratio: Float,
    sliderMaxPercent: Float,
    maxPercent: Float,
    onChange: (Float) -> Unit,
) {
    val spec = remember(ratio, maxPercent, onChange) {
        NumericSpec((ratio * 100f).toDouble(), 1.0, maxPercent.toDouble(), 0, "%") {
            onChange((it / 100.0).toFloat())
        }
    }
    FxSliderRow(
        label, (ratio * 100f / sliderMaxPercent).coerceIn(0f, 1f),
        "%.0f%%".format(ratio * 100f), fromMiddle = false, numeric = spec,
    ) { v -> onChange(v * sliderMaxPercent / 100f) }
}

/** A signed percent kept as a ratio (the bevel texture's depth), the slider centred on none. */
@Composable
private fun SignedPercentRow(label: String, ratio: Float, onChange: (Float) -> Unit) {
    val spec = remember(ratio, onChange) {
        NumericSpec((ratio * 100f).toDouble(), -100.0, 100.0, 0, "%") {
            onChange((it / 100.0).toFloat())
        }
    }
    FxSliderRow(
        label, ((ratio + 1f) / 2f).coerceIn(0f, 1f), "%.0f%%".format(ratio * 100f),
        numeric = spec,
    ) { v -> onChange(v * 2f - 1f) }
}

/**
 * A pattern's custom picture: the picture chosen for it (its name, where one is), a plain
 * button to choose one from the device's pictures, and a way back to the built-in patterns.
 * The picture is kept with the document, shared by every layer that tiles it.
 */
@Composable
private fun PatternImageRow(
    vm: CanvasViewModel,
    imageId: String,
    imageName: String,
    onClear: () -> Unit,
    apply: (LayerFxInfo, String, String) -> LayerFxInfo,
) {
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri ->
        uri?.let { vm.importFxPattern(it, apply) }
    }
    Column(Modifier.fillMaxWidth().padding(horizontal = 10.dp, vertical = 6.dp)) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text(
                tr("Custom Image"), color = FxSheetInk, fontSize = 15.sp, maxLines = 1,
                fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f),
            )
            if (imageId.isNotEmpty()) {
                Text(
                    imageName.ifEmpty { tr("Custom Image") }, color = FxDimInk, fontSize = 13.sp,
                    maxLines = 1, modifier = Modifier.weight(1f), textAlign = TextAlign.End,
                )
            }
        }
        Row(Modifier.fillMaxWidth().padding(top = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(
                Modifier.clip(CircleShape).background(Pc.Accent)
                    .clickable {
                        picker.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))
                    }
                    .padding(horizontal = 18.dp, vertical = 9.dp),
            ) {
                Text(
                    tr("Choose Image"), color = Color.White, fontSize = 15.sp,
                    fontWeight = FontWeight.SemiBold, maxLines = 1,
                )
            }
            if (imageId.isNotEmpty()) {
                Spacer(Modifier.width(10.dp))
                Box(
                    Modifier.clip(CircleShape).background(FxPillFill).clickable { onClear() }
                        .padding(horizontal = 14.dp, vertical = 9.dp),
                ) {
                    Text(tr("Remove Custom Image"), color = FxSheetInk, fontSize = 14.sp, maxLines = 1)
                }
            }
        }
    }
}

/** A pattern's phase shift in canvas pixels, either way from none. */
@Composable
private fun PhaseRow(label: String, value: Float, onChange: (Float) -> Unit) {
    val spec = remember(value, onChange) {
        NumericSpec(value.toDouble(), -2000.0, 2000.0, 0, "px") { onChange(it.toFloat()) }
    }
    FxSliderRow(
        label, ((value + 100f) / 200f).coerceIn(0f, 1f), "%.0f px".format(value),
        numeric = spec,
    ) { v -> onChange(v * 200f - 100f) }
}

/** A contour preset's curve at [x], as the core draws it (for the editor's first points). */
private fun presetCurve(preset: Int, x: Float): Float {
    val t = x.coerceIn(0f, 1f)
    val v = when (preset) {
        1 -> t.pow(1.8f)
        2 -> t.pow(0.55f)
        3 -> t + 0.35f * sin(2f * PI.toFloat() * t) * (1f - t)
        4 -> t + 0.3f * sin(4f * PI.toFloat() * t) * (1f - t)
        5 -> t * t * (3f - 2f * t) + 0.18f * sin(PI.toFloat() * t) * (1f - t)
        else -> t
    }
    return v.coerceIn(0f, 1f)
}

/** A contour's own curve at [x] from its flattened points, flat past its ends. */
private fun pointsCurve(points: List<Float>, x: Float): Float {
    val count = points.size / 2
    if (count == 0) return x
    if (x <= points[0]) return points[1]
    for (i in 1 until count) {
        val (x0, y0) = points[(i - 1) * 2] to points[(i - 1) * 2 + 1]
        val (x1, y1) = points[i * 2] to points[i * 2 + 1]
        if (x <= x1) {
            val t = if (x1 > x0) (x - x0) / (x1 - x0) else 0f
            return (y0 + (y1 - y0) * t).coerceIn(0f, 1f)
        }
    }
    return points[(count - 1) * 2 + 1]
}

/**
 * A contour: its preset, and its own curve where it has one. Edit Contour opens the curve
 * editor — drag a point to move it, tap the curve to add a point there (or Add Point),
 * long-press a point (or Delete Point) to take it out, choose a preset to go back to it,
 * Reset Contour to drop the custom curve for the preset. Editing a preset's curve starts
 * from points sampled off it.
 */
@Composable
private fun ContourRow(
    label: String,
    preset: Int,
    points: List<Float>,
    onPreset: (Int) -> Unit,
    onPoints: (List<Float>) -> Unit,
) {
    var open by remember(label) { mutableStateOf(false) }
    var selected by remember(label) { mutableStateOf(-1) }
    val custom = points.size >= 4
    Row(
        Modifier.fillMaxWidth().height(46.dp).padding(horizontal = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, color = FxSheetInk, fontSize = 15.sp, maxLines = 1, modifier = Modifier.weight(1f))
        Text(
            if (custom) tr("Custom Contour") else contourNames().getOrElse(preset) { "" },
            color = FxDimInk, fontSize = 13.sp, maxLines = 1,
            modifier = Modifier.padding(end = 8.dp),
        )
        Box(
            Modifier.clip(CircleShape).background(if (open) FxSelectedFill else FxPillFill)
                .clickable { open = !open }.padding(horizontal = 14.dp, vertical = 7.dp),
        ) {
            Text(tr("Edit Contour"), color = FxSheetInk, fontSize = 14.sp, maxLines = 1)
        }
    }
    if (!open) return
    ChoiceRow(tr("Contour Preset"), contourNames(), preset) { onPreset(it) }
    // the points shown: its own, or the preset's curve sampled where editing starts
    val shown = if (custom) {
        points
    } else {
        (0..4).flatMap { i ->
            val x = i / 4f
            listOf(x, presetCurve(preset, x))
        }
    }
    val accent = Pc.Accent
    val ink = FxSheetInk
    val dim = FxDimInk
    // read through these in the gestures, so a drag isn't restarted by its own changes
    val shownNow by rememberUpdatedState(shown)
    val onPointsNow by rememberUpdatedState(onPoints)
    Box(
        Modifier.fillMaxWidth().padding(horizontal = 10.dp, vertical = 4.dp).height(168.dp)
            .clip(RoundedCornerShape(10.dp)).background(FxPillFill.copy(alpha = 0.45f))
            .border(1.dp, Pc.Divider, RoundedCornerShape(10.dp)),
    ) {
        Canvas(
            Modifier.fillMaxWidth().height(168.dp)
                .pointerInput(Unit) {
                    detectTapGestures(
                        onTap = { at ->
                            val x = (at.x / size.width).coerceIn(0f, 1f)
                            val y = (1f - at.y / size.height).coerceIn(0f, 1f)
                            val nearest = nearestPoint(shownNow, at, size.width.toFloat(), size.height.toFloat())
                            if (nearest >= 0) {
                                selected = nearest
                            } else {
                                val next = insertPoint(shownNow, x, y)
                                selected = next.index
                                onPointsNow(next.points)
                            }
                        },
                        onLongPress = { at ->
                            val nearest = nearestPoint(shownNow, at, size.width.toFloat(), size.height.toFloat())
                            if (nearest >= 0 && shownNow.size > 4) {
                                selected = -1
                                onPointsNow(removePoint(shownNow, nearest))
                            }
                        },
                    )
                }
                .pointerInput(Unit) {
                    var dragging = -1
                    detectDragGestures(
                        onDragStart = { at ->
                            dragging = nearestPoint(shownNow, at, size.width.toFloat(), size.height.toFloat())
                            if (dragging < 0) {
                                val x = (at.x / size.width).coerceIn(0f, 1f)
                                val y = (1f - at.y / size.height).coerceIn(0f, 1f)
                                val next = insertPoint(shownNow, x, y)
                                dragging = next.index
                                selected = dragging
                                onPointsNow(next.points)
                            } else {
                                selected = dragging
                            }
                        },
                        onDragEnd = { dragging = -1 },
                        onDragCancel = { dragging = -1 },
                    ) { change, _ ->
                        change.consume()
                        if (dragging >= 0) {
                            val x = (change.position.x / size.width).coerceIn(0f, 1f)
                            val y = (1f - change.position.y / size.height).coerceIn(0f, 1f)
                            onPointsNow(movePoint(shownNow, dragging, x, y))
                        }
                    }
                },
        ) {
            val w = size.width
            val h = size.height
            // the grid and the plain falloff
            for (i in 1..3) {
                val gx = w * i / 4f
                val gy = h * i / 4f
                drawLine(dim.copy(alpha = 0.35f), Offset(gx, 0f), Offset(gx, h), strokeWidth = 1f)
                drawLine(dim.copy(alpha = 0.35f), Offset(0f, gy), Offset(w, gy), strokeWidth = 1f)
            }
            drawLine(dim.copy(alpha = 0.6f), Offset(0f, h), Offset(w, 0f), strokeWidth = 1f)
            val path = Path()
            for (i in 0..64) {
                val x = i / 64f
                val y = if (custom) pointsCurve(shown, x) else presetCurve(preset, x)
                val at = Offset(x * w, (1f - y) * h)
                if (i == 0) path.moveTo(at.x, at.y) else path.lineTo(at.x, at.y)
            }
            drawPath(path, accent, style = Stroke(width = 2.5f))
            for (i in 0 until shown.size / 2) {
                val at = Offset(shown[i * 2] * w, (1f - shown[i * 2 + 1]) * h)
                drawCircle(if (i == selected) accent else ink, radius = if (i == selected) 9f else 7f, center = at)
                drawCircle(Color.White, radius = if (i == selected) 4f else 3f, center = at)
            }
        }
    }
    Text(
        tr("Drag points to edit the curve"), color = FxDimInk, fontSize = 12.sp,
        modifier = Modifier.padding(start = 10.dp, top = 2.dp),
    )
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 10.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        ContourButton(tr("Add Point")) {
            // in the widest gap of the curve as shown
            var bestAt = 0.5f
            var bestGap = -1f
            for (i in 1 until shown.size / 2) {
                val gap = shown[i * 2] - shown[(i - 1) * 2]
                if (gap > bestGap) {
                    bestGap = gap
                    bestAt = (shown[i * 2] + shown[(i - 1) * 2]) / 2f
                }
            }
            val y = if (custom) pointsCurve(shown, bestAt) else presetCurve(preset, bestAt)
            val next = insertPoint(shown, bestAt, y)
            selected = next.index
            onPoints(next.points)
        }
        Spacer(Modifier.width(8.dp))
        ContourButton(tr("Delete Point")) {
            if (selected >= 0 && shown.size > 4) {
                onPoints(removePoint(shown, selected))
                selected = -1
            }
        }
        Spacer(Modifier.weight(1f))
        ContourButton(tr("Reset Contour")) {
            selected = -1
            onPoints(emptyList())
        }
    }
}

@Composable
private fun ContourButton(label: String, onClick: () -> Unit) {
    Box(
        Modifier.clip(CircleShape).background(FxPillFill).clickable { onClick() }
            .padding(horizontal = 12.dp, vertical = 7.dp),
    ) {
        Text(label, color = FxSheetInk, fontSize = 13.sp, maxLines = 1)
    }
}

/** The point nearest [at] (in the editor's pixels), within a finger's reach; -1 for none. */
private fun nearestPoint(points: List<Float>, at: Offset, width: Float, height: Float): Int {
    var best = -1
    var bestDistance = 28f * 28f
    for (i in 0 until points.size / 2) {
        val dx = points[i * 2] * width - at.x
        val dy = (1f - points[i * 2 + 1]) * height - at.y
        val distance = dx * dx + dy * dy
        if (distance < bestDistance) {
            bestDistance = distance
            best = i
        }
    }
    return best
}

private class InsertedPoint(val points: List<Float>, val index: Int)

/** [points] with a point at ([x], [y]) in its place along the curve, and where it went. */
private fun insertPoint(points: List<Float>, x: Float, y: Float): InsertedPoint {
    val next = points.toMutableList()
    var index = next.size / 2
    for (i in 0 until next.size / 2) {
        if (x < next[i * 2]) {
            index = i
            break
        }
    }
    next.add(index * 2, x.coerceIn(0f, 1f))
    next.add(index * 2 + 1, y.coerceIn(0f, 1f))
    return InsertedPoint(next, index)
}

/** [points] with point [index] moved to ([x], [y]), kept between its neighbours. */
private fun movePoint(points: List<Float>, index: Int, x: Float, y: Float): List<Float> {
    val next = points.toMutableList()
    if (index !in 0 until next.size / 2) return next
    val least = if (index > 0) next[(index - 1) * 2] + 0.01f else 0f
    val most = if (index < next.size / 2 - 1) next[(index + 1) * 2] - 0.01f else 1f
    next[index * 2] = x.coerceIn(least.coerceAtMost(most), most.coerceAtLeast(least))
    next[index * 2 + 1] = y.coerceIn(0f, 1f)
    return next
}

private fun removePoint(points: List<Float>, index: Int): List<Float> {
    val next = points.toMutableList()
    if (index in 0 until next.size / 2) {
        next.removeAt(index * 2 + 1)
        next.removeAt(index * 2)
    }
    return next
}
