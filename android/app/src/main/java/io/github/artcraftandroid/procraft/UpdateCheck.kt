package io.github.artcraftandroid.procraft

import android.app.Activity
import android.app.AlertDialog
import android.content.Intent
import android.net.Uri
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

/**
 * Checking GitHub for a newer release, once a day at most, in the background: the
 * public edition is not updated often (problems are gathered and fixed together),
 * so this only speaks up when a release newer than the installed one stands on
 * GitHub, and offers its page. Quiet on any failure (no network, no release yet).
 *
 * TODO(owner): set [REPO] to the public repository once it is created.
 */
internal object UpdateCheck {
    private const val REPO = "qun/proshop-c"
    private const val PREFS = "proshop-update-check"
    private const val LAST = "last"
    private const val DAY_MS = 24L * 60 * 60 * 1000

    fun maybeCheck(activity: Activity) {
        val prefs = activity.getSharedPreferences(PREFS, Activity.MODE_PRIVATE)
        val now = System.currentTimeMillis()
        if (now - prefs.getLong(LAST, 0L) < DAY_MS) return
        prefs.edit().putLong(LAST, now).apply()
        val installed = runCatching {
            activity.packageManager.getPackageInfo(activity.packageName, 0).versionName
        }.getOrNull() ?: return
        Thread({
            val latest = runCatching {
                val conn = URL("https://api.github.com/repos/$REPO/releases/latest")
                    .openConnection() as HttpURLConnection
                conn.connectTimeout = 8000
                conn.readTimeout = 8000
                conn.setRequestProperty("Accept", "application/vnd.github+json")
                conn.inputStream.bufferedReader().use { JSONObject(it.readText()) }
            }.getOrNull() ?: return@Thread
            val tag = latest.optString("tag_name").removePrefix("v")
            val page = latest.optString("html_url")
            if (tag.isEmpty() || page.isEmpty() || !newer(tag, installed)) return@Thread
            activity.runOnUiThread {
                if (activity.isFinishing || activity.isDestroyed) return@runOnUiThread
                AlertDialog.Builder(activity)
                    .setTitle("ProShop C $tag")
                    .setMessage(
                        "有新版本可以下載。\nA new version is available to download."
                    )
                    .setPositiveButton("下載 Download") { _, _ ->
                        runCatching {
                            activity.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(page)))
                        }
                    }
                    .setNegativeButton("稍後 Later", null)
                    .show()
            }
        }, "update check").start()
    }

    /**
     * Whether release [tag] is newer than the installed [version], number by number.
     * The numbering is the official head, then the date (0.0.9.2026.12.21-beta), a
     * personal build adding that day's number (0.0.9.2026.12.21.1-beta): comparing
     * every number in turn orders the head first, then the day, then that number,
     * so a public release never prompts a personal build of the same day, and the
     * next day's release prompts both.
     */
    internal fun newer(tag: String, version: String): Boolean {
        fun parts(v: String) = v.substringBefore('-').split('.').map { it.toIntOrNull() ?: 0 }
        val a = parts(tag)
        val b = parts(version)
        for (i in 0 until maxOf(a.size, b.size)) {
            val x = a.getOrElse(i) { 0 }
            val y = b.getOrElse(i) { 0 }
            if (x != y) return x > y
        }
        // same numbers: a plain release is newer than a beta of it
        return !tag.contains('-') && version.contains('-')
    }
}
