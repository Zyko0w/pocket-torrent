package app.pocket.torrent

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Test

class TextTest {
    private fun torrent(done: Long, size: Long, down: Long = 0, state: String = "live", finished: Boolean = false) =
        Torrent("h", "n", state, null, done, size, 0, finished, false, down, 0, 0, 1)

    @Test fun sizesReadNaturally() {
        for ((n, text) in listOf(0L to "0 o", 999L to "999 o", 1000L to "1,0 Ko", 1_234_567L to "1,2 Mo", 999_999L to "1,0 Mo", 150_000_000L to "150 Mo", 2_600_000_000L to "2,6 Go", -5L to "0 o", Long.MAX_VALUE to "9223372 To"))
            assertEquals(text, size(n))
    }

    @Test fun progressNeverLies() {
        assertEquals(99, percent(torrent(999_999, 1_000_000)))
        assertEquals(100, percent(torrent(5, 5, finished = true)))
        assertEquals(0, percent(torrent(0, 0)))
        assertEquals("16 min", left(torrent(0, 1_000_000_000, 1_000_000)))
        assertEquals("2 h 46", left(torrent(0, 10_000_000_000, 1_000_000)))
        assertNull(left(torrent(0, 1_000_000, 10)))
        assertNull(left(torrent(0, 1_000_000, 50_000, "paused")))
    }

    @Test fun linksAreFoundInSharedText() {
        assertEquals("magnet:?xt=urn:btih:abc&dn=x", linkIn("Regarde https://site.fr/page magnet:?xt=urn:btih:abc&dn=x !"))
        assertEquals("https://site.fr/a.torrent?k=1", linkIn("voir https://site.fr/page\nhttps://site.fr/a.torrent?k=1"))
        for (bad in listOf("", "bonjour", "http://site.fr/a.torrent", "file:///sdcard/a.torrent", "javascript:alert(1)")) assertNull(bad, linkIn(bad))
        assertNull(linkIn("x".repeat(5_000_000)))
    }

    @Test fun repliesAreUnpacked() {
        assertEquals("[]", unpack(byteArrayOf(0) + "[]".encodeToByteArray()))
        assertEquals("Plus de place.", assertThrows(TorrentException::class.java) { unpack(byteArrayOf(2) + "Plus de place.".encodeToByteArray()) }.message)
    }

    @Test fun hugeFilesAreStopped() {
        assertThrows(TorrentException::class.java) { State.readUpTo(object : java.io.InputStream() { override fun read() = 0; override fun read(b: ByteArray, o: Int, n: Int) = n }, 1 shl 20) }
        assertEquals(5, State.readUpTo(ByteArray(5).inputStream(), 5).size)
    }

    @Test fun networkRulesHold() {
        assertEquals(false, allows(free = false, vpn = true, wifiOnly = true, vpnOnly = false))
        assertEquals(false, allows(free = true, vpn = false, wifiOnly = false, vpnOnly = true))
        assertEquals(true, allows(free = true, vpn = true, wifiOnly = true, vpnOnly = true))
    }
}
