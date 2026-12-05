package p

fun render(routes: List<String>): List<String> {
    val out = mutableListOf<String>()
    routes.forEach { route ->
        val parts = route.split(" AND ", limit = 2)
        if (parts.size == 2 && parts[0].startsWith("template=")) {
            val segments = parts[0].removePrefix("template=").split("/").filter { it.isNotEmpty() }
            out += segments.joinToString(",") + parts[1]
        } else {
            out += route
        }
    }
    return out
}
