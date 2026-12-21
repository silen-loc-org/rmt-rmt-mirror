fun widths(headers: List<String>, rows: List<List<String>>): List<Int> {
    val w = headers.indices.map { i ->
        maxOf(headers[i].length, rows.maxOfOrNull { it.getOrElse(i) { "" }.length } ?: 0)
    }
    return w
}

fun main() {
    println(widths(listOf("a", "bb", "ccc"), listOf(listOf("x", "yy"))))
}
