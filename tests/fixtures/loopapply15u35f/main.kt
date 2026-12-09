fun v2(n: Int): String {
    val sb = StringBuilder()
    sb.apply {
        var i = n
        while (i > 0) {
            append(i)
            i--
        }
    }
    return sb.toString()
}

fun v3(cols: List<String>): String = buildString {
    for (c in cols) {
        append(c)
    }
}

fun main() {
    println(v2(2))
    println(v3(listOf("a")))
}
