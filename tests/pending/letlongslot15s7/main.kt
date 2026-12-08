class Conn {
    var length = 0L
    fun add(name: String, value: String) {}
}

fun configure(conn: Conn, headers: List<Pair<String, String>>, header: String?) = conn.apply {
    headers.forEach {
        add(it.first, it.second)
    }
    header?.toLongOrNull()?.let { length = it }
}
