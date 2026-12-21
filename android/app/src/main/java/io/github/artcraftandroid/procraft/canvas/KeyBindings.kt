package io.github.artcraftandroid.procraft.canvas

import io.github.artcraftandroid.procraft.tr

/**
 * The canvas keys a person can bind anew in Prefs (Keyboard shortcuts): the three hold-and-drag
 * view moves, the QuickMenu, back to the gallery, and the modify key □ held. Every other
 * shortcut stays as the core and the plugins have it; a binding here that takes one of their
 * presses wins over it on the canvas (the conflict is asked about first).
 */
internal enum class CustomKeyAction(val prefKey: String) {
    PAN("key_binding_pan"),
    ZOOM("key_binding_zoom"),
    ROTATE("key_binding_rotate"),
    QUICK_MENU("key_binding_quick_menu"),
    GALLERY("key_binding_gallery"),
    MODIFY("key_binding_modify"),
    ;

    /** Whether it is held (a drag, or □) rather than tapped. */
    val held: Boolean get() = this == PAN || this == ZOOM || this == ROTATE || this == MODIFY
}

/** A modifier key by itself, as a binding of its own (the modify key's Alt, as it comes). */
internal enum class ModifierKind(val keyName: String) {
    CTRL("ctrl"),
    META("meta"),
    ALT("alt"),
    SHIFT("shift"),
}

/**
 * One binding: a key by the name the shared shortcuts give it ("space", "r", "escape", "[",
 * "f5") with the command key (Ctrl or Meta, as the core has it), Shift and Alt held with it;
 * or a modifier by itself, its name alone ("alt", "ctrl", "shift", "meta") and no modifiers.
 */
internal data class KeyBinding(
    val key: String,
    val command: Boolean = false,
    val shift: Boolean = false,
    val alt: Boolean = false,
) {
    /** The modifier it is, if it is one by itself. */
    val singleModifier: ModifierKind?
        get() = if (!command && !shift && !alt) ModifierKind.entries.firstOrNull { it.keyName == key } else null

    val isSingleModifier: Boolean get() = singleModifier != null

    /** How many modifiers it asks for: of two bindings a press matches, the one asking more wins. */
    val specificity: Int get() = (if (command) 1 else 0) + (if (shift) 1 else 0) + (if (alt) 1 else 0)

    /**
     * Whether a press of [key] with these modifiers is this binding: the command key must be as
     * the binding has it (Ctrl+Z is never Z's binding, so Undo is not taken by a plain Z), while
     * Shift and Alt may be held besides (Shift with R snaps its turn, Alt is □ held while Space
     * pans). A modifier by itself matches no press of another key.
     */
    fun matches(key: String, command: Boolean, shift: Boolean, alt: Boolean): Boolean =
        !isSingleModifier && this.key == key && this.command == command &&
            (!this.shift || shift) && (!this.alt || alt)

    /** Whether Shift is part of it (so Shift held is not the turn's snap or back-step besides). */
    val includesShift: Boolean get() = shift || singleModifier == ModifierKind.SHIFT

    /** As kept in the preferences: "command+alt+shift+space", "alt", as plugins write a press. */
    fun encode(): String {
        if (isSingleModifier) return key
        val mods = listOf(command to "command", alt to "alt", shift to "shift")
        return mods.filter { it.first }.joinToString("") { "${it.second}+" } + key
    }

    companion object {
        /** A binding as [encode] kept it; null for none kept (an action left with no key) or unreadable. */
        fun decode(text: String?): KeyBinding? {
            if (text.isNullOrEmpty()) return null
            val parts = text.split('+')
            val key = parts.last()
            if (key.isEmpty() || key.any { it.isWhitespace() || it.isUpperCase() }) return null
            var command = false
            var shift = false
            var alt = false
            for (mod in parts.dropLast(1)) {
                when (mod) {
                    "command" -> if (command) return null else command = true
                    "shift" -> if (shift) return null else shift = true
                    "alt" -> if (alt) return null else alt = true
                    else -> return null
                }
            }
            val binding = KeyBinding(key, command, shift, alt)
            // a modifier's name with modifiers of its own is no press a keyboard sends
            if (ModifierKind.entries.any { it.keyName == key } && !binding.isSingleModifier) return null
            return binding
        }
    }
}

/** The bindings as they come: Space pans, Ctrl+Space zooms, R turns, Q, Esc, Alt is □. */
internal val DEFAULT_KEY_BINDINGS: Map<CustomKeyAction, KeyBinding?> = mapOf(
    CustomKeyAction.PAN to KeyBinding("space"),
    CustomKeyAction.ZOOM to KeyBinding("space", command = true),
    CustomKeyAction.ROTATE to KeyBinding("r"),
    CustomKeyAction.QUICK_MENU to KeyBinding("q"),
    CustomKeyAction.GALLERY to KeyBinding("escape"),
    CustomKeyAction.MODIFY to KeyBinding("alt"),
)

/** What [action] is called where its key is set, and in the shortcuts' list. */
internal fun customKeyActionLabel(action: CustomKeyAction): String = when (action) {
    CustomKeyAction.PAN -> tr("Pan (hold and drag)")
    CustomKeyAction.ZOOM -> tr("Zoom (hold and drag)")
    CustomKeyAction.ROTATE -> tr("Rotate (hold and drag, tap for a step)")
    CustomKeyAction.QUICK_MENU -> tr("QuickMenu")
    CustomKeyAction.GALLERY -> tr("Back to the gallery")
    CustomKeyAction.MODIFY -> tr("Modify key □ (hold)")
}

