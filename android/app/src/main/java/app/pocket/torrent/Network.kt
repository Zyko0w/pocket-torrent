package app.pocket.torrent

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkCapabilities.NET_CAPABILITY_INTERNET
import android.net.NetworkCapabilities.NET_CAPABILITY_NOT_METERED
import android.net.NetworkCapabilities.TRANSPORT_CELLULAR
import android.net.NetworkCapabilities.TRANSPORT_VPN

/** Réseau courant du téléphone. */
data class Link(val network: Network, val free: Boolean, val vpn: Boolean) {
    fun allowed(wifiOnly: Boolean, vpnOnly: Boolean) = allows(free, vpn, wifiOnly, vpnOnly)
}

/** Suit le réseau par défaut. Aucune interrogation périodique : Android prévient. */
class Watch(context: Context, private val onChange: (Link?) -> Unit) : ConnectivityManager.NetworkCallback() {
    private val manager = context.getSystemService(ConnectivityManager::class.java)

    /** État immédiat, avant le premier avis d'Android. */
    fun now(): Link? = manager.activeNetwork?.let { n -> manager.getNetworkCapabilities(n)?.let { link(n, it) } }
    fun begin() = manager.registerDefaultNetworkCallback(this)

    /**
     * Attache toutes les connexions du moteur à ce réseau, et à lui seul. S'il disparaît, elles échouent
     * au lieu de repasser par les données mobiles ou hors du VPN, même avant que l'application réagisse.
     */
    fun bind(network: Network?) = manager.bindProcessToNetwork(network)

    override fun onCapabilitiesChanged(network: Network, caps: NetworkCapabilities) = onChange(link(network, caps))
    override fun onLost(network: Network) = onChange(null)

    private fun link(n: Network, c: NetworkCapabilities): Link? = if (!c.hasCapability(NET_CAPABILITY_INTERNET)) null else
        Link(n, c.hasCapability(NET_CAPABILITY_NOT_METERED) && !c.hasTransport(TRANSPORT_CELLULAR), c.hasTransport(TRANSPORT_VPN))
}
