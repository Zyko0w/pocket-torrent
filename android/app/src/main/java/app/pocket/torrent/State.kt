package app.pocket.torrent

import android.app.Application
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Environment
import android.os.StatFs
import android.os.SystemClock
import android.provider.OpenableColumns
import android.webkit.MimeTypeMap
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.FileProvider
import java.io.File
import kotlin.coroutines.cancellation.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull

class App : Application() {
    val state by lazy { State(this) }
}

data class Settings(
    /** Pas de données mobiles. */
    val wifiOnly: Boolean = true,
    val vpnOnly: Boolean = false,
    val encryptedOnly: Boolean = false,
    /** Continue d'envoyer après la fin, jusqu'à avoir rendu autant que reçu. */
    val seed: Boolean = false,
    /** En Kio/s ; 0 : sans limite. */
    val down: Int = 0,
    val up: Int = 0,
)

/** Ajout en cours : un lien ou un fichier, puis ce qu'il contient. */
data class Adding(val link: String, val file: ByteArray? = null, val name: String = "", val seen: Int = 0, val preview: Preview? = null, val error: String? = null)

class State(private val context: Context) {
    private val scope: CoroutineScope = MainScope()
    private val prefs = context.getSharedPreferences("reglages", Context.MODE_PRIVATE)
    val folder: File = File(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS), "Pocket Torrent")

    var torrents by mutableStateOf<List<Torrent>?>(null); private set
    var details by mutableStateOf<Details?>(null); private set
    var opened by mutableStateOf<String?>(null); private set
    var adding by mutableStateOf<Adding?>(null); private set
    var notice by mutableStateOf<String?>(null)
    var fatal by mutableStateOf<String?>(null); private set
    var settings by mutableStateOf(load()); private set
    var link by mutableStateOf<Link?>(null); private set
    /** L'interface est à l'écran : rafraîchie chaque seconde, sinon bien plus rarement. */
    var visible = false
        set(v) { field = v; if (!v) hidden = SystemClock.elapsedRealtime(); wake() }
    private var hidden = -GRACE

    /** Torrents finis que l'utilisateur a choisi de continuer à partager. */
    private val shared = prefs.getStringSet("partages", emptySet()).orEmpty().toMutableSet()
    private val watch = Watch(context) { l -> scope.launch { if (l != link) { link = l; wake() } } }
    private val bell = Channel<Unit>(Channel.CONFLATED)
    private var ready = false
    private var search: Job? = null
    private var applied: Pair<Options, Link?>? = null

    val allowed get() = link?.allowed(settings.wifiOnly, settings.vpnOnly) == true
    val busy get() = torrents.orEmpty().any { it.busy }
    val downloading get() = torrents.orEmpty().any { it.busy && !it.finished }

    init {
        link = watch.now()
        watch.begin()
        scope.launch { loop() }
    }

    /** Dernier octet échangé, en temps depuis l'allumage. Un nouveau torrent ou réseau repart de zéro. */
    private var moved = SystemClock.elapsedRealtime()
    /** Des données circulent, ou il est encore raisonnable d'en attendre : le processeur reste éveillé. */
    val active get() = allowed && busy && SystemClock.elapsedRealtime() - moved < PATIENCE

    fun wake() { bell.trySend(Unit) }

    /** Rien à faire et personne ne regarde : le moteur se tait, DHT comprise. */
    private fun options() = Options(allowed && (visible || busy || grace() > 0), settings.encryptedOnly, settings.down, settings.up)

    /** Un aller-retour dans une autre application ne coupe pas le moteur. */
    private fun grace() = hidden + GRACE - SystemClock.elapsedRealtime()

    private suspend fun loop() {
        try {
            withContext(Dispatchers.IO) {
                watch.bind(null)
                unpack(Core.start(File(context.noBackupFilesDir, "moteur").path, folder.path, json.encodeToString(Options.serializer(), Options(false, false, 0, 0))))
            }
            ready = true
        } catch (e: Throwable) { fatal = e.message ?: "Le moteur n'a pas démarré."; return }
        while (true) {
            try { tick() } catch (e: TorrentException) { notice = e.message }
            // En attente du réseau, ou rien à suivre : on dort jusqu'à un avis d'Android ou un geste.
            val pause = when { visible -> 1000L; active -> 5000L; busy && allowed -> 60_000L; grace() > 0 -> grace() + 50; else -> Long.MAX_VALUE }
            withTimeoutOrNull(pause) { bell.receive() }
        }
    }

    private suspend fun tick() {
        refresh()
        val o = options()
        val on = if (o.online) link else null
        if (applied != o to on) {
            val renew = applied?.first?.online == true && o.online && applied?.second?.network != on?.network
            withContext(Dispatchers.IO) { watch.bind(on?.network?.takeIf { settings.wifiOnly || settings.vpnOnly }) }
            Api.run("configure") { arg("options", o); arg("renew", renew) }
            applied = o to on
            moved = SystemClock.elapsedRealtime()
            refresh()
        }
        opened?.let { h -> if (visible) details = runCatching { Api.ask<Details>("details") { arg("hash", h) } }.getOrNull() }
        Downloads.sync(context, this)
        if (prefs.getBoolean("actif", false) != busy) prefs.edit().putBoolean("actif", busy).apply()
    }

    private suspend fun refresh() {
        val old = torrents.orEmpty().associateBy { it.hash }
        val new = Api.ask<List<Torrent>>("list").sortedWith(compareBy({ it.finished }, { it.name.lowercase() }))
        for (t in new) if (t.finished && t.state == "live") {
            if (old[t.hash]?.finished == false) Downloads.done(context, t)
            if (t.hash !in shared && !(settings.seed && t.sent < t.size)) Api.run("pause") { arg("hash", t.hash); arg("on", true) }
        }
        if (new.any { it.busy && (it.down + it.up > 0 || it.state == "checking") } || new.count { it.busy } > old.values.count { it.busy }) moved = SystemClock.elapsedRealtime()
        if (new != torrents) torrents = new
    }

    /** Lance une action, puis relit la liste ; l'erreur s'affiche en bas. */
    private fun act(f: suspend () -> Unit) = scope.launch {
        try { f() } catch (e: CancellationException) { throw e } catch (e: Exception) { notice = e.message ?: "Action impossible." }
        wake()
    }

    fun change(s: Settings) {
        settings = s
        prefs.edit().putBoolean("wifi", s.wifiOnly).putBoolean("vpn", s.vpnOnly).putBoolean("chiffre", s.encryptedOnly)
            .putBoolean("partage", s.seed).putInt("reception", s.down).putInt("envoi", s.up).apply()
        wake()
    }

    private fun load() = Settings(
        prefs.getBoolean("wifi", true), prefs.getBoolean("vpn", false), prefs.getBoolean("chiffre", false),
        prefs.getBoolean("partage", false), prefs.getInt("reception", 0), prefs.getInt("envoi", 0),
    )

    // Ajout

    fun add(link: String = "") { search?.cancel(); adding = Adding(link) }

    fun close() { search?.cancel(); adding = null; wake() }

    fun look(link: String, file: ByteArray? = null, name: String = "") {
        search?.cancel()
        adding = Adding(link, file, name.ifEmpty { link })
        if (!allowed && file == null) { adding = adding?.copy(error = waiting()); return }
        search = scope.launch {
            while (!ready && fatal == null) delay(50)
            // Le moteur doit être en ligne avant la recherche.
            if (file == null) { wake(); withTimeoutOrNull(10_000) { while (applied?.first?.online != true) delay(50) } }
            val counter = launch { while (true) { delay(700); val n = Api.ask<Int>("seen"); adding = adding?.copy(seen = n) } }
            try {
                val p = Api.ask<Preview>("preview", file ?: ByteArray(0)) { arg("link", link) }
                adding = adding?.copy(preview = p)
            } catch (e: TorrentException) { adding = adding?.copy(error = e.message) } finally { counter.cancel() }
        }
    }

    /** Fichier confié par une autre application. Seulement `content:` : pas de chemin vers nos propres données. */
    fun look(uri: Uri) {
        if (uri.scheme != "content") { notice = "Ce fichier ne peut pas être ouvert."; return }
        scope.launch {
            try {
                val (name, bytes) = withContext(Dispatchers.IO) {
                    val name = context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { if (it.moveToFirst()) it.getString(0) else null }
                    name to context.contentResolver.openInputStream(uri)?.use { input -> readUpTo(input, MAX_FILE) }
                }
                if (bytes == null || bytes.isEmpty()) notice = "Ce fichier n'est pas un torrent." else look("", bytes, name.orEmpty())
            } catch (_: Exception) { notice = "Ce fichier ne peut pas être ouvert." }
        }
    }

    fun confirm(files: Set<Int>) {
        val a = adding ?: return
        val p = a.preview ?: return
        act {
            withContext(Dispatchers.IO) { folder.mkdirs() }
            Api.run("add") { arg("hash", p.hash); arg("only", files.takeIf { it.size < p.files.size }?.sorted()); arg("link", a.link) }
            opened = null
            adding = null
        }
    }

    // Torrents

    fun open(hash: String?) { opened = hash; details = null; wake() }
    fun pause(t: Torrent, on: Boolean) = act { if (on) keep(t.hash, false); Api.run("pause") { arg("hash", t.hash); arg("on", on) } }
    fun pauseAll(on: Boolean) = act { for (t in torrents.orEmpty()) if (!t.finished && t.paused != on) Api.run("pause") { arg("hash", t.hash); arg("on", on) } }
    fun share(t: Torrent, on: Boolean) = act { keep(t.hash, on); Api.run("pause") { arg("hash", t.hash); arg("on", !on) } }
    fun shares(t: Torrent) = t.hash in shared && !t.paused
    fun order(t: Torrent, on: Boolean) = act { Api.run("sequential") { arg("hash", t.hash); arg("on", on) } }
    fun choose(hash: String, files: Set<Int>) = act { Api.run("choose") { arg("hash", hash); arg("files", files.sorted()) } }
    fun recheck(hash: String) = act { Api.run("recheck") { arg("hash", hash) } }
    fun remove(hash: String, files: Boolean) = act { keep(hash, false); opened = null; Api.run("remove") { arg("hash", hash); arg("files", files) } }

    private fun keep(hash: String, on: Boolean) {
        if (if (on) shared.add(hash) else shared.remove(hash)) prefs.edit().putStringSet("partages", shared.toSet()).apply()
    }

    fun view(hash: String, item: Item) = act {
        val file = File(json.decodeFromString<String>(Api.run("file") { arg("hash", hash); arg("index", item.index) }))
        val type = MimeTypeMap.getSingleton().getMimeTypeFromExtension(file.extension.lowercase()) ?: "*/*"
        val uri = try { FileProvider.getUriForFile(context, "app.pocket.torrent.files", file) } catch (_: IllegalArgumentException) { throw TorrentException("Ce fichier est hors du dossier de Pocket Torrent.") }
        go(Intent(Intent.ACTION_VIEW).setDataAndType(uri, type).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION), "Aucune application ne sait ouvrir ce fichier.")
    }

    /** Ouvre l'application Fichiers au bon endroit. */
    fun browse(path: String) {
        val root = Environment.getExternalStorageDirectory().path
        val dir = File(path).let { if (it.isDirectory) it else it.parentFile ?: folder }
        val id = "primary:" + dir.path.removePrefix(root).trimStart('/')
        go(Intent(Intent.ACTION_VIEW).setDataAndType(Uri.parse("content://com.android.externalstorage.documents/document/" + Uri.encode(id)), "vnd.android.document/directory"), "Ouvrez l'application Fichiers, puis Téléchargements.")
    }

    fun send(magnet: String) = go(Intent.createChooser(Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, magnet), null), "Partage impossible.")
    fun page() = go(Intent(Intent.ACTION_VIEW, Uri.parse("https://github.com/Zyko0w/pocket-torrent")), "Aucun navigateur trouvé.")

    private fun go(intent: Intent, otherwise: String) {
        try { context.startActivity(intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) } catch (_: ActivityNotFoundException) { notice = otherwise }
    }

    fun room(): Long = try { StatFs(Environment.getExternalStorageDirectory().path).availableBytes } catch (_: IllegalArgumentException) { Long.MAX_VALUE }

    fun waiting() = when {
        link == null -> "Pas de connexion."
        settings.vpnOnly && link?.vpn != true -> "En attente du VPN."
        else -> "En attente du Wi-Fi."
    }

    companion object {
        private const val MAX_FILE = 20 shl 20
        private const val GRACE = 30_000L
        private const val PATIENCE = 5 * 60_000L

        fun readUpTo(input: java.io.InputStream, max: Int): ByteArray {
            val out = java.io.ByteArrayOutputStream()
            val buffer = ByteArray(1 shl 16)
            while (true) {
                val n = input.read(buffer)
                if (n < 0) return out.toByteArray()
                if (out.size() + n > max) throw TorrentException("Fichier trop gros.")
                out.write(buffer, 0, n)
            }
        }
    }
}
