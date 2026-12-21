package io.github.artcraftandroid.procraft.cloud

import android.content.Context
import android.net.Uri
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.geometry.Offset
import android.provider.DocumentsContract
import io.github.artcraftandroid.procraft.currentLanguageTag
import java.io.File
import java.io.InputStream
import java.io.OutputStream
import java.util.zip.ZipEntry
import java.util.zip.ZipInputStream
import java.util.zip.ZipOutputStream

/** New ProShop C strings in the three tongues most used here; others fall back to English. */
fun qtr(en: String, hant: String, hans: String): String = when (currentLanguageTag) {
    "zh-Hant" -> hant
    "zh-Hans" -> hans
    else -> en
}

/**
 * Quick-action settings (ProShop C): extreme low latency, anti-crash guard, stroke-feel
 * presets, display refresh-rate request, eyedropper palette, and the local backup folder.
 * Every switch is wired to a real behaviour (see MainActivity and the feel presets below).
 */
object QuickSettings {
    private const val PREFS = "quick-actions"
    var lowLatency by mutableStateOf(false)
        private set
    var antiCrash by mutableStateOf(true)
        private set
    var feel by mutableStateOf("default")
        private set
    var refreshHz by mutableStateOf(0)
        private set
    var eyedropperPalette by mutableStateOf(true)
        private set
    var backupFolder by mutableStateOf<String?>(null)
        private set
    var autoBackup by mutableStateOf(true)
        private set
    private var loaded = false
    private var lastAutoBackupAt = 0L

    fun load(context: Context) {
        if (loaded) return
        loaded = true
        val p = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        lowLatency = p.getBoolean("lowLatency", false)
        antiCrash = p.getBoolean("antiCrash", true)
        feel = p.getString("feel", "default") ?: "default"
        refreshHz = p.getInt("refreshHz", 0)
        eyedropperPalette = p.getBoolean("eyedropperPalette", true)
        backupFolder = p.getString("backupFolder", null)
        autoBackup = p.getBoolean("autoBackup", true)
    }

    private fun put(context: Context, edit: android.content.SharedPreferences.Editor.() -> Unit) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().apply(edit).apply()
    }

    fun setLowLatency(context: Context, on: Boolean) { lowLatency = on; put(context) { putBoolean("lowLatency", on) } }
    fun setAntiCrash(context: Context, on: Boolean) { antiCrash = on; put(context) { putBoolean("antiCrash", on) } }
    fun setFeel(context: Context, id: String) { feel = id; put(context) { putString("feel", id) } }
    fun setRefreshHz(context: Context, hz: Int) { refreshHz = hz; put(context) { putInt("refreshHz", hz) } }
    fun setEyedropperPalette(context: Context, on: Boolean) { eyedropperPalette = on; put(context) { putBoolean("eyedropperPalette", on) } }
    fun setAutoBackup(context: Context, on: Boolean) { autoBackup = on; put(context) { putBoolean("autoBackup", on) } }
    fun setBackupFolder(context: Context, uri: String?) {
        backupFolder = uri
        put(context) { if (uri == null) remove("backupFolder") else putString("backupFolder", uri) }
    }

    fun resetAll(context: Context) {
        setLowLatency(context, false)
        setAntiCrash(context, true)
        setFeel(context, "default")
        setRefreshHz(context, 0)
        setEyedropperPalette(context, true)
        setAutoBackup(context, true)
    }

    /**
     * A stroke-feel preset: a thickness multiplier, the pressure curve's shape and
     * endpoint, and pressure smoothing. Stabilisation and motion filtering are NOT
     * part of a preset: the user's own brush/app settings for those stay untouched.
     */
    data class Feel(
        val id: String, val en: String, val hant: String, val hans: String,
        val sizeScale: Float, val smoothing: Float, val curve: List<Offset>,
    )

    private fun curve(vararg points: Pair<Float, Float>) = points.map { Offset(it.first, it.second) }
    private val linear = curve(0f to 0f, 1f to 1f)

    val FEELS = listOf(
        Feel("default", "Default (native feel)", "默認（原生手感）", "默认（原生手感）", 1.0f, 0f, linear),
        Feel("sai", "SAI · smooth start", "SAI・順滑起筆", "SAI・顺滑起笔", 0.82f, 0.45f, curve(0f to 0f, 0.3f to 0.12f, 0.7f to 0.5f, 1f to 0.88f)),
        Feel("procreate", "Procreate · responsive", "Procreate・跟手", "Procreate・跟手", 1.12f, 0.1f, curve(0f to 0.02f, 0.25f to 0.42f, 0.6f to 0.8f, 1f to 1f)),
        Feel("csp", "CSP · precise lines", "CSP・精準綫條", "CSP・精准线条", 0.92f, 0.25f, curve(0f to 0f, 0.4f to 0.3f, 0.8f to 0.74f, 1f to 0.96f)),
        Feel("huashijie", "Huashijie Pro · soft", "畫世界 Pro・柔和", "画世界 Pro・柔和", 0.78f, 0.6f, curve(0f to 0f, 0.35f to 0.16f, 0.75f to 0.56f, 1f to 0.82f)),
        Feel("ibis", "ibisPaint · vector smooth", "愛筆思畫・矢量順滑", "爱思画笔・矢量顺滑", 0.88f, 0.5f, curve(0f to 0.18f, 0.3f to 0.45f, 0.7f to 0.78f, 1f to 0.94f)),
        Feel("photoshop", "Photoshop · hard edge", "Photoshop・硬邊", "Photoshop・硬边", 1.25f, 0f, curve(0f to 0.12f, 0.2f to 0.62f, 0.6f to 0.97f, 1f to 1f)),
        Feel("krita", "Krita · tablet", "Krita・手寫板", "Krita・手写板", 1.05f, 0.2f, curve(0f to 0f, 0.3f to 0.36f, 0.7f to 0.76f, 1f to 1f)),
        Feel("medibang", "MediBang · manga", "MediBang・漫畫", "MediBang・漫画", 0.95f, 0.35f, curve(0f to 0f, 0.35f to 0.26f, 0.75f to 0.72f, 1f to 0.98f)),
        Feel("pencil", "Pencil · delicate", "鉛筆・細膩", "铅笔・细腻", 0.62f, 0.65f, curve(0f to 0f, 0.4f to 0.14f, 0.8f to 0.42f, 1f to 0.72f)),
        Feel("pressure-up", "Pressure stronger", "壓感增強", "压感增强", 1.45f, 0.05f, curve(0f to 0.06f, 0.2f to 0.66f, 0.5f to 0.95f, 1f to 1f)),
        Feel("pressure-down", "Pressure weaker", "壓感減弱", "压感减弱", 0.55f, 0.3f, curve(0f to 0f, 0.5f to 0.16f, 0.85f to 0.44f, 1f to 0.62f)),
    )

    // --- local backup: a zip of the artworks folder ------------------------

    /** Zips [artworksDir] into [out]. Returns the file count, or -1 on failure. Blocking. */
    fun exportBackup(artworksDir: File, out: OutputStream): Int = runCatching {
        var count = 0
        ZipOutputStream(out.buffered()).use { zip ->
            artworksDir.walkTopDown().forEach { file ->
                if (file.isFile) {
                    val rel = file.relativeTo(artworksDir).path.replace(File.separatorChar, '/')
                    zip.putNextEntry(ZipEntry(rel))
                    file.inputStream().use { it.copyTo(zip) }
                    zip.closeEntry()
                    count++
                }
            }
        }
        count
    }.getOrElse { -1 }

    /** Unzips a backup into [artworksDir], merging over what is there. Blocking. */
    fun importBackup(artworksDir: File, input: InputStream): Int = runCatching {
        var count = 0
        val root = artworksDir.canonicalPath
        ZipInputStream(input.buffered()).use { zip ->
            while (true) {
                val entry = zip.nextEntry ?: break
                if (!entry.isDirectory) {
                    val target = File(artworksDir, entry.name)
                    if (target.canonicalPath.startsWith(root)) {
                        target.parentFile?.mkdirs()
                        target.outputStream().use { zip.copyTo(it) }
                        count++
                    }
                }
                zip.closeEntry()
            }
        }
        count
    }.getOrElse { -1 }

    /**
     * Auto-backup to the chosen folder (a persisted SAF tree), at most once an hour.
     * Rotation cap about 1 GB in total: oldest backups are deleted first, the newest
     * one is always kept. Blocking; returns true when a backup was written.
     */
    fun autoBackupIfDue(context: Context, artworksDir: File): Boolean {
        load(context)
        val folder = backupFolder ?: return false
        if (!autoBackup) return false
        val now = System.currentTimeMillis()
        if (now - lastAutoBackupAt < 60 * 60 * 1000L) return false
        lastAutoBackupAt = now
        return runCatching {
            val treeUri = Uri.parse(folder)
            val treeId = DocumentsContract.getTreeDocumentId(treeUri)
            val childrenUri = DocumentsContract.buildChildDocumentsUriUsingTree(treeUri, treeId)
            val stamp = java.text.SimpleDateFormat("yyyyMMdd-HHmm", java.util.Locale.ROOT).format(java.util.Date(now))
            val fileUri = DocumentsContract.createDocument(
                context.contentResolver, childrenUri, "application/zip", "proshopc-backup-$stamp.zip",
            ) ?: return false
            val written = context.contentResolver.openOutputStream(fileUri)?.use { out ->
                exportBackup(artworksDir, out)
            } ?: -1
            if (written < 0) return false
            // rotation: total cap about 1 GB, delete oldest first, keep the newest
            data class Backup(val id: String, val modified: Long, val size: Long)
            val backups = mutableListOf<Backup>()
            context.contentResolver.query(
                childrenUri,
                arrayOf(
                    DocumentsContract.Document.COLUMN_DOCUMENT_ID,
                    DocumentsContract.Document.COLUMN_DISPLAY_NAME,
                    DocumentsContract.Document.COLUMN_LAST_MODIFIED,
                    DocumentsContract.Document.COLUMN_SIZE,
                ),
                null, null, null,
            )?.use { cursor ->
                while (cursor.moveToNext()) {
                    val name = cursor.getString(1) ?: continue
                    if (name.startsWith("proshopc-backup-")) {
                        backups += Backup(cursor.getString(0), cursor.getLong(2), cursor.getLong(3))
                    }
                }
            }
            val capBytes = 1024L * 1024 * 1024
            var total = backups.sumOf { it.size }
            for (old in backups.sortedBy { it.modified }) {
                if (total <= capBytes || backups.size <= 1) break
                val deleted = runCatching {
                    DocumentsContract.deleteDocument(
                        context.contentResolver,
                        DocumentsContract.buildDocumentUriUsingTree(treeUri, old.id),
                    )
                }.getOrDefault(false)
                if (deleted) { total -= old.size; backups.remove(old) }
            }
            true
        }.getOrElse { false }
    }
}

