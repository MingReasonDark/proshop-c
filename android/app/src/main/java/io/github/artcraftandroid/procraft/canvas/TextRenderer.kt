package io.github.artcraftandroid.procraft.canvas

import android.content.res.AssetManager
import android.graphics.RectF
import android.graphics.Typeface
import io.github.artcraftandroid.procraft.core.TextInfo
import io.github.artcraftandroid.procraft.core.TextPicture
import java.io.File
import java.util.concurrent.CountDownLatch

/**
 * Text is laid out and drawn by the shared core (as on every platform, so text draws alike
 * everywhere); here are the fonts it is given (the bundled Inter, the system's, the imported ones
 * kept in the app's files), and the typefaces the text tool lists, each shown in its own face.
 */
object TextRenderer {
    /** A typeface the text tool offers: the name shown, the family it is made from, and
     *  the face's own weight and slant (an imported file's, from its metadata). */
    class Family(val name: String, val family: String, val weight: Int = 400, val italic: Boolean = false)

    /** One imported face of a family group: its style's name (Bold, ExtraLight…) and file. */
    class Member(val style: String, val weight: Int, val italic: Boolean, val family: String)

    /** A family as the font list shows it: one row, its faces in the style list beside it.
     *  [members] is empty for the built-in families, whose styles are the core's own list. */
    class Group(val name: String, val members: List<Member>, val family: String)

    /** The weight words a font file's name may end in, and the weight each stands for. */
    private val WEIGHT_WORDS = listOf(
        "ultralight" to 200, "extralight" to 200, "thin" to 100, "light" to 300,
        "book" to 400, "normal" to 400, "regular" to 400, "roman" to 400,
        "medium" to 500, "semibold" to 600, "demibold" to 600, "bold" to 700,
        "extrabold" to 800, "heavy" to 800, "black" to 900,
    )

    /**
     * A font name split into its family and style: "ChiuKongGothic-CL-Bold" is the family
     * "ChiuKongGothic-CL" in Bold, "…-ExtraLight" in ExtraLight, a trailing Italic or
     * Oblique slants it. Null where the name ends in no weight word.
     */
    fun splitStyle(name: String): Triple<String, String, Int>? {
        var rest = name.trim()
        var italic = false
        for (slant in listOf("Italic", "Oblique")) {
            val at = rest.lowercase().lastIndexOf(slant.lowercase())
            if (at > 0 && at + slant.length == rest.length) {
                italic = true
                rest = rest.substring(0, at).trimEnd('-', '_', ' ')
                break
            }
        }
        val lower = rest.lowercase().replace("-", "").replace("_", "").replace(" ", "")
        for ((word, weight) in WEIGHT_WORDS) {
            if (!lower.endsWith(word) || lower.length == word.length) continue
            // the family is the name up to where the weight word starts, separators trimmed
            var cut = rest.length
            var matched = 0
            while (cut > 0 && matched < word.length) {
                cut--
                if (rest[cut] in "-_ ") continue
                if (rest[cut].lowercaseChar() != word[word.length - 1 - matched]) break
                matched++
            }
            if (matched < word.length) continue
            val family = rest.substring(0, cut).trimEnd('-', '_', ' ')
            if (family.isEmpty()) continue
            val style = rest.substring(cut).trim('-', '_', ' ')
            return Triple(family, if (italic) "$style Italic" else style, weight)
        }
        return null
    }

    /** A weight's usual style name, for a face whose file name says none. */
    fun weightName(weight: Int, italic: Boolean): String {
        val name = when {
            weight <= 150 -> "Thin"
            weight <= 250 -> "ExtraLight"
            weight <= 350 -> "Light"
            weight <= 450 -> "Regular"
            weight <= 550 -> "Medium"
            weight <= 650 -> "SemiBold"
            weight <= 750 -> "Bold"
            weight <= 850 -> "Heavy"
            else -> "Black"
        }
        return if (italic) "$name Italic" else name
    }

    /**
     * The font list grouped by family: imported faces of one family (the same font in
     * several weights, each its own file) stand as one row, their styles beside it;
     * built-ins and single faces keep their own row. Already-imported fonts group as
     * they stand, nothing to import again.
     */
    fun groups(): List<Group> {
        val out = mutableListOf<Group>()
        val at = mutableMapOf<String, Int>()
        for (f in families) {
            if (!f.family.startsWith(FILE)) {
                out += Group(f.name, emptyList(), f.family)
                continue
            }
            val split = splitStyle(f.name)
            val groupName = split?.first ?: f.name
            val style = split?.second ?: weightName(f.weight, f.italic)
            val weight = split?.third ?: f.weight
            val italic = f.italic || style.endsWith("Italic")
            val member = Member(style, weight, italic, f.family)
            val key = groupName.lowercase()
            val index = at[key]
            if (index == null) {
                at[key] = out.size
                out += Group(groupName, listOf(member), f.family)
            } else {
                val old = out[index]
                out[index] = Group(old.name, (old.members + member).sortedWith(compareBy({ it.weight }, { it.italic })), old.family)
            }
        }
        return out
    }

