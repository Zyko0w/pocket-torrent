package app.pocket.torrent

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontVariation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp

/** Même système visuel que l'application Windows (windows/ui/src/app.css). */
class Palette(
    val dark: Boolean, val bg: Color, val surface: Color, val raised: Color, val high: Color, val line: Color, val border: Color, val strong: Color,
    val text: Color, val muted: Color, val dim: Color, val accent: Color, val accentText: Color, val soft: Color,
    val ok: Color, val warn: Color, val bad: Color, val badSoft: Color,
)

private val Dark = Palette(
    true, Color(0xFF050507), Color(0xFF0C0C10), Color(0xFF15151B), Color(0xFF1E1E26), Color(0xFF19191F), Color(0xFF25252D), Color(0xFF34343E),
    Color(0xFFF4F4F7), Color(0xFF9B9BAA), Color(0xFF7D7D8C), Color(0xFF8B5CF6), Color(0xFFB69CFF), Color(0x218B5CF6),
    Color(0xFF3DDC97), Color(0xFFF5B83D), Color(0xFFF87171), Color(0x1FF87171),
)
private val Light = Palette(
    false, Color.White, Color(0xFFFAFAFC), Color(0xFFF1F1F5), Color(0xFFE7E7EE), Color(0xFFEDEDF2), Color(0xFFE1E1E8), Color(0xFFCFCFD8),
    Color(0xFF111118), Color(0xFF5B5B6A), Color(0xFF6F6F7D), Color(0xFF7C3AED), Color(0xFF6D28D9), Color(0x177C3AED),
    Color(0xFF13703A), Color(0xFF8A5300), Color(0xFFB91C1C), Color(0x14DC2626),
)
val LocalPalette = staticCompositionLocalOf { Dark }
val c: Palette @Composable get() = LocalPalette.current

private fun variable(id: Int, w: Int) = Font(id, FontWeight(w), variationSettings = FontVariation.Settings(FontVariation.weight(w)))
val Inter = FontFamily(variable(R.font.inter, 400), variable(R.font.inter, 500), variable(R.font.inter, 600), variable(R.font.inter, 700))
val Mono = FontFamily(variable(R.font.jetbrains_mono, 500))
val Display = FontFamily(Font(R.font.archivo_black))

val radius = RoundedCornerShape(8.dp)
val radiusLarge = RoundedCornerShape(12.dp)

@Composable
fun PocketTheme(choice: String, content: @Composable () -> Unit) {
    val p = if (choice == "dark" || (choice != "light" && isSystemInDarkTheme())) Dark else Light
    val base = if (p.dark) darkColorScheme() else lightColorScheme()
    val colors = base.copy(
        primary = p.accent, onPrimary = Color.White, background = p.bg, surface = p.surface, onSurface = p.text, onBackground = p.text,
        onSurfaceVariant = p.muted, outline = p.strong, outlineVariant = p.border, error = p.bad, surfaceContainer = p.raised,
        surfaceContainerHigh = p.raised, surfaceContainerLow = p.surface, secondaryContainer = p.soft, onSecondaryContainer = p.text,
    )
    val body = TextStyle(fontFamily = Inter, fontSize = 15.sp, lineHeight = 21.sp, letterSpacing = 0.sp)
    val type = Typography().run { copy(bodyLarge = bodyLarge.merge(body), bodyMedium = bodyMedium.merge(body), bodySmall = bodySmall.copy(fontFamily = Inter), labelLarge = labelLarge.copy(fontFamily = Inter)) }
    MaterialTheme(colors, typography = type) {
        CompositionLocalProvider(LocalPalette provides p, LocalContentColor provides p.text, content = content)
    }
}

@Composable
fun Ic(path: String, label: String? = null, modifier: Modifier = Modifier, size: Dp = 20.dp, tint: Color = LocalContentColor.current) {
    val image = remember(path) {
        ImageVector.Builder(defaultWidth = 24.dp, defaultHeight = 24.dp, viewportWidth = 256f, viewportHeight = 256f)
            .addPath(addPathNodes(path), fill = SolidColor(Color.Black)).build()
    }
    Icon(image, label, modifier.size(size), tint)
}

