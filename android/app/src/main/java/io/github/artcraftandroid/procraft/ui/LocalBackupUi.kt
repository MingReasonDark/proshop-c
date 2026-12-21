package io.github.artcraftandroid.procraft.ui

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.artcraftandroid.procraft.cloud.QuickSettings
import io.github.artcraftandroid.procraft.cloud.qtr
import io.github.artcraftandroid.procraft.tr
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File

/**
 * Local backup (ProShop C addition): export/import a backup zip, and auto-backup
 * to a user-chosen folder. Cloud sync was removed in _26 at the user's request.
 * [onRestored] refreshes the gallery after an import.
 */
@Composable
fun LocalBackupDialog(artworksDir: File, onRestored: () -> Unit, onDismiss: () -> Unit) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    LaunchedEffect(Unit) { QuickSettings.load(context) }
    var busy by remember { mutableStateOf(false) }
    var note by remember { mutableStateOf<String?>(null) }
    val exportBackup = androidx.activity.compose.rememberLauncherForActivityResult(
        androidx.activity.result.contract.ActivityResultContracts.CreateDocument("application/zip"),
    ) { uri ->
        uri?.let {
            busy = true
            scope.launch {
                val count = withContext(Dispatchers.IO) {
                    context.contentResolver.openOutputStream(it)?.use { out ->
                        QuickSettings.exportBackup(artworksDir, out)
                    } ?: -1
                }
                busy = false
                note = if (count >= 0) qtr("Backup exported ({0} files).", "備份已匯出（{0} 個檔案）。", "备份已导出（{0} 个文件）。").replace("{0}", count.toString())
                else qtr("Backup export failed.", "備份匯出失敗。", "备份导出失败。")
            }
        }
    }
    val importBackup = androidx.activity.compose.rememberLauncherForActivityResult(
        androidx.activity.result.contract.ActivityResultContracts.OpenDocument(),
    ) { uri ->
        uri?.let {
            busy = true
            scope.launch {
                val count = withContext(Dispatchers.IO) {
                    context.contentResolver.openInputStream(it)?.use { input ->
                        QuickSettings.importBackup(artworksDir, input)
                    } ?: -1
                }
                busy = false
                note = if (count >= 0) qtr("Backup imported ({0} files).", "備份已匯入恢復（{0} 個檔案）。", "备份已导入恢复（{0} 个文件）。").replace("{0}", count.toString())
                else qtr("That file is not a usable backup.", "這個檔案不是可用的備份。", "这个文件不是可用的备份。")
                if (count > 0) onRestored()
            }
        }
    }
    val pickBackupFolder = androidx.activity.compose.rememberLauncherForActivityResult(
        androidx.activity.result.contract.ActivityResultContracts.OpenDocumentTree(),
    ) { uri ->
        uri?.let {
            runCatching {
                context.contentResolver.takePersistableUriPermission(
                    it,
                    android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION or
                        android.content.Intent.FLAG_GRANT_WRITE_URI_PERMISSION,
                )
            }
            QuickSettings.setBackupFolder(context, it.toString())
            note = qtr("Backup folder set; auto-backup writes there.", "備份資料夾已設定，自動備份會寫到那裏。", "备份文件夹已设置，自动备份会写到那里。")
        }
    }

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = Pc.Panel,
        title = {
            Text(
                qtr("Local backup", "本地備份", "本地备份"),
                color = Pc.Text, fontWeight = FontWeight.Bold,
            )
        },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState())) {
                Row {
                    TextButton(onClick = { exportBackup.launch("proshopc-backup.zip") }, enabled = !busy) {
                        Text(qtr("Export backup", "匯出備份", "导出备份"))
                    }
                    TextButton(onClick = { importBackup.launch(arrayOf("*/*")) }, enabled = !busy) {
                        Text(qtr("Import backup", "匯入備份", "导入备份"))
                    }
                }
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    Text(
                        qtr("Auto-backup to folder", "自動備份到資料夾", "自动备份到文件夹"),
                        color = Pc.Text, modifier = Modifier.weight(1f),
                    )
                    Switch(
                        checked = QuickSettings.autoBackup,
                        onCheckedChange = { QuickSettings.setAutoBackup(context, it) },
                    )
                }
                Text(
                    qtr(
                        "Runs when the gallery opens, at most once an hour. Backups rotate at about 1 GB total: the oldest goes first.",
                        "打開作品庫時定期備份，每小時最多一次。總量約 1G 輪換，先刪最舊的。",
                        "打开作品库时定期备份，每小时最多一次。总量约 1G 轮换，先删最旧的。",
                    ),
                    color = Pc.TextDim, fontSize = 13.sp,
                )
                TextButton(onClick = { pickBackupFolder.launch(null) }, enabled = !busy) {
                    Text(
                        if (QuickSettings.backupFolder == null) qtr("Choose backup folder", "選擇備份資料夾", "选择备份文件夹")
                        else qtr("Change backup folder", "更換備份資料夾", "更换备份文件夹"),
                    )
                }
                note?.let {
                    Spacer(Modifier.height(10.dp))
                    Text(it, color = Pc.ProAccent, fontSize = 14.sp)
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onDismiss) { Text(tr("Done")) }
        },
    )
}
