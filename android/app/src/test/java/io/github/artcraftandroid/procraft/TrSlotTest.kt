package io.github.artcraftandroid.procraft

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The message slot's pattern is made as the app starts, by Android's regular expressions, which
 * are stricter than the desktop JVM's these tests run on: a brace standing alone stops the app at
 * once. So the pattern is held to Android's rule here, and its use to what it is for.
 */
class TrSlotTest {
    /** Every `{` and `}` in [pattern] is escaped, or opens and closes a counted repeat or a `\p{..}` class. */
    private fun bracesAndroidTakes(pattern: String): Boolean {
        var i = 0
        while (i < pattern.length) {
            val c = pattern[i]
            when {
                c == '\\' -> {
                    // an escape: `\p{..}` / `\P{..}` run to their own `}`
                    if (i + 1 < pattern.length && (pattern[i + 1] == 'p' || pattern[i + 1] == 'P') && i + 2 < pattern.length && pattern[i + 2] == '{') {
                        val end = pattern.indexOf('}', i + 3)
                        if (end < 0) return false
                        i = end + 1
                    } else {
                        i += 2
                    }
                }
                c == '{' -> {
                    val end = pattern.indexOf('}', i + 1)
                    if (end < 0 || !Regex("[0-9]+(,[0-9]*)?").matches(pattern.substring(i + 1, end))) return false
                    i = end + 1
                }
                c == '}' -> return false
                else -> i += 1
            }
        }
        return true
    }

    @Test
    fun theSlotPatternIsOneAndroidsRegularExpressionsTake() {
        assertTrue(TR_SLOT.pattern, bracesAndroidTakes(TR_SLOT.pattern))
        // the rule itself: a lone brace fails, counted repeats and classes pass
        assertTrue(!bracesAndroidTakes("\\{([0-9]+)}"))
        assertTrue(bracesAndroidTakes("[0-9]{1,3}\\p{L}"))
    }

    @Test
    fun aMessagesSlotsTakeItsArguments() {
        assertEquals("2 of 5", tr("{0} of {1}", 2, 5))
        assertEquals("{2} stays", tr("{2} stays", "a"))
    }
}