    /** The group [font] belongs to, where it is an imported face of one. */
    fun groupOf(font: String): Group? =
        groups().firstOrNull { group -> group.members.any { it.family == font } }

    /** Every typeface on offer, as the core lists them (the imported ones last, by name). */
    val families = androidx.compose.runtime.mutableStateListOf<Family>()

    /** The styles a family offers: a name, its weight and whether it slants (for its picture). */
    class Style(val name: String, val weight: Int, val italic: Boolean)

    /** The core's styles, with the weights and slants it gives them (the names are its own). */
    val styles: List<Style> = io.github.artcraftandroid.procraft.core.textStyleFaces().map { Style(it.name, it.weight.toInt(), it.italic) }

    /** The upright style of the usual weight: each family's name in the font list is drawn in it. */
    val regular: Style get() = uprightStyle(styles, 400)

    /** The upright medium style: new text's. */
    val medium: Style get() = uprightStyle(styles, 500)

    /** Where the bundled Inter comes from (set once the app starts), for the lists' pictures. */
    var assets: AssetManager? = null

    private val ready = CountDownLatch(1)
    private val prepared = java.util.concurrent.atomic.AtomicBoolean(false)

    /**
     * Gives the core its fonts off the main thread: Inter's faces, the system's (the generic
     * families pointed at them), and the imported ones kept in [fontDir]; then lists them. Once
     * a process (an activity made again, as on turning, gives them no second time).
     */
    fun prepare(assets: AssetManager, fontDir: File) {
        this.assets = assets
        if (!prepared.compareAndSet(false, true)) return
        Thread {
            for (face in INTER_FACES) {
                runCatching { assets.open(face).use { io.github.artcraftandroid.procraft.core.addTextFont(it.readBytes()) } }
            }
            io.github.artcraftandroid.procraft.core.addSystemTextFonts()
            io.github.artcraftandroid.procraft.core.setTextFontFolder(fontDir.path)
            ready.countDown()
            refreshFamilies()
        }.start()
    }

    /** Waits until the core has its fonts (text laid out before would show nothing). */
    private fun fonts() = ready.await()

    /** Waits for the fonts, for work that matches names against them (a PSD import). */
    fun awaitFonts() = fonts()

    /** The typefaces listed again (after a font is imported), on the main thread. */
    fun refreshFamilies() {
        val listed = io.github.artcraftandroid.procraft.core.textTypefaces().map { face ->
            // an imported face's own weight and slant, from the file's metadata
            var weight = 400
            var italic = false
            if (face.family.startsWith(FILE) && android.os.Build.VERSION.SDK_INT >= 29) {
                val path = face.family.removePrefix(FILE).substringBeforeLast('#')
                runCatching {
                    val font = android.graphics.fonts.Font.Builder(java.io.File(path)).build()
                    weight = font.style.weight
                    italic = font.style.slant == android.graphics.fonts.FontStyle.FONT_SLANT_ITALIC
                }
            }
            Family(face.name, face.family, weight, italic)
        }
        android.os.Handler(android.os.Looper.getMainLooper()).post {
            families.clear()
            families.addAll(listed)
        }
    }

    /** Keeps the font file the user chose ([bytes], called [name]) and offers it: its family, or null. */
    fun importFont(bytes: ByteArray, name: String): String? {
        fonts()
        val typeface = io.github.artcraftandroid.procraft.core.importTextFont(bytes, name) ?: return null
        refreshFamilies()
        return typeface.family
    }

