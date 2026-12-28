package app.pocket.torrent

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay

class MainActivity : ComponentActivity() {
    private val state get() = (application as App).state

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        if (savedInstanceState == null) handle(intent)
        setContent { PocketTheme("system") { Root(state) } }
    }

    override fun onNewIntent(intent: Intent) { super.onNewIntent(intent); setIntent(intent); handle(intent) }
    override fun onStart() { super.onStart(); state.visible = true }
    override fun onStop() { state.visible = false; super.onStop() }

    /** Lien ou fichier venu d'une autre application : montré, jamais ajouté sans accord. */
    private fun handle(intent: Intent?) {
        if (intent == null || intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) return
        when (intent.action) {
            Intent.ACTION_VIEW -> intent.data?.let { if (it.scheme.equals("magnet", ignoreCase = true)) state.look(it.toString()) else state.look(it) }
            Intent.ACTION_SEND -> {
                @Suppress("DEPRECATION") val file = intent.getParcelableExtra<Uri>(Intent.EXTRA_STREAM)
                val link = intent.getStringExtra(Intent.EXTRA_TEXT)?.let(::linkIn)
                if (file != null) state.look(file) else if (link != null) state.look(link) else state.notice = "Aucun lien trouvé dans ce texte."
            }
        }
    }
}

@Composable
private fun Root(s: State) = Box(Modifier.fillMaxSize().background(c.bg)) {
    var settings by rememberSaveable { mutableStateOf(false) }
    val pick = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri -> if (uri != null) s.look(uri) }
    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { }
    val context = androidx.compose.ui.platform.LocalContext.current
    // Demandées au premier ajout, quand leur utilité est évidente.
    LaunchedEffect(s.adding?.preview != null) {
        if (s.adding?.preview == null) return@LaunchedEffect
        val wanted = listOfNotNull(
            Manifest.permission.POST_NOTIFICATIONS.takeIf { Build.VERSION.SDK_INT >= 33 },
            Manifest.permission.WRITE_EXTERNAL_STORAGE.takeIf { Build.VERSION.SDK_INT <= 29 },
        ).filter { context.checkSelfPermission(it) != PackageManager.PERMISSION_GRANTED }
        if (wanted.isNotEmpty()) ask.launch(wanted.toTypedArray())
    }
    val open = s.opened?.let { h -> s.torrents?.find { it.hash == h } }
    when {
        s.adding != null -> { BackHandler { s.close() }; AddScreen(s, s.adding!!) }
        settings -> { BackHandler { settings = false }; SettingsScreen(s) { settings = false } }
        open != null -> { BackHandler { s.open(null) }; DetailScreen(s, open) }
        else -> ListScreen(s, { pick.launch(arrayOf("application/x-bittorrent", "application/octet-stream")) }) { settings = true }
    }
    val text = s.notice
    LaunchedEffect(text) { if (text != null) { delay(6000); s.notice = null } }
    AnimatedVisibility(text != null, Modifier.align(Alignment.BottomCenter).navigationBarsPadding().padding(16.dp, 76.dp)) {
        Row(Modifier.fillMaxWidth().clip(radiusLarge).background(c.high).border(1.dp, c.strong, radiusLarge).padding(start = 16.dp).semantics { liveRegion = LiveRegionMode.Polite }, Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
            Text(text.orEmpty(), Modifier.weight(1f).padding(vertical = 14.dp), fontSize = 14.sp, lineHeight = 19.sp)
            Tap(Icons.check, "Fermer") { s.notice = null }
        }
    }
}
