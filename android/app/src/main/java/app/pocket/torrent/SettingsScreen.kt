package app.pocket.torrent

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

@Composable
fun SettingsScreen(s: State, onBack: () -> Unit) = Column(Modifier.fillMaxSize(), horizontalAlignment = Alignment.CenterHorizontally) {
    Top("Réglages", onBack)
    val o = s.settings
    Column(Modifier.widthIn(max = 640.dp).verticalScroll(rememberScrollState()).padding(16.dp).navigationBarsPadding(), Arrangement.spacedBy(14.dp)) {
        Panel("Réseau") {
            Toggle("Wi-Fi seulement", o.wifiOnly, "Aucune donnée mobile. Les téléchargements attendent le Wi-Fi.") { s.change(o.copy(wifiOnly = it)) }
            HorizontalDivider(color = c.line)
            Toggle("Seulement avec un VPN", o.vpnOnly, "Rien ne passe si le VPN du téléphone est coupé.") { s.change(o.copy(vpnOnly = it)) }
            HorizontalDivider(color = c.line)
            Toggle("Chiffrement obligatoire", o.encryptedOnly, "Refuse les sources qui ne chiffrent pas. Il peut y en avoir moins.") { s.change(o.copy(encryptedOnly = it)) }
        }
        Panel("Vitesse") {
            Limit("Réception", o.down, listOf(0 to "Libre", 1000 to "1 Mo/s", 5000 to "5 Mo/s", 20000 to "20 Mo/s")) { s.change(o.copy(down = it)) }
            HorizontalDivider(color = c.line)
            Limit("Envoi", o.up, listOf(0 to "Libre", 100 to "100 Ko/s", 500 to "500 Ko/s", 2000 to "2 Mo/s")) { s.change(o.copy(up = it)) }
        }
        Panel("Partage") {
            Toggle("Partager après la fin", o.seed, "Jusqu'à avoir rendu autant que reçu. Consomme de la batterie.") { s.change(o.copy(seed = it)) }
        }
        Panel("Fichiers") { Line(Icons.folder, "Téléchargements, Pocket Torrent", onClick = { s.browse(s.folder.path) }) }
        Btn("Page du projet", kind = Kind.Ghost) { s.page() }
        Help("Version ${BuildConfig.VERSION_NAME}. Ne téléchargez que ce que vous avez le droit de partager.")
    }
}

@Composable
private fun Limit(title: String, value: Int, options: List<Pair<Int, String>>, onPick: (Int) -> Unit) = Column(Modifier.padding(16.dp, 12.dp), Arrangement.spacedBy(8.dp)) {
    Text(title, fontWeight = FontWeight.Medium)
    Box(Modifier.horizontalScroll(rememberScrollState())) { Segments(options.map { "${it.first}" to it.second }, "$value") { onPick(it.toInt()) } }
}