    /** [font] in [style] as Android draws it, for the text tool's lists (the canvas's is the core's). */
    fun typeface(font: String, style: String): Typeface {
        val s = styleNamed(styles, style)
        val base = if (font == INTER) {
            val file = when {
                s.weight >= 700 -> "fonts/Inter-Bold.ttf"
                s.weight >= 600 -> "fonts/Inter-SemiBold.ttf"
                s.weight >= 500 -> "fonts/Inter-Medium.ttf"
                else -> "fonts/Inter-Regular.ttf"
            }
            assets?.let { runCatching { Typeface.createFromAsset(it, file) }.getOrNull() } ?: Typeface.SANS_SERIF
        } else if (font.startsWith(FILE)) {
            val path = font.removePrefix(FILE)
            // a collection's later families say where in the file they start
            val start = path.substringAfterLast('#', "").toIntOrNull()
            runCatching {
                if (start != null) Typeface.Builder(path.substringBeforeLast('#')).setTtcIndex(start).build()
                else Typeface.createFromFile(path)
            }.getOrNull() ?: Typeface.SANS_SERIF
        } else {
            Typeface.create(font.ifEmpty { "sans-serif" }, Typeface.NORMAL)
        }
        if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.P) return Typeface.create(base, s.weight, s.italic)
        // before Android 9 a typeface is only bold or not (Inter's file has its weight already)
        val bold = font != INTER && s.weight >= 600
        val style = when {
            bold && s.italic -> Typeface.BOLD_ITALIC
            bold -> Typeface.BOLD
            s.italic -> Typeface.ITALIC
            else -> Typeface.NORMAL
        }
        return Typeface.create(base, style)
    }

    /** The text's box on the canvas, pixels. */
    fun bounds(t: TextInfo): RectF {
        fonts()
        val b = io.github.artcraftandroid.procraft.core.textBox(t)
        return RectF(b[0], b[1], b[0] + b[2], b[1] + b[3])
    }

    /** The text's box corners on the canvas (top left round to bottom left), turned
     *  with the text where it is turned, as a PSD text layer's may be. */
    fun corners(t: TextInfo): List<androidx.compose.ui.geometry.Offset> {
        fonts()
        val c = io.github.artcraftandroid.procraft.core.textBoxCorners(t)
        return (0 until 4).map { androidx.compose.ui.geometry.Offset(c[it * 2], c[it * 2 + 1]) }
    }

    /** The text [s] is editing drawn into its layer (only where it was and now reaches); here, slow. */
    fun drawInto(s: io.github.artcraftandroid.procraft.core.CanvasSession): Boolean {
        fonts()
        return s.drawTextIntoLayer()
    }

    /**
     * Where the caret before [index] (a place in the text as Android counts it, in UTF-16 units)
     * stands on the canvas: x, its top and bottom; for vertical text its two ends across its
     * column instead (right end, then left: x, y, x, y). Null when there is none to show.
     */
    fun caret(t: TextInfo, index: Int): FloatArray? {
        fonts()
        val at = io.github.artcraftandroid.procraft.core.textIndexFromUtf16(t.text, index.coerceAtLeast(0).toUInt())
        return io.github.artcraftandroid.procraft.core.textCaret(t, at).toFloatArray().takeIf { it.size == 3 || it.size == 4 }
    }

    /** The letters from [start] to [end] (UTF-16 places) ringed in [ring] (ARGB), as a picture of the canvas. */
    fun chosen(t: TextInfo, start: Int, end: Int, ring: Int): TextPicture? {
        fonts()
        val from = io.github.artcraftandroid.procraft.core.textIndexFromUtf16(t.text, start.coerceAtLeast(0).toUInt())
        val to = io.github.artcraftandroid.procraft.core.textIndexFromUtf16(t.text, end.coerceAtLeast(0).toUInt())
        return io.github.artcraftandroid.procraft.core.drawChosenText(t, from, to, ring.toUInt())
    }

    const val INTER = "inter"
    /** An imported font's family: this, then the file's path. */
    const val FILE = "file:"
    private val INTER_FACES = listOf(
        "fonts/Inter-Regular.ttf", "fonts/Inter-Medium.ttf", "fonts/Inter-SemiBold.ttf", "fonts/Inter-Bold.ttf",
        // the bundled CJK faces too, so text (a PSD's, say) set in them is
        // matched and selected instead of falling back to a substitute
        "fonts/ChiuKongCL-Regular.ttf", "fonts/ChiuKongCL-Bold.ttf",
        "fonts/NotoSansSC-Regular.ttf", "fonts/NotoSansSC-Bold.ttf",
        "fonts/NotoSansJP-Regular.ttf", "fonts/NotoSansJP-Bold.ttf",
        "fonts/NotoSansKR-Regular.ttf", "fonts/NotoSansKR-Bold.ttf",
    )
}

/**
 * The style called [name] among [styles]; one they don't have (a text's from elsewhere, or a name
 * the app's own build changed) is the upright regular one. Never none: the style sheet drew every
 * family in a "Regular" looked up by name and stopped the app when the list had no such name (#491).
 */
internal fun styleNamed(styles: List<TextRenderer.Style>, name: String): TextRenderer.Style =
    styles.firstOrNull { it.name == name } ?: uprightStyle(styles, 400)

/** The upright style among [styles] nearest [weight] (any, if none is upright); one of that weight when there are none. */
internal fun uprightStyle(styles: List<TextRenderer.Style>, weight: Int): TextRenderer.Style =
    (styles.filter { !it.italic }.ifEmpty { styles }).minByOrNull { kotlin.math.abs(it.weight - weight) }
        ?: TextRenderer.Style("Regular", weight, false)
