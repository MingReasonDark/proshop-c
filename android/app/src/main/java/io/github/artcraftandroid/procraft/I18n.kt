package io.github.artcraftandroid.procraft

import android.app.Application
import android.content.Context
import android.content.res.Configuration
import android.os.Build
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.app.LocaleManagerCompat
import io.github.artcraftandroid.procraft.core.configureAppLanguage
import kotlin.properties.ReadOnlyProperty
import kotlin.reflect.KProperty

class ProCraftApplication : Application() {
    override fun onCreate() {
        super.onCreate()
        updateLanguage(this, resources.configuration)
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        updateLanguage(this, newConfig)
    }
}

private var preferred = emptyList<String>()
private var messages by mutableStateOf(emptyMap<String, String>())

/** The language the interface is speaking now (a tag from [APP_LANGUAGES]), for its font. */
internal var currentLanguageTag by mutableStateOf("en")
    private set

/** The languages the app speaks, by tag, as the core's catalogs have them (English first). */
internal val APP_LANGUAGES = listOf(
    "en", "zh-Hant", "zh-Hans", "ar", "bn", "de", "es", "fil", "fr", "hi", "id", "it", "ja",
    "ko", "mr", "ms", "pa-Guru", "pl", "pt-BR", "ru", "sw", "ta", "te", "th", "tr", "uk",
    "ur", "vi",
)

private const val LANGUAGE_PREFS = "procraft-language"
private const val LANGUAGE_CHOICE = "choice"

/** The language kept by the app's own Language page (a tag), or null following the system. */
private fun localLanguageChoice(context: Context): String? =
    context.getSharedPreferences(LANGUAGE_PREFS, Context.MODE_PRIVATE).getString(LANGUAGE_CHOICE, null)

/**
 * The language picked for the app (a tag), or null following the system: Android's/AppCompat's
 * pick (the settings page's, or Android's own per-app language) first, then the one kept by
 * the app's own Language page, which older builds kept alone.
 */
internal fun appLanguageChoice(context: Context): String? =
    pickedLanguage(context).firstOrNull() ?: localLanguageChoice(context)

/** A language's name in itself, for the language list. */
internal fun languageName(tag: String): String = when (tag) {
    "en" -> "English"
    "zh-Hant" -> "繁體中文"
    "zh-Hans" -> "简体中文"
    else -> java.util.Locale.forLanguageTag(tag).let { it.getDisplayName(it) }
        .replaceFirstChar { it.titlecase(java.util.Locale.ROOT) }
}

/** While [setAppLanguage] hands its pick to [AppLanguage], so [languagePicked] keeps the kept choice. */
private var syncingLocalLanguage = false

/**
 * Picks the app's language ([tag], or null for the system's) from the app's own Language page,
 * kept for the next start too: here (the fallback where AppCompat's keeping needs its own
 * activity, before Android 13) and, through [AppLanguage], as Android's/AppCompat's own
 * per-app language, so the settings page and Android's setting say the same.
 */
internal fun setAppLanguage(context: Context, tag: String?) {
    context.getSharedPreferences(LANGUAGE_PREFS, Context.MODE_PRIVATE).edit()
        .apply { if (tag == null) remove(LANGUAGE_CHOICE) else putString(LANGUAGE_CHOICE, tag) }
        .apply()
    syncingLocalLanguage = true
    try {
        AppLanguage.pick(context, tag)
    } finally {
        syncingLocalLanguage = false
    }
}

private fun applyLanguage(tags: List<String>) {
    if (tags == preferred) return
    messages = languageCatalog(tags)
    preferred = tags
    currentLanguageTag = tags.firstNotNullOfOrNull { tag ->
        APP_LANGUAGES.firstOrNull { it.equals(tag, ignoreCase = true) }
            // Chinese by its script or region, before the general match below would
            // take zh-Hant (the first Chinese listed) for every zh-* tag
            ?: if (tag.startsWith("zh-", ignoreCase = true)) {
                val subtags = tag.split('-').drop(1).map { it.uppercase(java.util.Locale.ROOT) }
                when {
                    subtags.any { it in setOf("HANS", "CN", "SG", "MY") } -> "zh-Hans"
                    subtags.any { it in setOf("HANT", "TW", "HK", "MO") } -> "zh-Hant"
                    else -> null
                }
            } else null
            ?: APP_LANGUAGES.firstOrNull { tag.startsWith(it.substringBefore('-') + "-", ignoreCase = true) && it.contains('-') }
            ?: APP_LANGUAGES.firstOrNull { it == tag.substringBefore('-') }
    } ?: "en"
}

/** The core's words for languages (its catalog), a stand-in's in the JVM's tests, which have no core. */
internal var languageCatalog: (List<String>) -> Map<String, String> = { configureAppLanguage(it) }

/**
 * The language picked in the app's settings (Language) before Android 13, as AppCompat keeps it
 * there: read once, then as it is picked. Null until read. From Android 13 the system keeps it and
 * puts it in the app's configuration itself.
 */
@Volatile private var pickedBefore13: List<String>? = null

/**
 * A message's argument slot, `{0}` and on. Both braces escaped: Android's regular expressions
 * refuse a `}` standing alone (the desktop's take it), and an app that made this at its start
 * stopped there on every phone and tablet.
 */
