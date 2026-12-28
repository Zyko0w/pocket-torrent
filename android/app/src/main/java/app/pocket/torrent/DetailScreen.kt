package app.pocket.torrent

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

@Composable
fun DetailScreen(s: State, t: Torrent) = Column(Modifier.fillMaxSize()) {
    val d = s.details
    var removing by rememberSaveable { mutableStateOf(false) }
    var risky by remember { mutableStateOf<Item?>(null) }
    var last by rememberSaveable { mutableStateOf(false) }
    Top("Détails", { s.open(null) }) { Tap(Icons.trash, "Supprimer", tint = c.bad) { removing = true } }
    val bottom = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = 24.dp + bottom)) {
        item("tete") {
            Column(Modifier.padding(16.dp), Arrangement.spacedBy(12.dp)) {
                Title(t.name, size = 20)
                if (t.error != null) Note(Icons.warning, t.error, bad = true)
                if (!t.finished) Bar(t)
                Row(Modifier.fillMaxWidth().clip(radiusLarge).background(c.surface).border(1.dp, c.border, radiusLarge).padding(16.dp, 14.dp)) {
                    Figure("Reçu", if (t.finished) size(t.size) else "${percent(t)} %", Modifier.weight(1f))
                    Figure(if (t.finished) "Envoyé" else "Vitesse", if (t.finished) size(t.sent) else speed(t.down), Modifier.weight(1.2f))
                    Figure(if (left(t) != null) "Reste" else "Sources", left(t) ?: "${t.peers}", Modifier.weight(1.1f))
                }
                if (t.state == "checking") Help("Vérification des fichiers déjà présents.")
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    if (!t.finished) { val stopped = t.paused || t.state == "error"; Btn(if (stopped) "Reprendre" else "Pause", Modifier.weight(1f), icon = if (stopped) Icons.play else Icons.pause, enabled = t.state != "checking") { s.pause(t, !stopped) } }
                    val one = d?.files?.singleOrNull()
                    if (t.finished && one != null) Btn("Ouvrir", Modifier.weight(1f), icon = Icons.play) { if (one.danger != null) risky = one else s.view(t.hash, one) }
                    Btn("Dossier", Modifier.weight(1f), if (t.finished && one == null) Kind.Primary else Kind.Ghost, Icons.folder, d != null) { d?.let { s.browse(it.path) } }
                }
            }
        }
        item("options") {
            Column(Modifier.padding(horizontal = 16.dp).fillMaxWidth().clip(radiusLarge).background(c.surface).border(1.dp, c.border, radiusLarge)) {
                if (!t.finished) { Toggle("Dans l'ordre", t.sequential, "Pour regarder ou écouter avant la fin.") { s.order(t, it) }; HorizontalDivider(color = c.line) }
                else { Toggle("Partager", s.shares(t), "Envoie ce torrent à d'autres, sans limite, tant que c'est activé.") { s.share(t, it) }; HorizontalDivider(color = c.line) }
                Line(Icons.link, "Envoyer le lien", onClick = { d?.let { s.send(it.magnet) } })
                Line(Icons.recheck, "Vérifier les fichiers", onClick = { s.recheck(t.hash) })
            }
        }
        if (d != null) {
            item("fichiers") { Eyebrow("Fichiers", Modifier.padding(16.dp, 22.dp, 16.dp, 8.dp)) }
            val chosen = d.files.filter { it.wanted }.map { it.index }.toSet()
            val change = { new: Set<Int> -> if (new.isEmpty()) s.notice = "Gardez au moins un fichier, ou supprimez le torrent." else s.choose(t.hash, new) }
            files(d.files, { it.wanted }, { change(if (chosen.size == d.files.size) setOf(d.files.first().index) else d.files.map { it.index }.toSet()) }, chosen.size, { f ->
                if (f.size > 0 && f.done >= f.size) Tap(Icons.play, "Ouvrir ${f.path.substringAfterLast('/')}") { if (f.danger != null) risky = f else s.view(t.hash, f) }
            }) { f -> change(if (f.wanted) chosen - f.index else chosen + f.index) }
            if (d.peers.isNotEmpty()) {
                item("sources") {
                    Row(Modifier.fillMaxWidth().padding(16.dp, 18.dp, 8.dp, 0.dp), verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
                        Eyebrow(plural(d.peers.size, "source"), Modifier.weight(1f))
                        TextButton({ last = !last }) { Text(if (last) "Masquer" else "Voir", color = c.accentText) }
                    }
                }
                if (last) items(d.peers, { "p" + it.address }, { "p" }) { p ->
                    Row(Modifier.fillMaxWidth().padding(16.dp, 7.dp), Arrangement.spacedBy(12.dp)) {
                        Text(p.address, Modifier.weight(1f), color = c.muted, fontFamily = Mono, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Text(listOfNotNull(p.client?.take(24), size(p.received)).joinToString(" · "), color = c.dim, fontFamily = Mono, fontSize = 12.sp, maxLines = 1)
                    }
                }
            }
        }
    }
    if (removing) Question("Supprimer ce torrent ?", "« ${t.name} » quitte la liste. Ses fichiers peuvent rester dans Téléchargements.", { removing = false }) {
        Btn("Garder les fichiers", Modifier.fillMaxWidth(), Kind.Ghost) { removing = false; s.remove(t.hash, false) }
        Btn("Supprimer aussi les fichiers", Modifier.fillMaxWidth(), Kind.Danger) { removing = false; s.remove(t.hash, true) }
    }
    risky?.let { f ->
        Question("Fichier à risque", "${f.danger?.replaceFirstChar { it.uppercase() }}. Un film ou une musique n'a jamais besoin de ce type de fichier.", { risky = null }) {
            Btn("Ouvrir quand même", Modifier.fillMaxWidth(), Kind.Danger) { risky = null; s.view(t.hash, f) }
        }
    }
}

@Composable
private fun Figure(label: String, value: String, modifier: Modifier) = Column(modifier, Arrangement.spacedBy(4.dp)) {
    Eyebrow(label)
    Text(value, fontFamily = Display, fontSize = 16.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
}

@Composable
fun Question(title: String, text: String, onClose: () -> Unit, actions: @Composable () -> Unit) = AlertDialog(
    onClose, containerColor = c.raised, shape = radiusLarge, title = { Title(title) },
    text = { Column(Modifier.verticalScroll(rememberScrollState()), Arrangement.spacedBy(10.dp)) { Text(text, Modifier.padding(bottom = 6.dp)); actions() } },
    confirmButton = { TextButton(onClose) { Text("Annuler", color = c.muted) } },
)
