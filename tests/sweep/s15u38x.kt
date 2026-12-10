// A `for` loop over a star-projected type (row 15u38x): the element is `Any?`, read with no `checkcast`.
fun countNulls(items: List<*>): Int {
    var n = 0
    for (it in items) {
        if (it == null) n++
    }
    return n
}

fun describe(items: MutableList<*>): String {
    val out = StringBuilder()
    for (x in items) {
        out.append(x.toString()).append(';')
    }
    return out.toString()
}

fun main() {
    val mixed: List<*> = listOf(1, "two", null)
    println(countNulls(mixed))
    println(describe(mutableListOf<Any?>(3, null)))
    for (x in mixed) println(x)
}
