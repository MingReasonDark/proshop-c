package io.github.artcraftandroid.procraft.ui

import io.github.artcraftandroid.procraft.tr
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.abs

/**
 * A slider's − / ＋ step button (as ibisPaint has them): a tap steps once, holding it steps
 * again and again after a short pause.
 */
@Composable
internal fun StepButton(
    label: String,
    onStep: () -> Unit,
    modifier: Modifier = Modifier,
    size: Dp = 30.dp,
    ink: Color = if (Pc.light) Color(0xFF333333) else Color.White,
    fill: Color = if (Pc.light) Color(0xFFE6E6E6) else if (Pc.proShop) Color(0xFF28354C) else Color(0xFF474747),
) {
    val step by rememberUpdatedState(onStep)
    val scope = rememberCoroutineScope()
    Box(
        modifier.size(size).clip(CircleShape).background(fill).pointerInput(Unit) {
            detectTapGestures(onPress = {
                step()
                val repeating = scope.launch {
                    delay(420)
                    while (true) {
                        step()
                        delay(70)
                    }
                }
                try {
                    tryAwaitRelease()
                } finally {
                    repeating.cancel()
                }
            })
        },
        contentAlignment = Alignment.Center,
    ) {
        Text(label, color = ink, fontSize = 18.sp, fontWeight = FontWeight.Medium)
    }
}

/**
 * The numeric input panel (as ibisPaint's): the number big at the top, a keypad under it,
 * backspace and clear, and a blue confirm key. Confirming hands back the number clamped to
 * [min]..[max]; cancelling (or tapping outside) changes nothing.
 */
@Composable
internal fun NumberInputDialog(
    title: String,
    initial: Double,
    min: Double,
    max: Double,
    decimals: Int = 0,
    unit: String = "",
    onConfirm: (Double) -> Unit,
    onDismiss: () -> Unit,
) {
    var text by remember { mutableStateOf(formatNumber(initial, decimals)) }
    val fill = if (Pc.light) Color(0xFFFAFAFA) else if (Pc.proShop) Color(0xFF212C3E) else Color(0xFF373737)
    val ink = if (Pc.light) Color.Black else Color.White
    val keyFill = if (Pc.light) Color(0xFFE6E6E6) else if (Pc.proShop) Color(0xFF28354C) else Color(0xFF474747)
    fun key(k: String) {
        text = when (k) {
            "⌫" -> text.dropLast(1).ifEmpty { "0" }
            "C" -> "0"
            "-" -> if (text.startsWith("-")) text.drop(1) else "-$text"
            "." -> if (decimals == 0 || text.contains('.')) text else "$text."
            else -> {
                val next = if (text == "0" || text == "-0") text.replace("0", k) else text + k
                val afterDot = next.substringAfter('.', "")
                if (next.count { it.isDigit() } > 9 || afterDot.length > decimals) text else next
            }
        }
    }
    Dialog(onDismissRequest = onDismiss) {
        Column(
            Modifier.width(300.dp).clip(RoundedCornerShape(20.dp)).background(fill).padding(18.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Text(tr("Numeric input"), color = ink, fontSize = 15.sp)
            Text(title, color = ink, fontSize = 13.sp, modifier = Modifier.padding(top = 2.dp))
            Box(
                Modifier.fillMaxWidth().padding(vertical = 14.dp).clip(RoundedCornerShape(12.dp)).background(keyFill)
                    .padding(vertical = 10.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(text + unit, color = ink, fontSize = 34.sp, fontWeight = FontWeight.Medium, maxLines = 1)
            }
            val rows = listOf(
                listOf("7", "8", "9", "⌫"),
                listOf("4", "5", "6", "C"),
                listOf("1", "2", "3", if (min < 0) "-" else "."),
                listOf(".", "0", "00", "✓"),
            )
            for (row in rows) {
                Row(Modifier.fillMaxWidth().padding(vertical = 3.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    for (k in row) {
                        val confirm = k == "✓"
                        Box(
                            Modifier.weight(1f).height(52.dp).clip(RoundedCornerShape(12.dp))
                                .background(if (confirm) Pc.Accent else keyFill)
                                .clickable {
                                    if (confirm) {
                                        val value = text.toDoubleOrNull()?.coerceIn(min, max) ?: initial.coerceIn(min, max)
                                        onConfirm(value)
                                        onDismiss()
                                    } else if (k == "00") {
                                        key("0"); key("0")
                                    } else {
                                        key(k)
                                    }
                                },
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                if (confirm) tr("Confirm") else k,
                                color = if (confirm) Color.White else ink,
                                fontSize = if (confirm) 16.sp else 22.sp,
                                fontWeight = if (confirm) FontWeight.SemiBold else FontWeight.Normal,
                            )
                        }
                    }
                }
            }
            Spacer(Modifier.height(10.dp))
            Text(tr("Cancel"), color = ink, fontSize = 15.sp, modifier = Modifier.clickable { onDismiss() }.padding(8.dp))
        }
    }
}

private fun formatNumber(value: Double, decimals: Int): String {
    if (!value.isFinite()) return "0"
    val text = "%.${decimals}f".format(value)
    return if (decimals == 0) text else text.trimEnd('0').trimEnd('.').ifEmpty { "0" }
}

/** Whether [value] is near enough [target] to count as it (a slider at its middle). */
internal fun nearValue(value: Float, target: Float): Boolean = abs(value - target) < 0.0001f