/** A key's name as it is shown: "Space", "Esc", "R", "[", "F5", "←". */
internal fun keyBindingKeyLabel(key: String): String = when (key) {
    "space" -> tr("Space")
    "escape" -> tr("Esc")
    "delete" -> tr("Delete")
    "backspace" -> tr("Backspace")
    "enter" -> tr("Enter")
    "tab" -> tr("Tab")
    "insert" -> tr("Insert")
    "home" -> tr("Home")
    "end" -> tr("End")
    "pageup" -> tr("Page Up")
    "pagedown" -> tr("Page Down")
    "left" -> "←"
    "right" -> "→"
    "up" -> "↑"
    "down" -> "↓"
    "plus" -> "+"
    "ctrl" -> tr("Ctrl")
    "meta" -> tr("Meta")
    "alt" -> tr("Alt")
    "shift" -> tr("Shift")
    else -> key.uppercase()
}

/** A binding as it is shown: "Ctrl+Space", "Alt", "Shift+R"; none kept is "Not set". */
internal fun keyBindingLabel(binding: KeyBinding?): String {
    if (binding == null) return tr("Not set")
    if (binding.isSingleModifier) return keyBindingKeyLabel(binding.key)
    val parts = mutableListOf<String>()
    if (binding.command) parts += tr("Ctrl")
    if (binding.alt) parts += tr("Alt")
    if (binding.shift) parts += tr("Shift")
    parts += keyBindingKeyLabel(binding.key)
    return parts.joinToString("+")
}

/**
 * Which of [bindings] a press is: the one it matches asking for the most modifiers (Shift+Q is
 * the QuickMenu's if that is bound so, not a plain Q pan's), ties in the actions' order above.
 * A modifier by itself is matched by its own key going down, never here.
 */
internal fun customKeyActionFor(
    bindings: Map<CustomKeyAction, KeyBinding?>,
    key: String,
    command: Boolean,
    shift: Boolean,
    alt: Boolean,
): CustomKeyAction? =
    CustomKeyAction.entries
        .filter { bindings[it]?.matches(key, command, shift, alt) == true }
        .maxByOrNull { bindings[it]?.specificity ?: -1 }

/** A press of the core's or a plugin's list, for telling whether a binding takes it. */
internal data class ListedPress(val does: String, val key: String, val command: Boolean, val shift: Boolean, val alt: Boolean)

/** Why a binding being set is asked about first, and what overriding it does. */
internal sealed interface KeyBindingConflict {
    /** The same keys as another of these actions: overriding leaves that one with no key. */
    data class Exact(val other: CustomKeyAction) : KeyBindingConflict

    /** Keys a press can match both of: the one asking for more modifiers does that press. */
    data class Overlap(val other: CustomKeyAction) : KeyBindingConflict

    /** A modifier by itself and keys holding it (or Shift and the turn): both trigger together. */
    data class Together(val other: CustomKeyAction) : KeyBindingConflict

    /** A press the core or a plugin has ([does], its words): overriding, it no longer does that. */
    data class Listed(val does: String) : KeyBindingConflict
}

/** Whether [binding] holds [modifier] as part of its keys (the command key is Ctrl or Meta). */
private fun KeyBinding.holds(modifier: ModifierKind): Boolean = when (modifier) {
    ModifierKind.CTRL, ModifierKind.META -> command
    ModifierKind.ALT -> alt
    ModifierKind.SHIFT -> shift
}

/**
 * What setting [action] to [binding] runs into, given the [bindings] now and the core's and
 * plugins' presses [listed] (the QuickMenu's, the gallery's and □'s own rows left out by the
 * caller: these bindings govern those). Setting an action to the keys it already has runs into
 * nothing. A listed press is taken if a press of it matches the binding (Ctrl+Z bound takes
 * Ctrl+Shift+Z's Redo too, Shift being held besides), or, Alt held besides a plain key being
 * that key's shortcut in the core, if the binding is Alt with a letter the core has alone.
 */
internal fun keyBindingConflicts(
    bindings: Map<CustomKeyAction, KeyBinding?>,
    action: CustomKeyAction,
    binding: KeyBinding,
    listed: List<ListedPress>,
): List<KeyBindingConflict> {
    if (bindings[action] == binding) return emptyList()
    val conflicts = mutableListOf<KeyBindingConflict>()
    for (other in CustomKeyAction.entries) {
        if (other == action) continue
        val theirs = bindings[other] ?: continue
        when {
            theirs == binding -> conflicts += KeyBindingConflict.Exact(other)
            binding.isSingleModifier && !theirs.isSingleModifier && theirs.holds(binding.singleModifier!!) ->
                conflicts += KeyBindingConflict.Together(other)
            theirs.isSingleModifier && !binding.isSingleModifier && binding.holds(theirs.singleModifier!!) ->
                conflicts += KeyBindingConflict.Together(other)
            // Shift by itself is □ while R turns in its 15° steps, and the other way round
            binding.singleModifier == ModifierKind.SHIFT && other == CustomKeyAction.ROTATE ->
                conflicts += KeyBindingConflict.Together(other)
            theirs.singleModifier == ModifierKind.SHIFT && action == CustomKeyAction.ROTATE ->
                conflicts += KeyBindingConflict.Together(other)
            !binding.isSingleModifier && !theirs.isSingleModifier &&
                binding.key == theirs.key && binding.command == theirs.command ->
                conflicts += KeyBindingConflict.Overlap(other)
        }
    }
    if (!binding.isSingleModifier) {
        val taken = listed.filter { press ->
            binding.matches(press.key, press.command, press.shift, press.alt) ||
                (!binding.command && binding.alt && !press.command && !press.alt &&
                    press.key == binding.key && press.key.length == 1 && press.key[0].isLetter())
        }
        for (does in taken.map { it.does }.distinct()) conflicts += KeyBindingConflict.Listed(does)
    }
    return conflicts
}