/**
 * The update log shown on the About page, newest first. Every release adds its
 * entry here (user's rule, 2026-12-18): what changed, in the three tongues.
 */
fun changelogText(): String = qtr(
    """
    Update log
    0.0.9.2026.12.21-beta: The app icon is now a brush stroke curved into a C. While text is being edited with typing cancelled, the canvas shortcuts move the canvas again (Space to pan, zoom and turn drags included). The gap between English words in a vertical column is a word gap now, not a whole cell.
    _68: Vertical now acts on the letters chosen alone: in horizontal text the chosen stretch stands as a column, in vertical text it can be set horizontal again, the rest untouched. An English word, a number or English punctuation between Chinese in a vertical column now stands horizontal, left to right in its cell, instead of turned down the column. Tapping outside the text box now only cancels typing (keyboard away, canvas keys back) and the edit stays open; a second tap outside, or Esc, ends the edit. Bold and italic on imported fonts now take the family's real face from its other files where there is one, and are made where there is none, instead of lighting up over the regular face.
    _67: Text editing works like an ordinary text field, and the canvas stays reachable while it does: two fingers outside the text box drag, pinch and turn the canvas with the edit still open (a two-finger tap still undoes, three redo); tapping blank canvas cancels typing, puts the keyboard away and gives the canvas its keys back at once, Space to pan included, and a finger held with the pan key drags the canvas too. The caret blinks, vertical text included; a long press chooses the word and dragging chooses more, a mouse's left button puts the caret down and drags out a choice, the handles at a choice's ends drag to move that end, and Cut / Copy / Paste / Select All stand over the choice. Vertical Chinese punctuation now stands as vertical writing has it: the font's own vertical forms are used (brackets and quotes turned in the column, the ellipsis running down it, point marks where the font puts them), a point mark left at the cell's left and foot by a font with no vertical form for it moves to the top right, and brackets, dashes, the ellipsis and the wave are drawn turned where the font has no vertical form. Add text now stands in the bottom dock's main row, in plain sight, not under More. In vertical text an English word, a number and English punctuation now stand sideways as a whole, running down the column, the Chinese round them upright as before. Content-Aware Fill gains a sampling area, as Photoshop's workspace has it: Auto (the default) copies only from picture that looks like what stands round the selection, Rectangular from everything round it as before, and Custom from only where you paint — add to the area or take away, brush size adjustable. Sampling all layers was already there and stays: it chooses which layers' picture is copied, the sampling area chooses where from.
    _66: Why some stock brushes are smooth and some lag, and the lagging ones eased: it is stamps laid a diameter of travel, times two for a dual brush, times the wet or in-place path. A dry single brush lays some twenty stamps a diameter; the heavy ones (oils, gouache, markers, Quicksilver's second brush) lay hundreds — spacing at its floor with a count of two to four, both brushes at once, mixing wet paint or laying in place, whose tip the smoothing holds back is relaid whole every frame. Their look is unchanged; instead a heavy frame no longer holds the light frames after it a refresh later for dozens of frames (the frame pacer's drawn-time estimate now comes down a quarter a frame, with the same spare demanded before fitting again), and sharp shape/grain brushes no longer pay a filtered texture read whose result was thrown away for the unfiltered texel.
    _65: Stock brushes feel less late: a light frame is now recorded while the GPU draws the last on every GPU (not only OpenGL ES and weak ones), so recording and drawing no longer take turns a whole frame apart; the frosted panels and windows no longer remake smaller copies of the composite every frame (their blur hides the sparse grid); and cloning a brush for the stroke tip no longer copies its ~170 settings each frame.
    _64: The layers panel's two opacity sliders both set the layer's opacity and now agree: the header slider (Photoshop's, beside Fill) no longer writes the value it opened with back over the drag on release, and the slider under the layer row follows opacity changed elsewhere (the header, undo/redo, the two-finger drag). The header Fill slider likewise follows fill opacity changed in the fx panel or by undo.
    _63: With the Photoshop shortcut scheme on, no original shortcut dies any more: L opens Layers again (F7 too, and F6 Colours, as Photoshop's panel keys), and S selection, C colours, U hue/saturation, K actions, D deselect, J duplicate layer, Ctrl+A copy canvas and Ctrl+G grey view all keep their jobs, where Photoshop's letters had left them with no key at all. Photoshop's own keys (P, V, M, T, G, I, H, Z, Ctrl+T, Ctrl+Shift+N, Ctrl+Shift+I, Alt+Delete) are unchanged.
    _62: Layers now sits on the ProShop top bar too, beside the colour as in the original interface; the dock keeps its Layers entry, and either button opens the same panel hanging from the button tapped. The original interface already had Layers on its top bar.
    _61: A wide, fast lasso fill under a thick layer-effect stroke hitches less again: the fill and the stroke's distance field were being made together every preview frame, so over a megapixel under a wide stroke the field is now made at quarter resolution and read at that scale directly, with no full-area pass spreading it back (the lift still makes it whole, so the stroke laid is exact and even), and a stroked fill's preview is paced a little slower still.
    _60: A wide, fast lasso fill under a thick layer-effect stroke hitches less: while the stroke is being drawn, its distance field over a wide area is made at half resolution and spread back (the lift makes it whole again, so the stroke laid is exact), the field's settling passes are halved, the smaller copies the canvas is shown from are remade over the strips that changed instead of the box about them, a fill's coverage is uploaded by its long runs, and the preview of a stroked fill is paced a little slower so the frames between stay smooth.
    _59: Zoomed out, a layer-effect stroke (and shadow/glow) no longer keeps fragments of its old shape or an uneven rim: the smaller copies the canvas is shown from are now remade over the whole ring the effects reach into, not only where the paint changed. The traced view and an inside stroke along a preview strip are fixed the same way.
    _58: The layer-effect stroke's width is even round the shape again: its distance field no longer reads a previous composite's seeds outside the rectangle it is seeded over (along a strip's edge they stood nearer than any true seed, so the rim wobbled and fragments of the old shape's stroke showed in the new one), and the settling passes dropped in _57 are back, twice over.
    _57: A layer-effect stroke zoomed far out keeps its width: the canvas is now shown from smaller averaged copies of the composite on every GPU, not only OpenGL ES and weak ones, where past a certain zoom a sparse tap grid made the stroke's rim uneven. It is cheaper too (4 display taps a pixel instead of 16), and a lasso fill under an outside stroke hitches less: the stroke's distance field drops its two settling passes, and a layer with no inner effect no longer pays a whole-crop inner-effects pass every preview frame.
    _56: Merged the official nightly v0.0.9-beta-nightly.20261219.1 fixes (brush lag, memory, layer panel, scrolling, plugin browsing and the official 29-language localisation) into ProShop C, keeping the Chinese localisation, the ProShop interface and every added feature; the version head still follows the official release, beta while the official one is beta.
    _55: A wide, fast lasso fill hitches less again (it no longer flashes black): the fill outline's points, walked about a pixel apart, are thinned to two pixels apart with sharp turns kept, so a frame pays for half the edges; the edges are sorted once for all the parts instead of every part sorting its share again; coverage is sampled at eight sub-rows a row instead of sixteen; and big preview changes wait at most a thirtieth of a second instead of a twentieth, so the preview keeps up closer to the pen. The region laid at the lift is the same shape within well under a pixel.
    _54: A wide, fast lasso fill hitches and flashes less, with or without a thick layer-effect stroke: big preview changes are laid at a pace with the pen's samples gathering into the next one instead of a fresh wedge being composited every frame, strips under an effect stroke merge into one pass sooner (its distance field runs once, not a strip at a time), and the uniforms a many-strip composite needs are counted in full — undercounted, the whole write was refused and the canvas flashed black between good frames.
    _53: A fast lasso fill no longer hitches in jumps, with or without a thick layer-effect stroke on the layer: the picture is made again only in strips where the fill changed instead of the whole rectangle about the wedge it swept (the stroke's distance field with it), and laying the region costs far less a pixel (its texels from a table, its coverage counted in runs).
    _52: Opening a stack now keeps the ProShop gallery layout (left nav, search, file cards) with the stack's name and a back button in the head, instead of falling back to the original layout; a long stack name no longer runs under the theme button in the original style either. The new-canvas panel (and the image-source options sharing its colours) is deep navy like the rest of ProShop, its title and size chips readable again. The layer-effect stroke is drawn from a true distance field now (jump flooding from the paint's edge), not a blurred alpha read back as a distance, so its rim stays smooth without magnifying and convex tips keep their shape; it is also cheaper — some ten passes of nine taps over the stroke's reach where the blur paid 144-240 taps a pixel — so a thick stroke over a lasso fill hitches less. A wide blur (glow, shadow) samples six coarser rings instead of ten fine ones, a narrow blur keeping the fine rings.
    _51: The Lasso fill leaf on the top bar is plumper and rounder, with a softer tip and a shorter curved stem (both interface styles). The gallery gains a Theme button beside Settings (and in the original style's title row) switching ProShop / Original Procreate in one tap. The version number is now 0.0.9.051-beta: the official version, then our build counting up; once stable it folds to 0.0.9.1, and an official release moves the head. Layer-effect stroke rims lose their magnified teeth: the edge blur samples ten finer rings and the stroke rim fades on a smooth ramp a little over a pixel wide, all within the whole-pixel sampling that draws on phones.
    _50: Layer-effect stroke edges reworked within the sampling that draws on phones: the edge blur now reaches three sigma in six fixed rings of whole-pixel taps, each ring weighted by the gaussian mass it stands for (tail folded in, no rings skipped), so a stroke's rim is smoother and its width truer to the size set; glow, shadow, inner effects and bevel share the same edge reading.
    _49: Importing a PSD (or reopening the imported artwork) no longer leaves a dark, empty canvas: the layer-effect edge blur is back to the whole-pixel ring sampling that drew on phones, widened a little with area weighting so stroke edges stay smooth. _48's lighter filtered sampling still drew nothing on some phones.
    _48: A first attempt at the dark, empty canvas after importing a PSD (lighter effect-edge sampling, single return); it did not fix every phone, see _49.
    _47: Lasso fill comes out of the plugin page: a leaf on the top bar (both interface styles) turns it on or off for every stroke in one tap, bringing Infinite Plugins and its Lasso fill feature with it when they were off. Layer-effect edges (stroke, glow, shadow, bevel) are smooth and true to the size set instead of ragged and shrunk, and every effect colour opens the app's own colour panel in a smaller form instead of a plain picker.
    _46: PSD import closer to Photoshop: text stroke width matches Photoshop's composite, group opacity/blend kept, faux bold/italic, small caps, discretionary ligatures and character stroke converted, colour balance and photo filter come in as editable curves (approximate).
    _45: The glyph sheet now shows a PSD text's own values, not defaults: it re-reads the letters chosen when it opens, leading shows Photoshop's whole line pitch, kerning/tracking show Photoshop's units, and a text layer's stroke/shadow/glow reach every style run.
    _44: The text style sheet now shows the font itself chosen, not only its style: the bundled CJK fonts are in the font list, a font with no row of its own (a matched system face, or a missing font whose name is kept) stands at the top chosen, and the list scrolls to the chosen font.
    _43: A PSD text layer's font is now matched and selected on open where the device has it (bundled, system or imported; PostScript name, family and nearest weight); a missing font is named in the import notes and a substitute is used.
    _42: PSD text settings now convert on open, not just the picture: leading (so vertical columns stand at Photoshop's spacing instead of overlapping and running past the box), horizontal/vertical scale, kerning, caps, strikethrough, ligatures and every style run come in as editable settings. Turned text's editing box, caret, selection ring and tap-to-place now turn with the letters instead of standing upright round them, with the canvas round the box dimmed a little to mark the boundary. The About page button and close mark, and like buttons in the colour, lighting, quick-menu and numeric panels, no longer hide dark text on a dark fill. While editing text, the bar gains a Move button: it puts the keyboard away so the text can be dragged into place, and brings the keyboard back when tapped again.
    _41: In the ProShop theme, an artwork's Share / Duplicate / Delete menu now stands in a column over its card instead of a row spilling past the screen's edge (stacks too); the original Procreate style keeps its row. Text stroke runs round and continuous as in Photoshop (no stepped cuts), a wide stroke/glow on ordinary, smart and vector layers samples its edge more finely so its rim is smooth too, PSD shadow/bevel/satin light angles and bevel soften read Photoshop's own keys, and a group's layer effects are now named in the import notes instead of vanishing silently. An imported PSD text layer now shows its stroke, shadow and glow at once, as in Photoshop, instead of only after an edit. Variation selectors (IVS) after a character pick the font's variant glyph, and the text effects page gains OpenType switches (salt, ss01, ss02, liga, dlig, frac).
    _40: PSD compatibility: turned text layers now come in editable with their rotation kept (both text layers of a turned/vertical PSD stay text); hue/saturation, vibrance, exposure, black & white, gradient map, threshold and posterize adjustments and solid/gradient fills now come in as editable layers, curves read Photoshop's real block layout, feathered masks are kept, and adjustments with no likeness here are left out instead of becoming a plain white layer. Anything that could not come in whole is listed by layer name after import. The brush settings now wear the ProShop PS+Procreate panel look too (labelled panel tabs with an accent bar, panel buttons, a Done pill), original style untouched.
    _39: Remaining Procreate-toned surfaces now follow the ProShop deep-navy glass theme (original style untouched): adjustments, brush studio and its keypad/curve/tilt previews, colour, layers/fx, selection, transform, crop, guides, animation, text, reference, canvas info, gestures, custom canvas, source editor, filter/texture libraries, quick menu, companion, alerts and dialogs, tool headers, and Settings. Brush settings keep every parameter, with Photoshop-style panel headings and nav rows over Procreate-simple controls.
    _38: Fixed gallery card text spilling past the card bottom: the thumbnail now sits at the card top and the card is taller, so name, size and date stay inside with room to spare.
    _37: The update log no longer shows in Settings; it lives only on the About page.
    _36: The ProShop gallery is rebuilt to the approved mockup's layout, not just recoloured: a left nav (Recent / All artwork / Stacks filtering the grid, Local backup, Settings, version at the foot), the tab's title with Import / Photo / New at the top right, search over artwork names, sort chips (All / Recently opened / By name) with Select, and file cards whose info column shows name, size, date and a backed-up mark when a backup folder is chosen. The wordmark C's gradient is softened to sit with the blue theme. The original Procreate style's gallery is unchanged.
    _35: The gallery now wears the ProShop look: a deep-navy wash instead of the flat background, the ProShop C wordmark with its gradient C in place of the plain name, glass Select/Import/Photo capsule with a blue new-canvas button, artwork cards with rounder corners and a deeper shadow, and the local-backup entry as a glass pill. The original Procreate style's gallery is unchanged.
    _34: The eraser now sits beside the brush in the ProShop top bar, as in the original bar — tap to switch to erasing, hold to take the current brush, lit while erasing. Plugin layers' default names (a vector layer's) now follow the language like ordinary layers', including in older artwork. Import and Photo now always show at the gallery's top right, never folded under More. Japanese and Korean translations filled in for the added features, layer default names included.
    _33: Photoshop Levels and Hue/Saturation adjustment layers: the + menu's Adjustment Layer list now has Levels (channel RGB/red/green/blue, input shadow/midtone gamma/input highlight, output shadow/highlight, in Photoshop's 0–255 units) and a merged Hue/Saturation (hue −180°–180°, saturation and lightness −100–100, plus Colorize) — both non-destructive filter layers whose sliders preview live and can be re-edited any time, like the other adjustments.
    _32: Photoshop actions panel: an Actions tab in the layers panel (the original style has an Actions button there too) — record a run of operations, stop, and play it back on any artwork, with rename, delete and the step list in the panel; actions are kept on the device. Recordable: layer add/duplicate/delete/merge/fill/invert/clear, opacity, blend mode, visibility, rename, canvas flip, selection invert/deselect/copy to layer, and applied adjustments; steps act on the current layer when played. Brush strokes, transforms and tool drags are not recorded.
    _31: Photoshop object selection tool: a sixth way in the selection tool — tap a thing, or drag a box round it, and it is selected out to its colour edges (holes filled, soft fringe); Add/Remove both work, one undo step. This is lightweight colour/edge region growing, not AI segmentation: parts that share the background's colour can be missed and weak edges can leak.
    _30: Photoshop quick selection tool: a fifth way in the selection tool — paint the brush over a thing and the selection grows out to its colour edges as you go (edge-aware, soft fringe); brush size slider in the toolbar, Add/Remove both work, one undo step per stroke.
    _29: Photoshop paths panel: the Paths tab now lists every path kept in the artwork with a shape thumbnail and its layer — new path, edit in the pen tool, rename, stroke, fill, make selection and delete, all for real; the selection can be traced into a path (its largest outline, simplified to editable anchors).
    _28: Photoshop history panel: a History tab in the layers panel (the original style has a History button there too) listing every step newest first — tap a step to jump back or forward to it, steps past where you stand greyed, the current step lit, and the opening state at the bottom; snapshots remember where you stood and restore it in one tap (they last only while the artwork stays open, as in Photoshop; a snapshot whose step was branched away says it has expired instead of jumping wrong).
    _27: Photoshop channels panel: RGB/red/green/blue/alpha view switching on the canvas, save the selection as a channel, load a channel back as the selection (with thumbnails and delete); allowing all panels to float works in the new theme too (grabber on panels opening upward from the dock); a notice on opening says this is a modified, unofficial, AI-assisted build, with a don't-show-again checkbox.
    _26: Cloud sync removed at your request: no more WebDAV entry or status line anywhere; local backup stays (export/import, chosen-folder auto-backup with about-1 GB rotation: oldest deleted first).
    _25: Fixed rubber-band strokes: stabilisation and motion filtering wrongly changed by the _22/_23 feel presets are restored to zero once on upgrade, with a one-tap restore button on the quick-actions page; presets never touch them again. 天翼雲 WebDAV secure-connection fix (HTTP/1.1 + compatible-TLS fallback, certificate verification unchanged) and real SSL error detail.
    _24: Stroke-feel presets now really change thickness and pressure response and never touch your stabilisation; WebDAV can really connect (PROPFIND/MKCOL were being rejected before reaching the server); 天翼雲 sign-in hint corrected to phone number + sign-in password; refresh-rate buttons no longer squeeze; this update log added; version now carries our own number (0.0.9-beta+psc.24).
    _23: 天翼雲 address corrected to dav.ctyun.cn; About icon and gradient C; filters merged with a gallery menu; per-language fonts truly switch; missing ChiuKong glyphs filled; feel presets spread wider.
    _22: WebDAV sync with account binding (天翼雲 preset), auto-upload and delete-sync; local backup export/import and chosen-folder auto-backup; quick-actions page (low latency, anti-crash, feel presets, refresh rate, eyedropper palette).
    _21: Renamed ProShop C with the final fox icon; panels anchored to their icon with an arrow; per-language fonts; layer default names follow the language; custom theme import/export; full licence texts and AI-assistance note in About.
    _20: New UI aligned to the mockups, unified style everywhere, interface-style switch kept.
    _18–_19: Content-aware fill; PS filter gallery; layer batch (clipping mask, adjustment/fill layers, locks, vector mask, copy layer style, layer comps); mask link chain; ProShop new UI.
    _15–_17: Stroke-lag work; the smart-layer lag root cause fixed (per-frame debug formatting of the whole image).
    _14: Blend If lag fix; PS rulers and guides; frosted-glass toggle and strength.
    _11–_13: fx repairs; fx panel aligned to Photoshop; blend options with Blend If.
    _9–_10: PS-level fx dialog; outer effects truly blend; custom pattern images; contour editor.
    _8: Smart and vector layers; pen tool; fx layer effects; PSD import keeps layer styles; PS shortcut scheme.
    _6–_7: Colour panel tabs fixed; eyedropper + Hex row under the picker.
    _4–_5: Space pans only, Q quick menu, Esc back to gallery; six rebindable shortcuts.
    _1–_3: Traditional/Simplified Chinese localisation; in-app language switching; PS-style text styling; ibisPaint-style sliders; persistent signing key so upgrades keep data.
    """.trimIndent(),
    """
    更新日誌
    0.0.9.2026.12.21-beta：應用圖示換成一道彎曲成 C 的筆觸。文字編輯中取消輸入狀態後，畫布快捷鍵又能移動畫布了（空格平移、縮放、旋轉拖動都算）。豎排裏英文單詞之間的間隔改爲詞距，不再佔一整格。
    _68：垂直只作用於選取的文字：橫排裏選取段成一欄，豎排裏選取段可改回橫置，其餘不動。豎排裏夾在中文之間的英文單詞、數字、英文標點改爲水平正置、左到右站在一格裏，不再轉向沿欄向下。單擊文字框外只取消輸入（收鍵盤、快捷鍵還給畫布），編輯保留；再點一下框外，或按 Esc，才取消文字編輯。匯入字體的粗體與斜體現在會去同族其他檔案找眞字面，沒有就合成，不再亮著卻還是原樣。
    _67：文字編輯和普通輸入框一樣了，編輯時畫布也照樣能動：雙指在文字框外拖動、捏合、旋轉都能移動畫布，編輯不中斷（雙指快點仍是復原、三指重做）；點擊空白處取消輸入、收起鍵盤，畫布快捷鍵立刻能用，包括空格平移，按住平移鍵用手指拖也能移畫布。游標會閃爍，豎排也一樣；長按選中一個詞、拖動再擴大選取，滑鼠左鍵按下放游標、拖動選字，選取兩端的手柄可以拖動調整，選取上方有剪下／複製／貼上／全選。豎排中文標點按豎排書寫站好：用字體自己的豎排替換形（引號、括號在欄裏轉正方向，刪節號順欄往下，點號按字體的豎排位置），字體沒有豎排形、還留在字格左下的點號移到右上，引號、括號、破折號、刪節號、波浪綫在字體沒有豎排形時直接轉九十度畫。底部工具欄主列直接加了「添加文字」，不用再進更多裏找。豎排裏英文單詞、阿拉伯數字、英文標點整詞橫置、順欄往下，周圍中文照舊豎排。內容感知填充加了取樣區，和 Photoshop 的工作區一樣：自動（預設）只從和選區周圍相像的地方複製，矩形是選區周圍全部、和以前一樣，自訂是自己塗出取樣的地方——可以加、可以減，筆刷大小可調。取樣全部圖層本來就有、照舊保留：它決定複製哪些圖層的畫面，取樣區決定從哪裏複製。
    _66：爲甚麼有的原版筆刷流暢、有的卡，卡的也減輕了：差別在每走一個筆刷直徑要蓋多少印章、雙筆再乘二、濕混或原地鋪的路徑再加成。乾的單筆約二十個印章一個直徑；重的（油畫、水粉、馬克筆、水銀的副筆）是幾百個——間距觸底又疊二到四個 count、主副筆齊下、還要濕混或原地鋪，被平滑扣住的 tip 每幀整段重鋪。外觀不改；改的是：一幀重幀不再拖著後面的輕幀多等一個刷新幾十幀（幀節拍器的繪製時間估計改爲每幀回落四分之一，回到低延遲要留的餘裕不變），銳利 shape／grain 筆刷也不再白付一次結果被丟掉的過濾採樣。
    _65：原版筆刷延遲減輕：輕幀改爲所有 GPU 都在 GPU 畫上一幀時同時錄製下一幀（不再只有 OpenGL ES 與弱 GPU），錄製與繪製不再一幀一幀輪流等；毛玻璃面板與窗口不再每幀重做合成圖縮小副本（模糊本來就看不出稀疏採樣）；筆觸 tip 每幀複製筆刷時也不再複製約 170 條設定。
    _64：圖層面板兩個不透明度滑桿都能設定圖層不透明度、而且同步了：上面那個（Photoshop 式、在填色旁邊）鬆手時不再把打開時的值寫回去蓋掉拖動的結果，下面圖層列裏那個也會跟著別處改的不透明度走（上面那個、復原／重做、雙指拖動）。上面的填色滑桿同樣會跟著 fx 面板裏改的填色不透明度與復原走。
    _63：打開 Photoshop 快捷鍵方案後，原來的快捷鍵不再失效：L 又能開圖層了（F7 也可以，F6 開顏色，都是 Photoshop 的面板鍵），S 選區、C 顏色、U 色相／飽和度、K 動作、D 取消選取、J 複製圖層、Ctrl+A 複製畫布、Ctrl+G 灰階檢視也都保留原來的作用，之前這些鍵在 Photoshop 方案裏按了沒反應。Photoshop 自己的鍵（P、V、M、T、G、I、H、Z、Ctrl+T、Ctrl+Shift+N、Ctrl+Shift+I、Alt+Delete）不變。
    _62：圖層入口也放到 ProShop 頂欄了，在色盤旁邊、和原版介面一樣的位置；底部 Dock 的圖層保留，兩個入口開的是同一個面板，面板從點的那個按鈕掛下來。原版介面頂欄本來就有圖層。
    _61：帶粗 fx 描邊大範圍快滑套索填充卡頓再減輕：填充與描邊距離場本來每幀預覽一起算，現在範圍過百萬像素、描邊夠寬時，距離場改四分之一解析製作、直接按該解析讀取，不再跑一整塊展開（抬筆仍整份重做，鋪下的描邊準確均勻），帶描邊的預覽節奏也再放慢一點。
    _60：帶粗 fx 描邊大範圍快滑套索填充卡頓減輕：畫的時候，寬範圍的描邊距離場改半解析製作再展開回來（抬筆時整份重做，鋪下的描邊準確），距離場收尾趟減半，縮小副本改按變化的條帶重做、不再按整框，填充覆蓋改按長段上傳，帶描邊的預覽節奏也放慢一點，幀與幀之間更順。
    _59：縮小顯示時，fx 描邊（及投影／發光）不再殘留舊形狀碎片、粗細不勻：縮小副本改爲按效果伸出的整圈重做，不只重做畫筆改到的地方。描摹視圖與預覽條帶邊緣的內描邊一併修好。
    _58：fx 描邊寬度繞形狀一圈又均勻了：距離場不再讀取播種範圍外上一份合成的舊種子（條帶邊緣舊種子比眞種子更近，描邊粗細就抖、舊形狀的描邊碎片還會出現在新形狀裏），_57 拿掉的收尾趟也加回來、跑兩遍。
    _57：fx 描邊縮得很小時寬度保持正常：畫布縮小顯示改爲所有 GPU 都用合成圖的縮小平均副本，不再只有 OpenGL ES 與弱 GPU——之前縮過頭時稀疏採樣讓描邊粗細不勻。也更省（顯示每像素 4 次採樣，原 16 次）；帶外描邊的套索填充卡頓減輕：描邊距離場少跑兩趟收尾，沒有內效果的圖層也不再每幀預覽都跑一整塊內效果。
    _56：合併官方 nightly v0.0.9-beta-nightly.20261219.1 的修復（筆刷延遲、記憶體、圖層面板、捲動、外掛瀏覽與官方 29 語言本地化）進 ProShop C，漢化、ProShop 介面與全部追加功能保留；版本號前段跟官方，官方是 beta 就帶 beta。
    _55：範圍大、滑得快的套索填充再減輕卡頓（已不閃黑）：填充輪廓的點本來約一像素一個，改抽稀到約兩像素一個、尖角保留，每幀要付的邊少一半；邊改爲全部只排一次序，不再每個分片各排一遍；覆蓋採樣由每行十六子行改八子行；大的預覽變化最多等三十分之一秒（原二十分之一），預覽跟筆更貼。抬筆鋪下的形狀差不到一像素。
    _54：範圍大、滑得快的套索填充卡頓與閃爍減輕，帶不帶粗 fx 描邊都一樣：大的預覽變化改按節奏鋪，筆的取樣先合併進下一次，不再每幀把新楔形整個合成；帶 fx 描邊時條帶更早合併成一塊（距離場只跑一遍，不逐條帶跑）；多條帶合成需要的 uniform 也算全了——之前少算，整份寫入被拒，畫布在正常幀之間閃黑。
    _53：套索填充畫快時不再一跳一跳卡住，圖層上有粗的 fx 描邊也一樣：畫面只在填充變化的條帶裏重做，不再把掃過的楔形整個外框重算（描邊的距離場也只跑變化帶）；鋪填充本身每像素也便宜得多（像素値查表、覆蓋按長段計數）。
    _52：點開堆疊改爲同樣的 ProShop 作品庫佈局（左側導航、搜尋、作品卡片），標題列有堆疊名與返回按鈕，不再退回原版佈局；原版風格裏長堆疊名也不再跑到主題按鈕底下。新建畫布面板（及共用同組顏色的圖片來源選項）改深藍底，標題與尺寸標籤看得清了。fx 描邊改用眞距離場（由畫面邊緣跳躍洪泛算最近距離），不再拿模糊 alpha 反推距離：不用放大邊緣也平滑、凸尖不缺口；也更省（約十趟每像素 9 次採樣，原模糊 144–240 次），粗描邊配套索填充的小卡頓減輕。寬模糊（發光、投影）改六環粗步採樣，窄模糊保留細環。
    _51：頂欄套索填充的葉子改圓潤一點：葉身短而胖、葉尖柔和、葉柄短而彎（兩種介面風格同步）。作品庫設定旁加主題按鈕（原版風格頂欄也有），點一下切換 ProShop／原版 Procreate。版本號改爲 0.0.9.051-beta：原官方版本號加我們的編號遞增，穩定後收成 0.0.9.1，官方更新時前段跟進。修 fx 描邊放大時邊緣的鋸齒：邊緣模糊改十環細步採樣，描邊邊緣改平滑斜坡淡出，仍在手機畫得出來的整像素採樣結構內。
    _50：圖層效果描邊邊緣在手機畫得出來的採樣結構內重新修：邊緣模糊改爲六環固定整像素採樣到三倍 sigma，每環按高斯在該環帶的質量加權（尾部折入外環、不跳環），描邊邊緣更平滑、寬度更貼近設定値；發光、陰影、內效果與斜面共用同一邊緣讀法。
    _49：修匯入 PSD（或重開匯入的作品）後畫布變深色格綫、內容不見：圖層效果邊緣模糊改回手機畫得出來的整像素環採樣，再小步加寬一環、按面積加權，描邊邊緣一樣平滑。_48 的輕量過濾採樣在部分手機依然畫不出來。
    _48：修匯入 PSD 後畫布變深色格綫、內容不見：_47 圖層效果邊緣的算法在手機 GPU 上太重又用了中途 return，畫布畫不出來；改回手機跑得動的採樣量、單一 return，描邊邊緣一樣平滑。
    _47：套索填充從外掛頁搬出來：頂欄加一片葉子（兩種介面風格都有），點一下就開關每筆套索填充；無限外掛或套索填充功能沒開時會一併自動打開。圖層效果邊緣（描邊、發光、陰影、斜面）改平滑、寬度按設定，不再毛糙縮水；各效果顏色改開軟件自己的色盤（小一號），不再是簡陋選色。
    _46：PSD 匯入更接近 Photoshop：文字描邊寬度對上 PS 合成圖，群組不透明度／混合保留，仿粗／仿斜、小型大寫、自由連字與字元描邊轉成可編輯設定，色彩平衡與相片濾鏡轉成可編輯曲綫（近似）。
    _45：字形面板顯示 PSD 文字自己的設定，不再是默認値：打開時重新讀取選中文字，行距顯示 Photoshop 的整體行距，字偶距／字距用 Photoshop 單位，文字圖層的描邊／陰影／發光也進到每一段樣式。
    _44：文字樣式面板現在字體本身也會顯示選中，不只樣式：內置 CJK 字體進了字體清單，清單裏沒有自己一列的字體（匹配到的系統字體，或保留原名的缺字）會置頂顯示選中，清單也會捲到選中的字體。
    _43：PSD 文字圖層的字體打開時自動匹配選上（裝置上有就選：內置、系統或匯入的字體，按 PostScript 名、家族與最接近字重）；沒有的字體會在匯入提示裏寫明缺哪個，先用替代字體。
    _42：PSD 文字設定打開時眞轉換進來，不只保留畫面：行距（直排欄距按 PS 的間距，不再重疊擠在一起、超出選取框）、水平／垂直縮放、字偶距、全大寫、刪除綫、連字與每一段樣式都變成可編輯設定。旋轉文字的選取框、游標、選取環與點選位置跟著文字轉，不再正著套在外面，框外畫布稍微變暗區分邊界。關於頁按鈕與關閉符號、以及顏色／光影／快速選單／數値面板的同類按鈕，不再深底深字看不見。編輯文字時底欄新增「移動」按鈕：收起鍵盤拖動文字就位，再點一次叫回鍵盤。
    _41：ProShop 新主題下，作品的分享／複製／刪除選單改豎著排在卡片上，不再橫排溢出螢幕邊（堆疊也一樣）；原版 Procreate 風格保持橫排。文字描邊像 PS 一樣圓潤連續、沒有切口；普通／智慧／向量圖層的粗描邊與發光邊緣採樣更細、邊緣平滑；PSD 投影／斜面／光澤的光源角度與斜面軟化按 PS 自己的鍵讀；群組圖層效果匯入時會逐層提示，不再默默消失。匯入的 PSD 文字圖層打開就顯示描邊、投影與發光，和 PS 一樣，不用先編輯才出現。字元後加變體選擇符（IVS）能選字體的異體字字形；文字效果頁新增 OpenType 開關（salt、ss01、ss02、liga、dlig、frac）。
    _40：PSD 相容：轉了角度的文字圖層現在可編輯匯入、角度保留（直排加旋轉的兩個文字圖層都還是文字）；色相／飽和度、自然飽和度、曝光、黑白、漸層對應、閾值、色調分離調整與純色／漸層填充現在都可編輯匯入，曲綫按 PS 眞實格式讀，羽化蒙版保留，沒有對應功能的調整不再變成普通白色圖層。沒辦法完整保留的圖層，匯入後會逐層列出來告訴你。筆刷設定介面也統一 ProShop PS+Procreate 面板風（帶標籤的面板分頁加藍條、面板按鈕、完成膠囊），原版風格不動。
    _39：少部分仍是 Procreate 色調的界面統一 ProShop 深藍毛玻璃（原版風格不動）：調整、筆刷設定及其鍵盤／曲綫／傾斜預覽、顏色、圖層／fx、選取、變形、裁切、輔助綫、動畫、文字、參考、畫布資訊、手勢、自訂畫布、源代碼編輯、濾鏡／紋理庫、快速選單、伴隨窗口、提示與對話框、工具標題列、設定頁。筆刷參數一個不減，面板標題與導航列偏 PS 排版，控件保持 Procreate 簡約。
    _38：修作品卡片下方文字出界：縮圖改貼卡片頂部、卡片加高，名稱／尺寸／日期都留在卡片裏，下方留有餘量。
    _37：設定介面不再顯示更新日誌，只留關於頁。
    _36：ProShop 作品庫按設計圖眞改佈局，不只是換色：左側導航（最近／全部作品／堆疊篩選作品、本地備份、設定、底部版本號）、標題旁右上匯入／照片／新建、搜尋作品名、排序選項（全部／最近開啟／依名稱）加選擇、作品檔案卡片資訊列（名稱／尺寸／日期／選了備份資料夾時顯示已備份）。字標 C 漸變調柔和，和藍色主題協調。原版 Procreate 風格作品庫不變。
    _35：作品庫換上 ProShop 樣子：深藍漸層背景代替平色，標題用 ProShop C 字標（C 帶筆刷漸變）代替純白名字，選擇／匯入／照片膠囊改毛玻璃、新增按鈕改藍色，作品卡片圓角加大、陰影加深，本地備份入口改玻璃膠囊。原版 Procreate 風格的作品庫不變。
    _34：橡皮擦放到 ProShop 頂欄筆刷旁邊，和原版頂欄一樣並排——點一下切換橡皮，長按取目前筆刷，橡皮使用中會亮起。插件圖層（向量圖層）的默認名稱和原本圖層一樣跟隨語言，舊作品裏的也一樣。作品庫右上角匯入和照片直接顯示，不再折疊進更多。日文韓文補齊新增功能譯文，圖層默認名稱也跟隨。
    _33：PS 色階與色相/飽和度調整圖層：「＋」選單的調整圖層清單新增色階（通道 RGB／紅／綠／藍，輸入陰影／中間調 gamma／輸入高光，輸出陰影／輸出高光，用 PS 的 0–255 單位）和合併的色相/飽和度（色相 −180°–180°、飽和度與明度 −100–100，另有著色）——兩個都是非破壞調整圖層，滑桿即時預覽，之後隨時可再改參數，和其他調整一樣。
    _32：PS 動作面板：圖層面板加「動作」分頁（原版 Procreate 風格在圖層面板也有「動作」按鈕）——錄製一串操作、停止，就能在任何作品上播放，面板裏可重新命名、刪除、看步驟清單；動作保存在裝置上。可錄製：新增／複製／刪除／合併／填色／反相／清除圖層、不透明度、混合模式、顯示隱藏、重新命名、翻轉畫布、選區反選／取消／複製到圖層、套用的調整；播放時每步作用於當時的目前圖層。筆跡、變形與工具拖動不錄製。
    _31：PS 物件選擇工具：選區工具加第六種方式——點一下一個東西，或拖框把它框起來，就沿它的顏色邊緣自動選中（填洞、柔和邊緣）；加／減模式都能用，一次一個復原步驟。這是輕量顏色／邊緣區域生長，不是 AI 分割：和背景同色的部分可能漏選，弱邊緣可能漏出去。
    _30：PS 快速選擇工具：選區工具加第五種方式——筆刷塗抹過一個東西，選區就沿它的顏色邊緣自動擴展（邊緣感知、柔和邊緣）；工具列有筆刷大小滑桿，加／減模式都能用，一筆一個復原步驟。
    _29：PS 路徑面板：「路徑」分頁列出作品裏保存的每條路徑，帶形狀縮圖與所在圖層——新建、鋼筆工具編輯、重新命名、描邊、填色、建立選取範圍、刪除，全部眞生效；選區可轉爲路徑（描最大外輪廓，簡化成可編輯錨點）。
    _28：PS 歷史記錄面板：圖層面板加「歷史」分頁（原版 Procreate 風格在圖層面板也有「歷史」按鈕），每一步最新在上列出來——點任一步就跳回或前進到那一步，目前位置之後的步驟變灰、目前步高亮，最底下是開啟時狀態；快照記下你當時站的位置，一點還原（和 PS 一樣只在這次開啟期間有效；步驟已被新操作分支掉的快照會提示已失效，不會亂跳）。
    _27：PS 通道面板：RGB／紅／綠／藍／Alpha 查看切換（畫布眞顯示單通道），選區存爲通道，通道載入選區（帶縮圖，可刪除）；新主題下允許所有面板浮動修復（從 Dock 向上彈的面板頂邊也有抓手）；每次打開彈窗說明基於 ProCraft 改版、非官方、AI 輔助，勾選不再顯示後不再彈。
    _26：按你的決定移除雲端同步：WebDAV 入口與狀態列全部拿掉；本地備份保留（匯入匯出、選資料夾定期自動備份，總量約 1G 輪換刪最舊）。
    _25：修橡皮筋拖尾：_22／_23 手感預設誤改的防抖與動態過濾，升級時一次性還原爲零，快捷操作頁另有一鍵還原按鈕；預設永不再碰防抖。天翼雲 WebDAV 安全連線修復（HTTP/1.1 加相容 TLS 回退，證書校驗不變），SSL 錯誤顯示眞實原因。
    _24：手感預設眞實改變粗細與壓感響應，不再動你的防抖；WebDAV 眞能連上（之前 PROPFIND／MKCOL 在到達伺服器前就被拒）；天翼雲提示改手機號加登錄密碼；刷新率按鈕不再擠壓；新增本更新日誌；版本號加上我們自己的編號（0.0.9-beta+psc.24）。
    _23：天翼雲地址改 dav.ctyun.cn；關於頁圖示與 C 漸變；濾鏡合併加收藏館選單；簡日韓字體眞切換；秋空黑體補字；手感預設拉開差距。
    _22：WebDAV 同步加登入綁定（預設天翼雲）、自動上傳、刪除同步；本地備份匯入匯出與選資料夾自動備份；快捷操作頁（低延遲、防崩潰、手感預設、刷新率、吸色調色盤）。
    _21：改名 ProShop C、圖示定版；面板錨定圖示帶尖角；按語言字體；圖層默認名跟語言；自訂主題匯入匯出；關於頁授權原文與 AI 輔助標註。
    _20：新 UI 對齊設計稿、全介面統一風格、保留介面風格開關。
    _18–_19：內容感知填充；PS 濾鏡收藏館；圖層批（剪裁遮色片、調整／填充圖層、鎖定、向量蒙版、複製圖層樣式、圖層複合）；蒙版連結鏈；ProShop 新 UI。
    _15–_17：筆觸卡頓治理；智慧圖層卡頓根因修復（每幀把整張圖片格式化成字串）。
    _14：混合顏色帶卡頓修復；PS 標尺輔助綫；毛玻璃開關與強度。
    _11–_13：fx 修復；fx 面板按 PS 對齊；混合選項與混合顏色帶。
    _9–_10：PS 級 fx 對話框；外層效果眞混合；自訂圖案圖片；等高綫編輯器。
    _8：智慧／向量圖層；鋼筆工具；fx 圖層效果；PSD 匯入保留圖層樣式；PS 快捷鍵方案。
    _6–_7：顏色面板分頁修復；選色器下方吸管加 Hex 一行。
    _4–_5：空格只平移、Q 快速選單、Esc 回作品庫；六鍵可自訂。
    _1–_3：繁簡漢化；應用內語言切換；PS 式文字樣式；愛筆思畫式滑桿；持久簽名鑰匙，覆蓋升級保留資料。
    """.trimIndent(),
    """
    更新日志
    0.0.9.2026.12.21-beta：应用图标换成一道弯曲成 C 的笔触。文字编辑中取消输入状态后，画布快捷键又能移动画布了（空格平移、缩放、旋转拖动都算）。竖排里英文单词之间的间隔改为词距，不再占一整格。
    _68：垂直只作用于选中的文字：横排里选中段成一栏，竖排里选中段可改回横置，其余不动。竖排里夹在中文之间的英文单词、数字、英文标点改为水平正置、左到右站在一格里，不再转向沿栏向下。单击文字框外只取消输入（收键盘、快捷键还给画布），编辑保留；再点一下框外，或按 Esc，才取消文字编辑。导入字体的粗体与斜体现在会去同族其他文件找真字面，没有就合成，不再亮着却还是原样。
    _67：文字编辑和普通输入框一样了，编辑时画布也照样能动：双指在文字框外拖动、捏合、旋转都能移动画布，编辑不中断（双指快点仍是撤销、三指重做）；点击空白处取消输入、收起键盘，画布快捷键立刻能用，包括空格平移，按住平移键用手指拖也能移画布。光标会闪烁，竖排也一样；长按选中一个词、拖动再扩大选区，鼠标左键按下放光标、拖动选字，选区两端的手柄可以拖动调整，选区上方有剪切／复制／粘贴／全选。竖排中文标点按竖排书写站好：用字体自己的竖排替换形（引号、括号在栏里转正方向，省略号顺栏往下，点号按字体的竖排位置），字体没有竖排形、还留在字格左下的点号移到右上，引号、括号、破折号、省略号、波浪线在字体没有竖排形时直接转九十度画。底部工具栏主行直接加了“添加文字”，不用再进更多里找。竖排里英文单词、阿拉伯数字、英文标点整词横置、顺栏往下，周围中文照旧竖排。内容感知填充加了采样区，和 Photoshop 的工作区一样：自动（默认）只从和选区周围相像的地方复制，矩形是选区周围全部、和以前一样，自定义是自己涂出采样范围——可以加、可以减，笔刷大小可调。采样所有图层本来就有、照旧保留：它决定复制哪些图层的画面，采样区决定从哪里复制。
    _66：为什么有的原版笔刷流畅、有的卡，卡的也减轻了：差别在每走一个笔刷直径要盖多少印章、双笔再乘二、湿混或原地铺的路径再加成。干的单笔约二十个印章一个直径；重的（油画、水粉、马克笔、水银的副笔）是几百个——间距触底又叠二到四个 count、主副笔齐下、还要湿混或原地铺，被平滑扣住的 tip 每帧整段重铺。外观不改；改的是：一帧重帧不再拖着后面的轻帧多等一个刷新几十帧（帧节拍器的绘制时间估计改为每帧回落四分之一，回到低延迟要留的余裕不变），锐利 shape／grain 笔刷也不再白付一次结果被丢掉的过滤采样。
    _65：原版笔刷延迟减轻：轻帧改为所有 GPU 都在 GPU 画上一帧时同时录制下一帧（不再只有 OpenGL ES 与弱 GPU），录制与绘制不再一帧一帧轮流等；毛玻璃面板与窗口不再每帧重做合成图缩小副本（模糊本来就看不出稀疏采样）；笔触 tip 每帧复制笔刷时也不再复制约 170 条设置。
    _64：图层面板两个不透明度滑杆都能设置图层不透明度、而且同步了：上面那个（Photoshop 式、在填充旁边）松手时不再把打开时的值写回去盖掉拖动的结果，下面图层行里那个也会跟着别处改的不透明度走（上面那个、撤销／重做、双指拖动）。上面的填充滑杆同样会跟着 fx 面板里改的填充不透明度与撤销走。
    _63：打开 Photoshop 快捷键方案后，原来的快捷键不再失效：L 又能开图层了（F7 也可以，F6 开颜色，都是 Photoshop 的面板键），S 选区、C 颜色、U 色相／饱和度、K 动作、D 取消选取、J 复制图层、Ctrl+A 复制画布、Ctrl+G 灰阶检视也都保留原来的作用，之前这些键在 Photoshop 方案里按了没反应。Photoshop 自己的键（P、V、M、T、G、I、H、Z、Ctrl+T、Ctrl+Shift+N、Ctrl+Shift+I、Alt+Delete）不变。
    _62：图层入口也放到 ProShop 顶栏了，在色盘旁边、和原版界面一样的位置；底部 Dock 的图层保留，两个入口开的是同一个面板，面板从点的那个按钮挂下来。原版界面顶栏本来就有图层。
    _61：带粗 fx 描边大范围快滑套索填充卡顿再减轻：填充与描边距离场本来每帧预览一起算，现在范围过百万像素、描边够宽时，距离场改四分之一解析制作、直接按该解析读取，不再跑一整块展开（抬笔仍整份重做，铺下的描边准确均匀），带描边的预览节奏也再放慢一点。
    _60：带粗 fx 描边大范围快滑套索填充卡顿减轻：画的时候，宽范围的描边距离场改半解析制作再展开回来（抬笔时整份重做，铺下的描边准确），距离场收尾趟减半，缩小副本改按变化的条带重做、不再按整框，填充覆盖改按长段上传，带描边的预览节奏也放慢一点，帧与帧之间更顺。
    _59：缩小显示时，fx 描边（及投影／发光）不再残留旧形状碎片、粗细不匀：缩小副本改为按效果伸出的整圈重做，不只重做画笔改到的地方。描摹视图与预览条带边缘的内描边一并修好。
    _58：fx 描边宽度绕形状一圈又均匀了：距离场不再读取播种范围外上一份合成的旧种子（条带边缘旧种子比真种子更近，描边粗细就抖、旧形状的描边碎片还会出现在新形状里），_57 拿掉的收尾趟也加回来、跑两遍。
    _57：fx 描边缩得很小时宽度保持正常：画布缩小显示改为所有 GPU 都用合成图的缩小平均副本，不再只有 OpenGL ES 与弱 GPU——之前缩过头时稀疏采样让描边粗细不匀。也更省（显示每像素 4 次采样，原 16 次）；带外描边的套索填充卡顿减轻：描边距离场少跑两趟收尾，没有内效果的图层也不再每帧预览都跑一整块内效果。
    _56：合并官方 nightly v0.0.9-beta-nightly.20261219.1 的修复（笔刷延迟、内存、图层面板、滚动、插件浏览与官方 29 语言本地化）进 ProShop C，汉化、ProShop 界面与全部追加功能保留；版本号前段跟官方，官方是 beta 就带 beta。
    _55：范围大、滑得快的套索填充再减轻卡顿（已不闪黑）：填充轮廓的点本来约一像素一个，改抽稀到约两像素一个、尖角保留，每帧要付的边少一半；边改为全部只排一次序，不再每个分片各排一遍；覆盖采样由每行十六子行改八子行；大的预览变化最多等三十分之一秒（原二十分之一），预览跟笔更贴。抬笔铺下的形状差不到一像素。
    _54：范围大、滑得快的套索填充卡顿与闪烁减轻，带不带粗 fx 描边都一样：大的预览变化改按节奏铺，笔的采样先合并进下一次，不再每帧把新楔形整个合成；带 fx 描边时条带更早合并成一块（距离场只跑一遍，不逐条带跑）；多条带合成需要的 uniform 也算全了——之前少算，整份写入被拒，画布在正常帧之间闪黑。
    _53：套索填充画快时不再一跳一跳卡住，图层上有粗的 fx 描边也一样：画面只在填充变化的条带里重做，不再把扫过的楔形整个外框重算（描边的距离场也只跑变化带）；铺填充本身每像素也便宜得多（像素值查表、覆盖按长段计数）。
    _52：点开堆叠改为同样的 ProShop 作品库布局（左侧导航、搜索、作品卡片），标题栏有堆叠名与返回按钮，不再退回原版布局；原版风格里长堆叠名也不再跑到主题按钮底下。新建画布面板（及共用同组颜色的图片来源选项）改深蓝底，标题与尺寸标签看得清了。fx 描边改用真距离场（由画面边缘跳跃洪泛算最近距离），不再拿模糊 alpha 反推距离：不用放大边缘也平滑、凸尖不缺口；也更省（约十趟每像素 9 次采样，原模糊 144–240 次），粗描边配套索填充的小卡顿减轻。宽模糊（发光、投影）改六环粗步采样，窄模糊保留细环。
    _51：顶栏套索填充的叶子改圆润一点：叶身短而胖、叶尖柔和、叶柄短而弯（两种界面风格同步）。作品库设置旁加主题按钮（原版风格顶栏也有），点一下切换 ProShop／原版 Procreate。版本号改为 0.0.9.051-beta：原官方版本号加我们的编号递增，稳定后收成 0.0.9.1，官方更新时前段跟进。修 fx 描边放大时边缘的锯齿：边缘模糊改十环细步采样，描边边缘改平滑斜坡淡出，仍在手机画得出来的整像素采样结构内。
    _50：图层效果描边边缘在手机画得出来的采样结构内重新修：边缘模糊改为六环固定整像素采样到三倍 sigma，每环按高斯在该环带的重量加权（尾部折入外环、不跳环），描边边缘更平滑、宽度更贴近设定值；发光、阴影、内效果与斜面共用同一边缘读法。
    _49：修导入 PSD（或重开导入的作品）后画布变深色格线、内容不见：图层效果边缘模糊改回手机画得出来的整像素环采样，再小步加宽一环、按面积加权，描边边缘一样平滑。_48 的轻量过滤采样在部分手机依然画不出来。
    _48：修导入 PSD 后画布变深色格线、内容不见的第一次尝试（减轻效果边缘采样、单一 return），没修好所有手机，见 _49。
    _47：套索填充从插件页搬出来：顶栏加一片叶子（两种界面风格都有），点一下就开关每笔套索填充；无限插件或套索填充功能没开时会一并自动打开。图层效果边缘（描边、发光、阴影、斜面）改平滑、宽度按设定，不再毛糙缩水；各效果颜色改开软件自己的色盘（小一号），不再是简陋选色。
    _46：PSD 导入更接近 Photoshop：文字描边宽度对上 PS 合成图，图层组不透明度／混合保留，仿粗／仿斜、小型大写、自由连字与字符描边转成可编辑设置，色彩平衡与照片滤镜转成可编辑曲线（近似）。
    _45：字形面板显示 PSD 文字自己的设置，不再是默认值：打开时重新读取选中文字，行距显示 Photoshop 的整体行距，字偶距／字距用 Photoshop 单位，文字图层的描边／阴影／发光也进到每一段样式。
    _44：文字样式面板现在字体本身也会显示选中，不只样式：内置 CJK 字体进了字体列表，列表里没有自己一列的字体（匹配到的系统字体，或保留原名的缺字）会置顶显示选中，列表也会滚到选中的字体。
    _43：PSD 文字图层的字体打开时自动匹配选上（设备上有就选：内置、系统或导入的字体，按 PostScript 名、家族与最接近字重）；没有的字体会在导入提示里写明缺哪个，先用替代字体。
    _42：PSD 文字设置打开时真转换进来，不只保留画面：行距（直排栏距按 PS 的间距，不再重叠挤在一起、超出选框）、水平／垂直缩放、字偶距、全大写、删除线、连字与每一段样式都变成可编辑设置。旋转文字的选框、光标、选取环与点选位置跟着文字转，不再正着套在外面，框外画布稍微变暗区分边界。关于页按钮与关闭符号、以及颜色／光影／快速菜单／数值面板的同类按钮，不再深底深字看不见。编辑文字时底栏新增“移动”按钮：收起键盘拖动文字就位，再点一次叫回键盘。
    _41：ProShop 新主题下，作品的分享／复制／删除菜单改竖着排在卡片上，不再横排溢出屏幕边（堆叠也一样）；原版 Procreate 风格保持横排。文字描边像 PS 一样圆润连续、没有切口；普通／智能／矢量图层的粗描边与发光边缘采样更细、边缘平滑；PSD 投影／斜面／光泽的光源角度与斜面软化按 PS 自己的键读；图层组图层效果导入时会逐层提示，不再默默消失。导入的 PSD 文字图层打开就显示描边、投影与发光，和 PS 一样，不用先编辑才出现。字符后加变体选择符（IVS）能选字体的异体字字形；文字效果页新增 OpenType 开关（salt、ss01、ss02、liga、dlig、frac）。
    _40：PSD 兼容：转了角度的文字图层现在可编辑导入、角度保留（竖排加旋转的两个文字图层都还是文字）；色相／饱和度、自然饱和度、曝光、黑白、渐变映射、阈值、色调分离调整与纯色／渐变填充现在都可编辑导入，曲线按 PS 真实格式读，羽化蒙版保留，没有对应功能的调整不再变成普通白色图层。没办法完整保留的图层，导入后会逐层列出来告诉你。笔刷设置界面也统一 ProShop PS+Procreate 面板风（带标签的面板分页加蓝条、面板按钮、完成胶囊），原版风格不动。
    _39：少部分仍是 Procreate 色调的界面统一 ProShop 深蓝毛玻璃（原版风格不动）：调整、笔刷设置及其键盘／曲线／倾斜预览、颜色、图层／fx、选取、变形、裁切、辅助线、动画、文字、参考、画布信息、手势、自定义画布、源代码编辑、滤镜／纹理库、快速菜单、伴随窗口、提示与对话框、工具标题列、设置页。笔刷参数一个不减，面板标题与导航列偏 PS 排版，控件保持 Procreate 简约。
    _38：修作品卡片下方文字出界：缩略图改贴卡片顶部、卡片加高，名称／尺寸／日期都留在卡片里，下方留有余量。
    _37：设置界面不再显示更新日志，只留关于页。
    _36：ProShop 作品库按设计图真改布局，不只是换色：左侧导航（最近／全部作品／堆叠筛选作品、本地备份、设置、底部版本号）、标题旁右上导入／照片／新建、搜索作品名、排序选项（全部／最近打开／按名称）加选择、作品文件卡片信息列（名称／尺寸／日期／选了备份文件夹时显示已备份）。字标 C 渐变调柔和，和蓝色主题协调。原版 Procreate 风格作品库不变。
    _35：作品库换上 ProShop 样子：深蓝渐变背景代替平色，标题用 ProShop C 字标（C 带笔刷渐变）代替纯白名字，选择／导入／照片胶囊改毛玻璃、新建按钮改蓝色，作品卡片圆角加大、阴影加深，本地备份入口改玻璃胶囊。原版 Procreate 风格的作品库不变。
    _34：橡皮擦放到 ProShop 顶栏笔刷旁边，和原版顶栏一样并排——点一下切换橡皮，长按取当前笔刷，橡皮使用中会亮起。插件图层（矢量图层）的默认名称和原本图层一样跟随语言，旧作品里的也一样。作品库右上角导入和照片直接显示，不再折叠进更多。日文韩文补齐新增功能译文，图层默认名称也跟随。
    _33：PS 色阶与色相/饱和度调整图层：“＋”菜单的调整图层清单新增色阶（通道 RGB／红／绿／蓝，输入阴影／中间调 gamma／输入高光，输出阴影／输出高光，用 PS 的 0–255 单位）和合并的色相/饱和度（色相 −180°–180°、饱和度与明度 −100–100，另有着色）——两个都是非破坏调整图层，滑块实时预览，之后随时可再改参数，和其他调整一样。
    _32：PS 动作面板：图层面板加“动作”分页（原版 Procreate 风格在图层面板也有“动作”按钮）——录制一串操作、停止，就能在任何作品上播放，面板里可重命名、删除、看步骤清单；动作保存在设备上。可录制：新增／复制／删除／合并／填充／反相／清除图层、不透明度、混合模式、显示隐藏、重命名、翻转画布、选区反选／取消／复制到图层、应用的调整；播放时每步作用于当时的当前图层。笔迹、变换与工具拖动不录制。
    _31：PS 对象选择工具：选区工具加第六种方式——点一下一个东西，或拖框把它框起来，就沿它的颜色边缘自动选中（填洞、柔和边缘）；加／减模式都能用，一次一个撤销步骤。这是轻量颜色／边缘区域生长，不是 AI 分割：和背景同色的部分可能漏选，弱边缘可能漏出去。
    _30：PS 快速选择工具：选区工具加第五种方式——笔刷涂抹过一个东西，选区就沿它的颜色边缘自动扩展（边缘感知、柔和边缘）；工具栏有笔刷大小滑块，加／减模式都能用，一笔一个撤销步骤。
    _29：PS 路径面板：“路径”分页列出作品里保存的每条路径，带形状缩图与所在图层——新建、钢笔工具编辑、重命名、描边、填充、建立选区、删除，全部真生效；选区可转为路径（描最大外轮廓，简化成可编辑锚点）。
    _28：PS 历史记录面板：图层面板加“历史”分页（原版 Procreate 风格在图层面板也有“历史”按钮），每一步最新在上列出来——点任一步就跳回或前进到那一步，当前位置之后的步骤变灰、当前步高亮，最底下是打开时状态；快照记下你当时站的位置，一点恢复（和 PS 一样只在本次打开期间有效；步骤已被新操作分支掉的快照会提示已失效，不会乱跳）。
    _27：PS 通道面板：RGB／红／绿／蓝／Alpha 查看切换（画布真显示单通道），选区存为通道，通道载入选区（带缩图，可删除）；新主题下允许所有面板浮动修复（从 Dock 向上弹的面板顶边也有抓手）；每次打开弹窗说明基于 ProCraft 改版、非官方、AI 辅助，勾选不再显示后不再弹。
    _26：按你的决定移除云端同步：WebDAV 入口与状态行全部拿掉；本地备份保留（导入导出、选文件夹定期自动备份，总量约 1G 轮换删最旧）。
    _25：修橡皮筋拖尾：_22／_23 手感预设误改的防抖与动态过滤，升级时一次性还原为零，快捷操作页另有一键还原按钮；预设永不再碰防抖。天翼云 WebDAV 安全连接修复（HTTP/1.1 加兼容 TLS 回退，证书校验不变），SSL 错误显示真实原因。
    _24：手感预设真实改变粗细与压感响应，不再动你的防抖；WebDAV 真能连上（之前 PROPFIND／MKCOL 在到达服务器前就被拒）；天翼云提示改手机号加登录密码；刷新率按钮不再挤压；新增本更新日志；版本号加上我们自己的编号（0.0.9-beta+psc.24）。
    _23：天翼云地址改 dav.ctyun.cn；关于页图标与 C 渐变；滤镜合并加收藏馆菜单；简日韩字体真切换；秋空黑体补字；手感预设拉开差距。
    _22：WebDAV 同步加登录绑定（默认天翼云）、自动上传、删除同步；本地备份导入导出与选文件夹自动备份；快捷操作页（低延迟、防崩溃、手感预设、刷新率、吸色调色盘）。
    _21：改名 ProShop C、图标定版；面板锚定图标带尖角；按语言字体；图层默认名跟语言；自定义主题导入导出；关于页授权原文与 AI 辅助标注。
    _20：新 UI 对齐设计稿、全界面统一风格、保留界面风格开关。
    _18–_19：内容感知填充；PS 滤镜收藏馆；图层批（剪裁蒙版、调整／填充图层、锁定、向量蒙版、复制图层样式、图层复合）；蒙版链接链；ProShop 新 UI。
    _15–_17：笔触卡顿治理；智能图层卡顿根因修复（每帧把整张图片格式化成字符串）。
    _14：混合颜色带卡顿修复；PS 标尺辅助线；毛玻璃开关与强度。
    _11–_13：fx 修复；fx 面板按 PS 对齐；混合选项与混合颜色带。
    _9–_10：PS 级 fx 对话框；外层效果真混合；自定义图案图片；等高线编辑器。
    _8：智能／向量图层；钢笔工具；fx 图层效果；PSD 导入保留图层样式；PS 快捷键方案。
    _6–_7：颜色面板分页修复；选色器下方吸管加 Hex 一行。
    _4–_5：空格只平移、Q 快速菜单、Esc 回作品库；六键可自定义。
    _1–_3：繁简汉化；应用内语言切换；PS 式文字样式；爱思画笔式滑杆；持久签名钥匙，覆盖升级保留数据。
    """.trimIndent(),
)
