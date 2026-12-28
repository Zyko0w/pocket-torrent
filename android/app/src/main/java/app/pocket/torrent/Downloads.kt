package app.pocket.torrent

import android.app.ForegroundServiceStartNotAllowedException
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.PowerManager

/**
 * Garde l'application en vie tant qu'un torrent travaille. Le processeur n'est tenu éveillé que pendant
 * un téléchargement réel : en attente du Wi-Fi ou sans aucune source depuis cinq minutes, il peut dormir.
 */
class Downloads : Service() {
    private val lock by lazy { getSystemService(PowerManager::class.java).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "pocket:torrent").apply { setReferenceCounted(false) } }

    override fun onBind(intent: Intent?) = null

    override fun onCreate() { super.onCreate(); running = this }

    override fun onStartCommand(intent: Intent?, flags: Int, id: Int): Int {
        val state = (application as App).state
        if (intent?.action == PAUSE) state.pauseAll(true)
        val n = progress(this, state)
        if (Build.VERSION.SDK_INT >= 34) startForeground(1, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE) else startForeground(1, n)
        state.wake()
        return START_STICKY
    }

    override fun onDestroy() { running = null; if (lock.isHeld) lock.release(); super.onDestroy() }

    private fun update(state: State) {
        if (state.active) lock.acquire(LIMIT) else if (lock.isHeld) lock.release()
        getSystemService(NotificationManager::class.java).notify(1, progress(this, state))
    }

    companion object {
        private const val PAUSE = "pause"
        /** Repris à chaque mesure : un oubli ne peut pas vider la batterie. */
        private const val LIMIT = 60_000L
        private var running: Downloads? = null

        /** Démarre, met à jour ou arrête le service selon la liste. */
        fun sync(context: Context, state: State) {
            val service = running
            if (state.busy) {
                if (service != null) return service.update(state)
                try { context.startForegroundService(Intent(context, Downloads::class.java)) } catch (e: IllegalStateException) {
                    // Refusé en arrière-plan par Android 12 et plus : reprendra à l'ouverture.
                    if (Build.VERSION.SDK_INT < 31 || e !is ForegroundServiceStartNotAllowedException) throw e
                }
            } else service?.let { it.stopForeground(STOP_FOREGROUND_REMOVE); it.stopSelf() }
        }

        private fun channel(c: Context, id: String, name: String, level: Int) =
            c.getSystemService(NotificationManager::class.java).createNotificationChannel(NotificationChannel(id, name, level))

        private fun open(c: Context) = PendingIntent.getActivity(c, 0, Intent(c, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)

        private fun progress(c: Context, s: State): Notification {
            channel(c, "encours", "Téléchargements en cours", NotificationManager.IMPORTANCE_LOW)
            val all = s.torrents.orEmpty().filter { it.busy }
            val work = all.filter { !it.finished }
            val b = Notification.Builder(c, "encours").setSmallIcon(R.drawable.ic_notify).setColor(c.getColor(R.color.brand)).setOngoing(true)
                .setOnlyAlertOnce(true).setShowWhen(false).setContentIntent(open(c)).setCategory(Notification.CATEGORY_PROGRESS)
            if (Build.VERSION.SDK_INT >= 31) b.setForegroundServiceBehavior(Notification.FOREGROUND_SERVICE_IMMEDIATE)
            val title = when { work.size == 1 -> work[0].name; work.isNotEmpty() -> plural(work.size, "téléchargement"); all.isEmpty() -> "Pocket Torrent"; else -> plural(all.size, "partage") }
            b.setContentTitle(title)
            if (work.isNotEmpty()) {
                val size = work.sumOf { it.size }
                val done = work.sumOf { it.done }
                b.setProgress(1000, if (size > 0) (done * 1000 / size).toInt() else 0, size == 0L)
                val pause = PendingIntent.getService(c, 1, Intent(c, Downloads::class.java).setAction(PAUSE), PendingIntent.FLAG_IMMUTABLE)
                b.addAction(Notification.Action.Builder(null, "Tout mettre en pause", pause).build())
            }
            return b.setContentText(when {
                all.isEmpty() -> "Reprise…"
                !s.allowed -> s.waiting()
                work.isNotEmpty() -> listOfNotNull(speed(work.sumOf { it.down }), work.singleOrNull()?.let(::left)).joinToString(", ")
                else -> speed(all.sumOf { it.up }) + " envoyés"
            }).build()
        }

        fun done(c: Context, t: Torrent) {
            channel(c, "finis", "Téléchargements terminés", NotificationManager.IMPORTANCE_DEFAULT)
            c.getSystemService(NotificationManager::class.java).notify(t.hash, 2, Notification.Builder(c, "finis").setSmallIcon(R.drawable.ic_notify)
                .setColor(c.getColor(R.color.brand)).setContentTitle("Téléchargement terminé").setContentText(t.name).setContentIntent(open(c)).setAutoCancel(true).build())
        }
    }
}

/** Après un redémarrage du téléphone ou une mise à jour : reprend ce qui était en cours. */
class Restart : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != Intent.ACTION_BOOT_COMPLETED && intent.action != Intent.ACTION_MY_PACKAGE_REPLACED) return
        if (context.getSharedPreferences("reglages", Context.MODE_PRIVATE).getBoolean("actif", false)) context.startForegroundService(Intent(context, Downloads::class.java))
    }
}
