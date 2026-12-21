package io.github.artcraftandroid.procraftpocket

import org.junit.Assert.assertEquals
import org.junit.Test

/**
 * The crop's number fields with a keyboard whose decimal key is a comma (Russian, Spanish, German
 * and more, now the app follows the system's language, #573): "1,5" typed is 1.5, never 15.
 */
class PocketNumberTypedTest {
    @Test
    fun a_decimal_comma_typed_reads_as_a_point() {
        assertEquals("1.5", numberTyped("1,5"))
        assertEquals("72.05", numberTyped("72,05"))
        assertEquals("150", numberTyped("150"))
        assertEquals("12.5", numberTyped("1 2,5 dpi"))
        assertEquals("1234567", numberTyped("123456789"))
    }
}