internal val TR_SLOT = Regex("\\{([0-9]+)\\}")

/** A locale list's language tags, none empty. */
private fun tagsOf(locales: androidx.core.os.LocaleListCompat): List<String> =
    locales.toLanguageTags().split(',').map { it.trim() }.filter { it.isNotEmpty() }

/** The language picked for the app (its tags; none: the system's), as Android or AppCompat keeps it. */
internal fun pickedLanguage(context: Context): List<String> =
    runCatching { tagsOf(LocaleManagerCompat.getApplicationLocales(context)) }.getOrDefault(emptyList())

/**
 * The languages the app's words follow: the one picked in its settings or Android's (Settings ›
 * Apps › ProCraft › Language), else the system's own. Not [configuration]'s, but for want of
 * those: before Android 13 AppCompat puts a language picked into the resources the settings page
 * shares with the app, and into the default locale, where it stays after System is picked.
 */
internal fun languageTags(context: Context, configuration: Configuration): List<String> {
    val picked = if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
        pickedBefore13 ?: pickedLanguage(context).also { pickedBefore13 = it }
    } else {
        pickedLanguage(context)
    }
    if (picked.isNotEmpty()) return picked
    // the app's own Language page's kept choice, where no pick above stands (an older
    // build kept it alone; picking System there or in the settings clears it)
    localLanguageChoice(context)?.let { return listOf(it) }
    // the personal edition starts in Traditional Chinese unless a language was
    // picked; the public edition follows the device's language (its language
    // picker still works either way)
    if (!runCatching { context.resources.getBoolean(R.bool.public_edition) }.getOrDefault(false)) {
        return listOf("zh-Hant")
    }
    val system = runCatching { tagsOf(LocaleManagerCompat.getSystemLocales(context)) }.getOrDefault(emptyList())
    if (system.isNotEmpty()) return system
    val locales = configuration.locales
    return List(locales.size()) { locales[it].toLanguageTag() }
}

internal fun updateLanguage(context: Context, configuration: Configuration) {
    applyLanguage(languageTags(context, configuration))
}

/**
 * The language [tags] picked in the app's settings (none: System): the words follow at once.
 * Before Android 13 kept here for this run (AppCompat keeps it for the next), from 13 read back
 * from the system, which has it already.
 */
internal fun languagePicked(context: Context, tags: List<String>) {
    // a pick in the settings (not [setAppLanguage]'s own, which keeps its kept choice)
    // supersedes the choice the app's own Language page kept, System included
    if (!syncingLocalLanguage) {
        context.getSharedPreferences(LANGUAGE_PREFS, Context.MODE_PRIVATE).edit().remove(LANGUAGE_CHOICE).apply()
    }
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) pickedBefore13 = tags
    updateLanguage(context, context.applicationContext.resources.configuration)
}

/** The languages the words are in now. */
internal fun languageShown(): List<String> = preferred

/**
 * The language an activity's interface was made in. Back in sight with the words in another (one
 * picked in the settings meanwhile, before Android 13, where the system doesn't make the activity
 * again for it), the activity is made again in that one: its model, and the artwork open, stay.
 */
internal class LanguageFollower(private val activity: android.app.Activity) {
    /** The languages the interface was made in. */
    var madeIn = emptyList<String>()
        private set

    /** As the interface is made (onCreate): in the language picked for the app, else the system's. */
    fun made() {
        updateLanguage(activity, activity.resources.configuration)
        madeIn = languageShown()
    }

    /** Back in sight (onRestart): made again if the language changed meanwhile; whether it is. */
    fun backInSight(): Boolean = (languageShown() != madeIn).also { if (it) activity.recreate() }
}

/** Forgets the language as a new run starts without it: the tests' runs. */
internal fun forgetLanguage() {
    pickedBefore13 = null
    preferred = emptyList()
    messages = emptyMap()
    currentLanguageTag = "en"
}

internal fun tr(source: String): String = messages[source] ?: source

internal fun message(source: String): String = source

internal fun <T> localized(table: () -> T): ReadOnlyProperty<Any?, T> = object : ReadOnlyProperty<Any?, T> {
    private var cached: Pair<Map<String, String>, T>? = null

    override fun getValue(thisRef: Any?, property: KProperty<*>): T {
        val language = messages
        val previous = cached
        if (previous != null && previous.first === language) return previous.second
        return table().also { cached = language to it }
    }
}

internal fun tr(source: String, vararg args: Any?): String =
    TR_SLOT.replace(tr(source)) { match ->
        val index = match.groupValues[1].toIntOrNull()
        if (index != null && index < args.size) args[index].toString() else match.value
    }

/**
 * The version as the interface shows it: the public edition's version
 * (0.0.9.2026.12.21-beta — the official head, then the date), in both
 * editions — a personal build's extra number that day
 * (0.0.9.2026.12.21.1-beta) is not shown.
 */
internal fun shownVersion(version: String?): String {
    val v = version ?: return "?"
    return Regex("""^(\d+\.\d+\.\d+\.\d{4}\.\d{2}\.\d{2})\.\d+(-.*)?$""")
        .replace(v) { it.groupValues[1] + it.groupValues[2] }
}
