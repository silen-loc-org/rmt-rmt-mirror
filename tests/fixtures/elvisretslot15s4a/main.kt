class K(val name: String, val hostOnly: Boolean, val domain: String)

class S(val storage: Map<K, String>) {
    fun retrieve(host: String, secure: Boolean): List<String> =
        storage.values.filter { value ->
            val size = value.length
            val key = storage.entries.firstOrNull { it.value === value }?.key ?: return@filter false

            if (size > 3 && !secure) return@filter false

            val domainMatch = when {
                key.hostOnly -> host == key.domain
                else -> host == key.domain || host.endsWith(".${key.domain}")
            }

            if (!domainMatch) return@filter false
            key.name.isNotEmpty()
        }
}

fun main() {
    println(S(mapOf(K("a", true, "x") to "v")).retrieve("x", true))
}
