fun matches(a: String, b: String): Boolean = a == b || a.endsWith(".$b")

fun store(cookies: List<Pair<String, String?>>): List<Pair<String, Boolean>> {
    val out = mutableListOf<Pair<String, Boolean>>()
    for (cookie in cookies) {
        val host = cookie.first.lowercase()
        val (effective, hostOnly) = if (cookie.second.isNullOrBlank()) {
            host to true
        } else {
            val domain = cookie.second!!.removePrefix(".").lowercase()
            if (!matches(host, domain)) continue
            domain to false
        }
        out.add(effective to hostOnly)
    }
    return out
}

fun main() {
    println(store(listOf("a.b" to null, "a.b" to ".b", "x" to "y")))
}
