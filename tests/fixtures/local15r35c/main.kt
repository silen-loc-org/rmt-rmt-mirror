class Uri(val scheme: String, val port: Int?)

fun Uri.isSameOrigin(other: Uri): Boolean {
    fun Uri.effectivePort() = port ?: when (scheme) {
        "https" -> 443
        "http" -> 80
        else -> null
    }
    return scheme == other.scheme && effectivePort() == other.effectivePort()
}

fun main() {
    println(Uri("http", null).isSameOrigin(Uri("http", 80)))
    println(Uri("https", 8443).isSameOrigin(Uri("https", null)))
}
