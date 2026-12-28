package app.pocket.torrent

import java.util.Locale

private val units = listOf("o", "Ko", "Mo", "Go", "To")

/** 1 234 567 → « 1,2 Mo ». */
fun size(n: Long): String {
    var v = n.coerceAtLeast(0).toDouble()
    var i = 0
    while (v >= 999.5 && i < units.lastIndex) { v /= 1000; i++ }
    return (if (i == 0 || v >= 99.95) "%.0f" else "%.1f").format(Locale.FRANCE, v) + " " + units[i]
}

fun speed(n: Long) = size(n) + "/s"

/** Durée restante, arrondie : une seconde de plus ou de moins ne change pas l'affichage. */
fun left(t: Torrent): String? {
    if (t.down < 1024 || t.finished || t.state != "live") return null
    val s = (t.size - t.done) / t.down
    return when {
        s < 60 -> "< 1 min"
        s < 3600 -> "${s / 60} min"
        s < 86_400 -> "${s / 3600} h ${"%02d".format(s % 3600 / 60)}"
        s < 30 * 86_400L -> "${s / 86_400} j"
        else -> null
    }
}

fun percent(t: Torrent) = if (t.finished) 100 else (t.part * 100).toInt().coerceAtMost(99)

/** Premier lien utilisable d'un texte partagé : magnet, puis https vers un .torrent. */
fun linkIn(text: String): String? {
    val words = text.take(100_000).split(Regex("[\\s\"<>]+"))
    return words.firstOrNull { it.startsWith("magnet:", ignoreCase = true) }
        ?: words.firstOrNull { it.startsWith("https://", ignoreCase = true) && it.substringBefore('?').endsWith(".torrent", ignoreCase = true) }
        ?: words.firstOrNull { it.startsWith("https://", ignoreCase = true) }
}

/** Le réseau convient-il aux réglages ? */
fun allows(free: Boolean, vpn: Boolean, wifiOnly: Boolean, vpnOnly: Boolean) = (free || !wifiOnly) && (vpn || !vpnOnly)

fun plural(n: Int, one: String, many: String = one + "s") = "$n ${if (n > 1) many else one}"
