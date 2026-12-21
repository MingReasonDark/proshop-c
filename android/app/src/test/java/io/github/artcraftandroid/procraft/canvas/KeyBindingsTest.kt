package io.github.artcraftandroid.procraft.canvas

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The bound keys: how a press matches one, and what setting one runs into. */
class KeyBindingsTest {
    @Test
    fun defaultsMatchAsTheyCame() {
        val bindings = DEFAULT_KEY_BINDINGS
        assertEquals(CustomKeyAction.PAN, customKeyActionFor(bindings, "space", false, false, false))
        assertEquals(CustomKeyAction.ZOOM, customKeyActionFor(bindings, "space", true, false, false))
        assertEquals(CustomKeyAction.ROTATE, customKeyActionFor(bindings, "r", false, false, false))
        // Shift besides R is its snap and back-step; Alt besides Space is □ held while it pans
        assertEquals(CustomKeyAction.ROTATE, customKeyActionFor(bindings, "r", false, true, false))
        assertEquals(CustomKeyAction.PAN, customKeyActionFor(bindings, "space", false, false, true))
        assertEquals(CustomKeyAction.QUICK_MENU, customKeyActionFor(bindings, "q", false, false, false))
        assertEquals(CustomKeyAction.GALLERY, customKeyActionFor(bindings, "escape", false, false, false))
        // Ctrl+R and Ctrl+Q are no binding's: a plugin may bind them, Ctrl+Z stays Undo
        assertNull(customKeyActionFor(bindings, "r", true, false, false))
        assertNull(customKeyActionFor(bindings, "q", true, false, false))
        assertNull(customKeyActionFor(bindings, "z", true, false, false))
        // Alt by itself is the modify key, matched by its own key going down, not as a press
        assertEquals(ModifierKind.ALT, bindings[CustomKeyAction.MODIFY]?.singleModifier)
        assertNull(customKeyActionFor(bindings, "alt", false, false, true))
    }

    @Test
    fun moreModifiersWinAPress() {
        val bindings = DEFAULT_KEY_BINDINGS + mapOf(
            CustomKeyAction.PAN to KeyBinding("h"),
            CustomKeyAction.QUICK_MENU to KeyBinding("h", shift = true),
        )
        assertEquals(CustomKeyAction.PAN, customKeyActionFor(bindings, "h", false, false, false))
        assertEquals(CustomKeyAction.QUICK_MENU, customKeyActionFor(bindings, "h", false, true, false))
    }

    @Test
    fun bindingsKeepAndComeBack() {
        for (binding in listOf(
            KeyBinding("space"),
            KeyBinding("space", command = true),
            KeyBinding("r", shift = true, alt = true),
            KeyBinding("alt"),
            KeyBinding("ctrl"),
            KeyBinding("meta"),
            KeyBinding("shift"),
            KeyBinding("f5", command = true, shift = true, alt = true),
        )) {
            assertEquals(binding, KeyBinding.decode(binding.encode()))
        }
        assertNull(KeyBinding.decode(""))
        assertNull(KeyBinding.decode(null))
        assertNull(KeyBinding.decode("command+alt"))
        assertNull(KeyBinding.decode("hyper+z"))
    }

    private val listed = listOf(
        ListedPress("Undo", "z", true, false, false),
        ListedPress("Redo", "z", true, true, false),
        ListedPress("Redo", "y", true, false, false),
        ListedPress("Paint", "b", false, false, false),
        ListedPress("Erase", "e", false, false, false),
        ListedPress("Pan left", "left", false, false, true),
    )

    @Test
    fun conflictsAreToldApart() {
        val bindings = DEFAULT_KEY_BINDINGS
        // the keys it already has: nothing to ask
        assertTrue(keyBindingConflicts(bindings, CustomKeyAction.PAN, KeyBinding("space"), listed).isEmpty())
        // another action's keys exactly
        assertEquals(
            listOf(KeyBindingConflict.Exact(CustomKeyAction.QUICK_MENU)),
            keyBindingConflicts(bindings, CustomKeyAction.PAN, KeyBinding("q"), listed),
        )
        // a core press, and the one Shift besides it takes too
        assertEquals(
            listOf(KeyBindingConflict.Listed("Undo"), KeyBindingConflict.Listed("Redo")),
            keyBindingConflicts(bindings, CustomKeyAction.PAN, KeyBinding("z", command = true), listed),
        )
        assertEquals(
            listOf(KeyBindingConflict.Listed("Paint")),
            keyBindingConflicts(bindings, CustomKeyAction.QUICK_MENU, KeyBinding("b"), listed),
        )
        // Alt with a letter the core has alone takes that letter's Alt press too, and □ with it
        assertEquals(
            listOf(KeyBindingConflict.Together(CustomKeyAction.MODIFY), KeyBindingConflict.Listed("Paint")),
            keyBindingConflicts(bindings, CustomKeyAction.PAN, KeyBinding("b", alt = true), listed),
        )
        // a plugin's press
        assertEquals(
            listOf(KeyBindingConflict.Together(CustomKeyAction.MODIFY), KeyBindingConflict.Listed("Pan left")),
            keyBindingConflicts(bindings, CustomKeyAction.PAN, KeyBinding("left", alt = true), listed),
        )
        // Shift+Space can match the pan key's press too, asking for more
        assertEquals(
            listOf(KeyBindingConflict.Overlap(CustomKeyAction.PAN)),
            keyBindingConflicts(bindings, CustomKeyAction.ZOOM, KeyBinding("space", shift = true), listed),
        )
        // a modifier by itself that a combo holds: both trigger together
        assertEquals(
            listOf(KeyBindingConflict.Together(CustomKeyAction.ZOOM)),
            keyBindingConflicts(bindings, CustomKeyAction.MODIFY, KeyBinding("ctrl"), listed),
        )
        assertEquals(
            listOf(KeyBindingConflict.Together(CustomKeyAction.ROTATE)),
            keyBindingConflicts(bindings, CustomKeyAction.MODIFY, KeyBinding("shift"), listed),
        )
        // a free key: nothing
        assertTrue(keyBindingConflicts(bindings, CustomKeyAction.PAN, KeyBinding("h"), listed).isEmpty())
        assertTrue(keyBindingConflicts(bindings, CustomKeyAction.MODIFY, KeyBinding("meta"), listed)
            .contains(KeyBindingConflict.Together(CustomKeyAction.ZOOM)))
    }
}