@Composable
fun Tap(path: String, label: String, enabled: Boolean = true, tint: Color = c.muted, onClick: () -> Unit) =
    IconButton(onClick, enabled = enabled) { Ic(path, label, size = 24.dp, tint = if (enabled) tint else c.dim.copy(alpha = .4f)) }

/** Barre d'actions en bas de l'écran, à portée du pouce. Les boutons se partagent toute la largeur. */
@Composable
fun Dock(content: @Composable RowScope.() -> Unit) = Column(Modifier.fillMaxWidth().background(c.surface).navigationBarsPadding()) {
    HorizontalDivider(color = c.border)
    Row(Modifier.fillMaxWidth().height(64.dp).padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically, content = content)
}

@Composable
fun RowScope.DockItem(icon: String, label: String, on: Boolean = false, main: Boolean = false, enabled: Boolean = true, tint: Color = Color.Unspecified, short: String = label, onClick: () -> Unit) {
    val color = when { !enabled -> c.dim.copy(alpha = .5f); main -> Color.White; tint != Color.Unspecified -> tint; on -> c.accentText; else -> c.text }
    Column(
        Modifier.weight(1f).padding(3.dp, 5.dp).fillMaxHeight().clip(radiusLarge).background(if (main && enabled) c.accent else if (on) c.soft else Color.Transparent)
            .clickable(enabled, role = Role.Button, onClick = onClick).semantics { contentDescription = label; selected = on },
        Arrangement.spacedBy(2.dp, Alignment.CenterVertically), Alignment.CenterHorizontally,
    ) {
        Ic(icon, size = 24.dp, tint = color)
        Text(short, Modifier.clearAndSetSemantics {}, color = color, fontSize = 11.5.sp, lineHeight = 14.sp, fontWeight = FontWeight.Medium, maxLines = 1)
    }
}

@Composable
fun Title(text: String, modifier: Modifier = Modifier, size: Int = 19) =
    Text(text.uppercase(), modifier, fontFamily = Display, fontSize = size.sp, lineHeight = (size * 1.08).sp, letterSpacing = (-.02).em, maxLines = 2, overflow = TextOverflow.Ellipsis)

@Composable
fun Eyebrow(text: String, modifier: Modifier = Modifier) =
    Text(text.uppercase(), modifier, color = c.muted, fontFamily = Mono, fontSize = 11.sp, letterSpacing = .09.em)

@Composable
fun Help(text: String, modifier: Modifier = Modifier) = Text(text, modifier, color = c.muted, fontSize = 13.sp, lineHeight = 18.sp)

@Composable
fun Count(n: Int, active: Boolean = false) = Box(
    Modifier.clip(RoundedCornerShape(50)).background(if (active) c.accent else c.high).defaultMinSize(minWidth = 24.dp).padding(horizontal = 7.dp, vertical = 2.dp),
    contentAlignment = Alignment.Center,
) { Text("$n", color = if (active) Color.White else c.muted, fontFamily = Mono, fontSize = 11.sp, lineHeight = 15.sp) }

enum class Kind { Primary, Ghost, Danger }

@Composable
fun Btn(text: String, modifier: Modifier = Modifier, kind: Kind = Kind.Primary, icon: String? = null, enabled: Boolean = true, onClick: () -> Unit) {
    val colors = ButtonDefaults.buttonColors(
        containerColor = if (kind == Kind.Primary) c.accent else Color.Transparent,
        contentColor = when (kind) { Kind.Primary -> Color.White; Kind.Ghost -> c.text; Kind.Danger -> c.bad },
        disabledContainerColor = if (kind == Kind.Primary) c.accent.copy(alpha = .4f) else Color.Transparent,
        disabledContentColor = if (kind == Kind.Primary) Color.White.copy(alpha = .6f) else c.dim,
    )
    Button(onClick, modifier.heightIn(min = 48.dp), enabled, radius, colors, border = if (kind == Kind.Primary) null else BorderStroke(1.dp, c.strong), contentPadding = PaddingValues(horizontal = 16.dp)) {
        if (icon != null) Ic(icon, size = 17.dp, modifier = Modifier.padding(end = 0.dp))
        Text(text, Modifier.padding(start = if (icon != null) 8.dp else 0.dp), fontWeight = FontWeight.SemiBold, fontSize = 15.sp, maxLines = 1)
    }
}

