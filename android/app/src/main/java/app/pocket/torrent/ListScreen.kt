package app.pocket.torrent

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

@Composable
fun ListScreen(s: State, onFile: () -> Unit, onSettings: () -> Unit) = Column(Modifier.fillMaxSize()) {
    val all = s.torrents
    Row(Modifier.fillMaxWidth().background(c.surface).statusBarsPadding().height(64.dp).padding(start = 18.dp, end = 8.dp), Arrangement.spacedBy(11.dp), Alignment.CenterVertically) {
        Logo(32.dp)
        Text(buildAnnotatedString { append("POCKET"); withStyle(SpanStyle(c.accentText)) { append(".") }; append("TORRENT") }, Modifier.weight(1f).semantics { heading() }, fontFamily = Display, fontSize = 16.sp, maxLines = 1)
        val work = all.orEmpty().filter { !it.finished }
        if (work.size > 1) {
            val running = work.any { !it.paused }
            Tap(if (running) Icons.pause else Icons.play, if (running) "Tout mettre en pause" else "Tout reprendre") { s.pauseAll(running) }
        }
    }
    HorizontalDivider(color = c.border)
    var filter by rememberSaveable { mutableStateOf("tous") }
    Box(Modifier.weight(1f).fillMaxWidth(), Alignment.TopCenter) {
        val wide = Modifier.widthIn(max = 640.dp)
        when {
            s.fatal != null -> Box(wide.padding(16.dp)) { Note(Icons.warning, s.fatal!!, bad = true) }
            all == null -> Unit
            all.isEmpty() -> Empty(s, wide)
            else -> LazyColumn(wide.fillMaxSize(), contentPadding = PaddingValues(16.dp, 14.dp, 16.dp, 24.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                item("etat") {
                    Row(Modifier.fillMaxWidth().padding(bottom = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                        if (all.size > 3) Segments(listOf("tous" to "Tous", "encours" to "En cours", "finis" to "Finis"), filter) { filter = it } else Eyebrow(plural(all.size, "torrent"))
                        Box(Modifier.weight(1f))
                        val down = all.sumOf { it.down }
                        if (down > 0) Text(speed(down), color = c.accentText, fontFamily = Mono, fontSize = 13.sp)
                    }
                }
                if (!s.allowed && s.busy) item("attente") { Waiting(s) }
                val shown = when (if (all.size > 3) filter else "tous") { "encours" -> all.filter { !it.finished }; "finis" -> all.filter { it.finished }; else -> all }
                items(shown, { it.hash }, { "t" }) { t -> TorrentCard(t, s, Modifier.animateItem()) }
                if (shown.isEmpty()) item("rien") { Help("Rien ici.", Modifier.padding(4.dp, 20.dp)) }
            }
        }
    }
    Dock {
        DockItem(Icons.file, "Ouvrir un fichier .torrent", short = "Fichier") { onFile() }
        DockItem(Icons.link, "Ajouter un lien", main = true, short = "Ajouter") { s.add() }
        DockItem(Icons.gear, "Réglages") { onSettings() }
    }
}

@Composable
private fun Waiting(s: State) = Note(Icons.wifi, s.waiting() + " Les téléchargements reprendront seuls.") {
    if (s.link != null && s.settings.wifiOnly && !(s.settings.vpnOnly && s.link?.vpn != true)) {
        Btn("Utiliser les données mobiles", Modifier.padding(top = 8.dp), Kind.Ghost) { s.change(s.settings.copy(wifiOnly = false)) }
    }
}

@Composable
private fun Empty(s: State, modifier: Modifier) = Column(modifier.fillMaxSize().padding(32.dp), Arrangement.spacedBy(12.dp, Alignment.CenterVertically), Alignment.CenterHorizontally) {
    Logo(72.dp)
    Title("Aucun torrent", Modifier.padding(top = 8.dp), 22)
    Text("Touchez un lien magnet dans votre navigateur, ou ajoutez un lien ou un fichier .torrent ici.", color = c.muted, textAlign = TextAlign.Center)
    if (!s.allowed) Help(s.waiting())
}

@Composable
private fun TorrentCard(t: Torrent, s: State, modifier: Modifier) = Column(
    modifier.fillMaxWidth().clip(radiusLarge).background(c.surface).border(1.dp, c.border, radiusLarge).clickable(onClickLabel = "Détails") { s.open(t.hash) }.padding(start = 16.dp, top = 12.dp, end = 6.dp, bottom = 14.dp),
) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f), Arrangement.spacedBy(4.dp)) {
            Text(t.name, fontWeight = FontWeight.SemiBold, maxLines = 2, overflow = TextOverflow.Ellipsis)
            Text(line(t, s.allowed), color = if (t.state == "error") c.bad else c.muted, fontFamily = Mono, fontSize = 12.sp, lineHeight = 17.sp)
        }
        when {
            t.finished -> Box(Modifier.size(48.dp), Alignment.Center) { Ic(if (t.state == "live") Icons.seed else Icons.check, if (t.state == "live") "En partage" else "Terminé", tint = c.ok) }
            t.state == "checking" -> Box(Modifier.size(48.dp))
            else -> { val stopped = t.paused || t.state == "error"; Tap(if (stopped) Icons.play else Icons.pause, if (stopped) "Reprendre" else "Mettre en pause", tint = c.text) { s.pause(t, !stopped) } }
        }
    }
    if (!t.finished) Bar(t, Modifier.padding(top = 10.dp, end = 10.dp))
}

@Composable
fun Bar(t: Torrent, modifier: Modifier = Modifier) {
    val m = modifier.fillMaxWidth().height(6.dp).clip(RoundedCornerShape(6.dp))
    LinearProgressIndicator({ t.part }, m, if (t.state == "error") c.bad else if (t.paused) c.dim else c.accent, c.high, gapSize = 0.dp, drawStopIndicator = {})
}

fun line(t: Torrent, online: Boolean): String = when {
    t.state == "error" -> t.error ?: "Erreur"
    t.state == "checking" -> "Vérification des fichiers, ${percent(t)} %"
    t.finished && t.state == "live" -> "${size(t.size)}, en partage" + if (t.up > 0) " à ${speed(t.up)}" else ""
    t.finished -> size(t.size)
    t.paused -> "${percent(t)} % sur ${size(t.size)}, en pause"
    !online -> "${percent(t)} % sur ${size(t.size)}, en attente"
    t.down == 0L && t.peers == 0 -> "${percent(t)} % sur ${size(t.size)}, recherche de sources"
    else -> listOfNotNull("${percent(t)} % sur ${size(t.size)}", speed(t.down), left(t)).joinToString(" · ")
}

private const val POCKET = "M300 268H724Q772 268 772 316V548Q772 626 708 674L560 786Q512 822 464 786L316 674Q252 626 252 548V316Q252 268 300 268Z"

@Composable
fun Logo(size: Dp) {
    val color = Color(0xFF8B5CF6)
    val paths = remember { listOf(POCKET, "M308 352H716", "M512 432V632M420 548L512 640L604 548").map { PathParser().parsePathString(it).toPath() } }
    Canvas(Modifier.size(size)) {
        drawRoundRect(color, cornerRadius = CornerRadius(this.size.width * .2266f))
        scale(this.size.width / 1024f, Offset.Zero) {
            drawPath(paths[0], Color.White)
            drawPath(paths[1], color, .55f, Stroke(18f, cap = StrokeCap.Round, pathEffect = PathEffect.dashPathEffect(floatArrayOf(34f, 30f))))
            drawPath(paths[2], color, style = Stroke(68f, cap = StrokeCap.Round, join = StrokeJoin.Round))
        }
    }
}
