package app.pocket.torrent

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CheckboxDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.material3.TriStateCheckbox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** En-tête d'un écran secondaire. */
@Composable
fun Top(title: String, onBack: () -> Unit, trailing: @Composable () -> Unit = {}) {
    Row(Modifier.fillMaxWidth().background(c.surface).statusBarsPadding().height(64.dp).padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        Tap(Icons.back, "Retour", tint = c.text) { onBack() }
        Title(title, Modifier.weight(1f).padding(start = 4.dp).semantics { heading() }, 17)
        trailing()
    }
    HorizontalDivider(color = c.border)
}

@Composable
fun AddScreen(s: State, a: Adding) = Column(Modifier.fillMaxSize().imePadding()) {
    Top(if (a.preview == null) "Ajouter" else "Télécharger", { s.close() })
    val p = a.preview
    when {
        p != null -> Choice(s, p)
        a.name.isNotEmpty() && a.error == null -> Searching(s, a)
        else -> LinkField(s, a)
    }
}

@Composable
private fun LinkField(s: State, a: Adding) = Column(Modifier.fillMaxWidth().padding(16.dp), Arrangement.spacedBy(14.dp)) {
    var link by rememberSaveable(a.link) { mutableStateOf(a.link) }
    val context = LocalContext.current
    val go = { if (link.isNotBlank()) s.look(linkIn(link) ?: link.trim()) }
    if (a.error != null) Note(Icons.warning, a.error, bad = true)
    Field(link, { link = it }, "Lien magnet ou .torrent", hint = "magnet:?xt=…", lines = 3, options = KeyboardOptions(keyboardType = KeyboardType.Uri, imeAction = ImeAction.Go, autoCorrectEnabled = false), actions = KeyboardActions(onGo = { go() }))
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Btn("Coller", Modifier.weight(1f), Kind.Ghost, Icons.clipboard) {
            // Lu seulement à la demande : Android affiche un avis à chaque lecture.
            val text = context.getSystemService(android.content.ClipboardManager::class.java).primaryClip?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.coerceToText(context)?.toString().orEmpty()
            link = (linkIn(text) ?: text).take(64_000)
        }
        Btn("Continuer", Modifier.weight(1f), enabled = link.isNotBlank()) { go() }
    }
}

@Composable
private fun Searching(s: State, a: Adding) = Column(Modifier.fillMaxWidth().padding(24.dp, 40.dp), Arrangement.spacedBy(14.dp), Alignment.CenterHorizontally) {
    Text("Recherche du contenu…")
    LinearProgressIndicator(Modifier.fillMaxWidth().height(6.dp), c.accent, c.high)
    Help(if (a.seen > 0) plural(a.seen, "source trouvée", "sources trouvées") else "Connexion aux sources")
    Btn("Annuler", kind = Kind.Ghost) { s.close() }
}

@Composable
private fun Choice(s: State, p: Preview) = Column(Modifier.fillMaxSize()) {
    var chosen by remember(p.hash) { mutableStateOf(p.files.map { it.index }.toSet()) }
    val size = remember(chosen) { p.files.sumOf { if (it.index in chosen) it.size else 0 } }
    val room = remember { s.room() }
    val danger = remember(p) { p.files.count { it.danger != null } }
    LazyColumn(Modifier.weight(1f), contentPadding = PaddingValues(bottom = 16.dp)) {
        item {
            Column(Modifier.padding(16.dp), Arrangement.spacedBy(10.dp)) {
                Title(p.name, size = 19)
                Help("Dans Téléchargements, dossier Pocket Torrent. ${size(room)} libres.")
                if (danger > 0) Note(Icons.warning, "${plural(danger, "fichier")} de ce torrent ${if (danger > 1) "peuvent" else "peut"} exécuter un programme. N'ouvrez que ce dont vous connaissez l'auteur.", bad = true)
            }
        }
        files(p.files, { it.index in chosen }, { chosen = if (chosen.size == p.files.size) emptySet() else p.files.map { it.index }.toSet() }, chosen.size) { f -> chosen = if (f.index in chosen) chosen - f.index else chosen + f.index }
    }
    HorizontalDivider(color = c.border)
    Column(Modifier.fillMaxWidth().background(c.surface).navigationBarsPadding().padding(16.dp, 12.dp), Arrangement.spacedBy(8.dp)) {
        if (size > room) Text("Il manque ${size(size - room)} sur le téléphone.", color = c.bad, fontSize = 13.sp)
        Btn("Télécharger, ${size(size)}", Modifier.fillMaxWidth(), icon = Icons.download, enabled = chosen.isNotEmpty() && size <= room) { s.confirm(chosen) }
    }
}

/** Liste de fichiers à cocher, partagée avec les détails d'un torrent. */
fun LazyListScope.files(all: List<Item>, on: (Item) -> Boolean, toggleAll: () -> Unit, count: Int, extra: (@Composable (Item) -> Unit)? = null, toggle: (Item) -> Unit) {
    if (all.size > 1) item("tous") {
        val state = when (count) { 0 -> ToggleableState.Off; all.size -> ToggleableState.On; else -> ToggleableState.Indeterminate }
        Row(Modifier.fillMaxWidth().clickable(role = Role.Checkbox, onClick = toggleAll).heightIn(min = 48.dp).padding(horizontal = 16.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            TriStateCheckbox(state, null, colors = boxes())
            Eyebrow("$count sur ${plural(all.size, "fichier")}")
        }
    }
    items(all, { it.index }, { "f" }) { f ->
        HorizontalDivider(Modifier.padding(horizontal = 16.dp), color = c.line)
        Row(Modifier.fillMaxWidth().heightIn(min = 56.dp).padding(end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            Row(Modifier.weight(1f).toggleable(on(f), role = Role.Checkbox) { toggle(f) }.padding(16.dp, 10.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                Checkbox(on(f), null, colors = boxes())
                Column(Modifier.weight(1f)) {
                    Text(f.path.substringAfterLast('/'), fontSize = 14.sp, lineHeight = 19.sp, maxLines = 2, overflow = TextOverflow.Ellipsis)
                    val folder = f.path.substringBeforeLast('/', "")
                    val done = if (extra != null && f.done in 1..<f.size) "${f.done * 100 / f.size} % sur " else ""
                    Text(listOf(done + size(f.size), folder).filter { it.isNotEmpty() }.joinToString(" · "), color = c.dim, fontFamily = Mono, fontSize = 11.5.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    if (f.danger != null) Text(f.danger.replaceFirstChar { it.uppercase() }, color = c.warn, fontSize = 12.sp)
                }
            }
            extra?.let { Box { it(f) } }
        }
    }
}

@Composable
private fun boxes() = CheckboxDefaults.colors(checkedColor = c.accent, uncheckedColor = c.strong, checkmarkColor = androidx.compose.ui.graphics.Color.White)
