package io.github.artcraftandroid.procraft.ui

import org.junit.Assert.assertEquals
import org.junit.Test
import java.util.Locale

/**
 * The crop's DPI field in any language (#573 asked the app to follow the system's): it shows its
 * number with a point, and reads what is typed into it with a point or a comma. Shown as "72,0" in
 * Russian, Spanish or German, a digit typed after it made 7205 DPI.
 */
class CropNumberTextTest {
    private val languages = listOf("ru-RU", "es-ES", "de-DE", "fr-FR", "pt-BR", "it-IT", "en-US").map(Locale::forLanguageTag)

    private fun inLanguage(locale: Locale, check: () -> Unit) {
        val was = Locale.getDefault()
        try {
            Locale.setDefault(locale)
            check()
        } finally {
            Locale.setDefault(was)
        }
    }

    @Test
    fun the_dpi_shown_reads_back_in_every_language() {
        for (locale in languages) inLanguage(locale) {
            val shown = cropDpiText(72f)
            assertEquals("$locale", "72.0", shown)
            // a digit typed after it: a little over 72, never 720 or 7205
            assertEquals("$locale", 72.05f, numberTyped(shown + "5").toFloat(), 1e-4f)
            assertEquals("$locale", 300.5f, numberTyped(cropDpiText(300.5f)).toFloat(), 1e-4f)
        }
    }

    @Test
    fun a_decimal_comma_typed_reads_as_a_point() {
        assertEquals("1.5", numberTyped("1,5"))
        assertEquals("300.25", numberTyped("300,25"))
        assertEquals("150", numberTyped("150"))
        // other characters still left out, and seven at most
        assertEquals("12.5", numberTyped("1 2,5 dpi"))
        assertEquals("1234567", numberTyped("123456789"))
    }
}
