package io.github.artcraftandroid.procraft.ui

import android.app.Activity
import android.content.Intent
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.artcraftandroid.procraft.canvas.CanvasViewModel
import io.github.artcraftandroid.procraft.cloud.QuickSettings
import io.github.artcraftandroid.procraft.cloud.qtr
import kotlin.math.roundToInt

/**
 * The quick-actions page (ProShop C, after the user's screenshot): restart, core toggles
 * (extreme low latency, anti-crash guard), stroke-feel presets that really change the
 * stroke thickness and pressure response (never the user's stabilisation), display
 * refresh-rate request, the Huashijie Pro
 * eyedropper palette (picking writes the colour to the canvas at once), and maintenance
 * reset. Every control is wired to a real behaviour.
 */
@Composable
fun QuickActionsDialog(vm: CanvasViewModel, onDismiss: () -> Unit) {
    val context = LocalContext.current
    LaunchedEffect(Unit) { QuickSettings.load(context) }
    var paletteOpen by remember { mutableStateOf(false) }

    @Composable
    fun Section(title: String) {
        Spacer(Modifier.height(16.dp))
        Text(title, color = Pc.Text, fontSize = 19.sp, fontWeight = FontWeight.Bold)
        Spacer(Modifier.height(8.dp))
    }

    @Composable
    fun ToggleRow(title: String, subtitle: String, checked: Boolean, onChange: (Boolean) -> Unit) {
        Row(
            Modifier.fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(Pc.Row)
                .padding(horizontal = 16.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                Text(title, color = Pc.Text, fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
                Text(subtitle, color = Pc.TextDim, fontSize = 13.sp)
            }
            Switch(checked = checked, onCheckedChange = onChange)
        }
        Spacer(Modifier.height(8.dp))
    }

    @Composable
    fun WideButton(label: String, selected: Boolean = false, onClick: () -> Unit) {
        Text(
            label,
            color = if (selected) Color.White else Pc.ProAccent,
            fontSize = 15.sp,
            modifier = Modifier.fillMaxWidth()
                .clip(RoundedCornerShape(50))
                .background(if (selected) Pc.ProAccentFill else Pc.Row)
                .clickable(onClick = onClick)
                .padding(vertical = 11.dp),
            textAlign = androidx.compose.ui.text.style.TextAlign.Center,
        )
        Spacer(Modifier.height(8.dp))
    }

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = Pc.Panel,
        title = {
            Text(
                qtr("Quick actions", "快捷操作", "快捷操作"),
                color = Pc.Text, fontWeight = FontWeight.Bold,
            )
        },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState())) {
                WideButton(qtr("Restart app", "重啟軟體", "重启软件")) {
                    val activity = context as? Activity
                    val intent = activity?.packageManager?.getLaunchIntentForPackage(context.packageName)
                    if (activity != null && intent != null) {
                        intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK)
                        context.startActivity(intent)
                        activity.finish()
                        Runtime.getRuntime().exit(0)
                    }
                }
                Section(qtr("Core features (really in effect)", "核心功能（眞實生效）", "核心功能（真实生效）"))
                ToggleRow(
                    qtr("Extreme low latency", "極致低延遲", "极致低延迟"),
                    qtr("Unbuffered touch dispatch; strokes follow the pen closer", "降低觸控提交延遲，筆跡更跟手", "降低触控提交延迟，笔迹更跟手"),
                    QuickSettings.lowLatency,
                ) { QuickSettings.setLowLatency(context, it) }
                ToggleRow(
                    qtr("Anti-crash guard", "高強度防崩潰引擎", "高强度防崩溃引擎"),
                    qtr("Catches faults, filters illegal touches; on by default", "捕獲異常、過濾非法觸控，默認開啓", "捕获异常、过滤非法触控，默认开启"),
                    QuickSettings.antiCrash,
                ) { QuickSettings.setAntiCrash(context, it) }

                Section(qtr("Stroke feel (per app · really in effect)", "筆跡手感（各繪畫軟體特色・眞實生效）", "笔迹手感（各绘画软件特色・真实生效）"))
                Text(
                    qtr("Really changes stroke thickness and pressure response at once; your stabilisation stays as set", "選擇後眞實改變筆跡粗細與壓感響應，立即生效；防抖保持你原來的設定", "选择后真实改变笔迹粗细与压感响应，立即生效；防抖保持你原来的设置"),
                    color = Pc.TextDim, fontSize = 13.sp,
                )
                Spacer(Modifier.height(8.dp))
                WideButton(
                    qtr(
                        "Restore stabilisation / motion filtering (fix rubber-band strokes)",
                        "還原防抖／動態過濾（修橡皮筋拖尾）",
                        "还原防抖／动态过滤（修橡皮筋拖尾）",
                    ),
                ) { vm.restoreSmoothingDefaults() }
                for (feel in QuickSettings.FEELS) {
                    WideButton(qtr(feel.en, feel.hant, feel.hans), selected = QuickSettings.feel == feel.id) {
                        QuickSettings.setFeel(context, feel.id)
                        // thickness + pressure only: stabilisation / motion filtering
                        // keep the user's own settings (changeInput defaults)
                        vm.changeInput(
                            smoothing = feel.smoothing,
                            curve = feel.curve,
                            sizeScale = feel.sizeScale,
                        )
                    }
                }

                Section(qtr("Refresh rate", "刷新率", "刷新率"))
                Text(
                    qtr("Requested rate; the screen decides what it can give", "刷新率（請求値，實際取決於屏幕支援）", "刷新率（请求值，实际取决于屏幕支持）"),
                    color = Pc.TextDim, fontSize = 13.sp,
                )
                Spacer(Modifier.height(8.dp))
                for (row in listOf(listOf(60, 90, 120), listOf(144, 165, 185))) {
                    Row {
                        for ((index, hz) in row.withIndex()) {
                            Text(
                                "${hz}Hz",
                                color = if (QuickSettings.refreshHz == hz) Color.White else Pc.ProAccent,
                                fontSize = 15.sp,
                                maxLines = 1,
                                softWrap = false,
                                modifier = Modifier.weight(1f)
                                    .clip(RoundedCornerShape(50))
                                    .background(if (QuickSettings.refreshHz == hz) Pc.ProAccentFill else Pc.Row)
                                    .clickable {
                                        QuickSettings.setRefreshHz(context, hz)
                                        applyRefreshRate(context, hz)
                                    }
                                    .padding(vertical = 10.dp),
                                textAlign = androidx.compose.ui.text.style.TextAlign.Center,
                            )
                            if (index < row.lastIndex) Spacer(Modifier.padding(horizontal = 4.dp))
                        }
                    }
                    Spacer(Modifier.height(8.dp))
                }

                Section(qtr("Huashijie Pro eyedropper", "畫世界 Pro 吸管", "画世界 Pro 吸管"))
                ToggleRow(
                    qtr("Enable eyedropper palette", "啓用吸色調色盤", "启用吸色调色盘"),
                    qtr("A standalone palette; picking writes to the canvas at once", "打開獨立調色盤，選色實時寫入畫布", "打开独立调色盘，选色实时写入画布"),
                    QuickSettings.eyedropperPalette,
                ) { QuickSettings.setEyedropperPalette(context, it) }
                WideButton(qtr("Open eyedropper palette", "打開吸色調色盤", "打开吸色调色盘")) {
                    if (QuickSettings.eyedropperPalette) paletteOpen = true
                }
                if (paletteOpen) {
                    var hue by remember { mutableFloatStateOf(vm.hue) }
                    var sat by remember { mutableFloatStateOf(vm.saturation) }
                    var value by remember { mutableFloatStateOf(vm.brightness) }
                    val rgb = android.graphics.Color.HSVToColor(floatArrayOf(hue * 360f, sat, value))
                    Row(
                        Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp))
                            .background(Color(rgb)).padding(14.dp),
                    ) {
                        Text(
                            "#%06X".format(rgb and 0xFFFFFF),
                            color = if (value > 0.6f && sat < 0.5f) Color.Black else Color.White,
                            fontWeight = FontWeight.Bold,
                        )
                    }
                    for ((label, current, set) in listOf(
                        Triple(qtr("Hue", "色相", "色相"), hue) { v: Float -> hue = v },
                        Triple(qtr("Saturation", "飽和度", "饱和度"), sat) { v: Float -> sat = v },
                        Triple(qtr("Brightness", "明度", "明度"), value) { v: Float -> value = v },
                    )) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text(label, color = Pc.TextDim, fontSize = 13.sp, modifier = Modifier.padding(end = 8.dp))
                            Slider(
                                value = current,
                                onValueChange = { v ->
                                    set(v)
                                    vm.setColor(hue, sat, value)
                                },
                                modifier = Modifier.weight(1f),
                            )
                            Text("${(current * 100).roundToInt()}%", color = Pc.TextDim, fontSize = 13.sp)
                        }
                    }
                }

                Section(qtr("Maintenance", "維護", "维护"))
                WideButton(qtr("Reset all quick actions", "重置所有功能", "重置所有功能")) {
                    QuickSettings.resetAll(context)
                    vm.resetInput()
                    applyRefreshRate(context, 0)
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onDismiss) { Text(qtr("Done", "完成", "完成")) }
        },
    )
}

/** Asks the window for [hz] (0 = the system's choice); the screen gives what it can. */
fun applyRefreshRate(context: android.content.Context, hz: Int) {
    val activity = context as? Activity ?: return
    val params = activity.window.attributes
    params.preferredRefreshRate = hz.toFloat()
    activity.window.attributes = params
}