@Composable
fun Field(
    value: String, onChange: (String) -> Unit, label: String, modifier: Modifier = Modifier, hint: String = "", lines: Int = 1,
    options: KeyboardOptions = KeyboardOptions.Default, actions: KeyboardActions = KeyboardActions.Default,
    secret: VisualTransformation = VisualTransformation.None, readOnly: Boolean = false,
) = Column(modifier, Arrangement.spacedBy(6.dp)) {
    Eyebrow(label)
    OutlinedTextField(
        value, onChange, Modifier.fillMaxWidth(), readOnly = readOnly, placeholder = { Text(hint, color = c.dim) }, visualTransformation = secret,
        keyboardOptions = options, keyboardActions = actions, singleLine = lines == 1, minLines = lines, shape = radius,
        colors = OutlinedTextFieldDefaults.colors(unfocusedBorderColor = c.strong, focusedBorderColor = c.accent, cursorColor = c.accentText),
    )
}

@Composable
fun Panel(title: String, content: @Composable ColumnScope.() -> Unit) = Column(
    Modifier.fillMaxWidth().clip(radiusLarge).background(c.surface).border(1.dp, c.border, radiusLarge),
) {
    Eyebrow(title, Modifier.padding(16.dp, 14.dp))
    HorizontalDivider(color = c.border)
    content()
}

@Composable
fun Toggle(title: String, checked: Boolean, help: String = "", onChange: (Boolean) -> Unit) = Row(
    Modifier.fillMaxWidth().toggleable(checked, role = Role.Switch, onValueChange = onChange).padding(16.dp, 10.dp),
    Arrangement.spacedBy(16.dp), Alignment.CenterVertically,
) {
    Column(Modifier.weight(1f)) { Text(title, fontWeight = FontWeight.Medium); if (help.isNotEmpty()) Help(help) }
    Switch(checked, null, colors = SwitchDefaults.colors(checkedTrackColor = c.accent, checkedThumbColor = Color.White, uncheckedTrackColor = c.high, uncheckedBorderColor = c.strong, uncheckedThumbColor = c.muted))
}

@Composable
fun Segments(options: List<Pair<String, String>>, value: String, modifier: Modifier = Modifier, onPick: (String) -> Unit) =
    Row(modifier.clip(radius).background(c.high).padding(3.dp)) {
        for ((id, name) in options) {
            val on = id == value
            Box(Modifier.clip(RoundedCornerShape(6.dp)).background(if (on) c.accent else Color.Transparent).selectable(on, role = Role.RadioButton) { onPick(id) }.padding(14.dp, 10.dp)) {
                Text(name, color = if (on) Color.White else c.muted, fontSize = 14.sp, fontWeight = FontWeight.Medium)
            }
        }
    }

@Composable
fun Note(icon: String, text: String, bad: Boolean = false, actions: @Composable () -> Unit = {}) = Column(
    Modifier.fillMaxWidth().clip(radius).background(if (bad) c.badSoft else c.surface).border(1.dp, if (bad) c.bad.copy(alpha = .5f) else c.border, radius).padding(12.dp, 10.dp),
) {
    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        Ic(icon, tint = if (bad) c.bad else c.accentText, size = 18.dp)
        Text(text, fontSize = 13.sp, lineHeight = 18.sp)
    }
    actions()
}

@Composable
fun Line(icon: String, text: String, active: Boolean = false, tint: Color = Color.Unspecified, onClick: () -> Unit, onLong: (() -> Unit)? = null, trailing: @Composable () -> Unit = {}) = Row(
    Modifier.fillMaxWidth().clip(radius).background(if (active) c.soft else Color.Transparent).combinedClickable(onLongClickLabel = if (onLong != null) "Options du dossier" else null, onLongClick = onLong, onClick = onClick).heightIn(min = 50.dp).padding(horizontal = 12.dp),
    Arrangement.spacedBy(12.dp), Alignment.CenterVertically,
) {
    Ic(icon, tint = if (tint != Color.Unspecified) tint else if (active) c.accentText else c.muted, size = 23.dp)
    Text(text, Modifier.weight(1f), fontSize = 16.sp, color = if (tint != Color.Unspecified) tint else if (active) c.text else c.muted, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
    trailing()
}
