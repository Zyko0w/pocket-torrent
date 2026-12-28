package app.pocket.torrent

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.KSerializer
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.serializer

/** Erreur du moteur, avec un message déjà rédigé pour l'utilisateur. */
class TorrentException(message: String) : Exception(message)

@Serializable data class Torrent(
    val hash: String, val name: String, val state: String, val error: String? = null, val done: Long, val size: Long, val sent: Long,
    val finished: Boolean, val sequential: Boolean, val down: Long, val up: Long, val peers: Int, val files: Int,
) {
    val part get() = if (size > 0) (done.toFloat() / size).coerceIn(0f, 1f) else if (finished) 1f else 0f
    val paused get() = state == "paused"
    /** Occupe le réseau ou le disque, ou le ferait dès le retour du réseau. */
    val busy get() = state == "checking" || state == "live"
}
@Serializable data class Item(val index: Int, val path: String, val size: Long, val done: Long, val wanted: Boolean, val danger: String? = null)
@Serializable data class Preview(val hash: String, val name: String, val size: Long, val files: List<Item>)
@Serializable data class Peer(val address: String, val client: String? = null, val received: Long)
@Serializable data class Details(val path: String, val magnet: String, val private: Boolean, val files: List<Item>, val peers: List<Peer>)
@Serializable data class Options(val online: Boolean, val encryptedOnly: Boolean, val down: Int, val up: Int)

/** Le moteur Rust. */
object Core {
    init { System.loadLibrary("pockettorrent") }

    @JvmStatic external fun start(data: String, downloads: String, options: String): ByteArray

    @JvmStatic external fun call(cmd: String, args: ByteArray, blob: ByteArray): ByteArray
}

val json = Json { ignoreUnknownKeys = true; encodeDefaults = true }

fun unpack(reply: ByteArray): String {
    val body = reply.decodeToString(1)
    if (reply[0].toInt() == 2) throw TorrentException(body)
    return body
}

/** Appels typés. Chaque appel bloque un fil d'arrière-plan, jamais l'interface. */
object Api {
    private val empty = ByteArray(0)

    suspend fun run(cmd: String, blob: ByteArray = empty, args: JsonObjectBuilder.() -> Unit = {}): String =
        withContext(Dispatchers.IO) { unpack(Core.call(cmd, buildJsonObject(args).toString().encodeToByteArray(), blob)) }

    suspend fun <T> get(type: KSerializer<T>, cmd: String, blob: ByteArray = empty, args: JsonObjectBuilder.() -> Unit = {}): T {
        val text = run(cmd, blob, args)
        return withContext(Dispatchers.Default) { json.decodeFromString(type, text) }
    }

    suspend inline fun <reified T> ask(cmd: String, blob: ByteArray = ByteArray(0), noinline args: JsonObjectBuilder.() -> Unit = {}): T = get(serializer<T>(), cmd, blob, args)
}

inline fun <reified T> JsonObjectBuilder.arg(name: String, value: T) { put(name, json.encodeToJsonElement(serializer<T>(), value)) }
