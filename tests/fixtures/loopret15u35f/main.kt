fun rowText(cols: List<String>): String = buildString {
    for (c in cols) {
        append(c)
        append(';')
    }
}

fun countdown(n: Int): String = buildString {
    var i = n
    while (i > 0) {
        append(i)
        i--
    }
}

fun main() {
    println(rowText(listOf("a", "bb")))
    println(countdown(3))
}
