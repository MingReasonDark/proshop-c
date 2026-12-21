package io.github.artcraftandroid.procraft.canvas

import io.github.artcraftandroid.procraft.canvas.TextRenderer.Style
import org.junit.Assert.assertEquals
import org.junit.Test

/** The style sheet's lookups of a style never fail, whatever name it asks for (#491). */
class TextStyleLookupTest {
    /** The core's styles, as it gives them with their weights. */
    private val core = listOf(
        Style("Thin", 100, false), Style("Thin Italic", 100, true),
        Style("Light", 300, false), Style("Light Italic", 300, true),
        Style("Regular", 400, false), Style("Italic", 400, true),
        Style("Medium", 500, false), Style("Medium Italic", 500, true),
        Style("Bold", 700, false), Style("Bold Italic", 700, true),
        Style("Black", 900, false), Style("Black Italic", 900, true),
    )

    @Test
    fun aStyleTheListHasIsFoundByItsName() {
        for (s in core) assertEquals(s.name, styleNamed(core, s.name).name)
    }

    @Test
    fun aNameTheListHasntIsTheUprightRegularStyleNotACrash() {
        // a build of the app with its words changed asked for a "Regular" under another name
        // (the report's app showed its labels in Chinese), and an artwork's style may be anyone's
        for (name in listOf("常规", "", "regular", "Book", "Bold Oblique")) {
            assertEquals(name, "Regular", styleNamed(core, name).name)
        }
    }

    @Test
    fun theRegularAndMediumStylesAreFoundByWeightNotByName() {
        assertEquals("Regular", uprightStyle(core, 400).name)
        assertEquals("Medium", uprightStyle(core, 500).name)
        // the names changed (translated), the weights still find them
        val renamed = core.map { Style("x" + it.name.hashCode(), it.weight, it.italic) }
        assertEquals(core[4].name.hashCode().let { "x$it" }, uprightStyle(renamed, 400).name)
        // none of that weight: the nearest upright one; none upright: the nearest at all
        assertEquals("Light", uprightStyle(core.filter { it.weight != 400 && it.weight != 500 }, 380).name)
        assertEquals("Italic", uprightStyle(core.filter { it.italic }, 400).name)
    }

    @Test
    fun importedWeightsSplitIntoFamilyAndStyle() {
        // one font imported in several weights groups under its family, each weight a style
        val cases = mapOf(
            "ChiuKongGothic-CL-Bold" to Triple("ChiuKongGothic-CL", "Bold", 700),
            "ChiuKongGothic-CL-ExtraLight" to Triple("ChiuKongGothic-CL", "ExtraLight", 200),
            "ChiuKongGothic-CL-Heavy" to Triple("ChiuKongGothic-CL", "Heavy", 800),
            "ChiuKongGothic-CL-Light" to Triple("ChiuKongGothic-CL", "Light", 300),
            "ChiuKongGothic-CL-Medium" to Triple("ChiuKongGothic-CL", "Medium", 500),
            "ChiuKongGothic-CL-Normal" to Triple("ChiuKongGothic-CL", "Normal", 400),
            "ChiuKongGothic-CL-Regular" to Triple("ChiuKongGothic-CL", "Regular", 400),
            "Inter-BoldItalic" to Triple("Inter", "Bold Italic", 700),
        )
        for ((name, want) in cases) assertEquals(name, want, TextRenderer.splitStyle(name))
        // no weight word: no split, the face stands as its own family
        for (name in listOf("H-MingLan-B-1", "Inter", "Bold")) {
            assertEquals(name, null, TextRenderer.splitStyle(name))
        }
    }

    @Test
    fun noStylesAtAllStillGiveOne() {
        assertEquals(400, styleNamed(emptyList(), "Regular").weight)
        assertEquals(500, uprightStyle(emptyList(), 500).weight)
    }
}
