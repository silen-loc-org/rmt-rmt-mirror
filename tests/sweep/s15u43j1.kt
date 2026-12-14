fun lengthOf(s: String?) {
    s?.let { it.length }
}

fun early(s: String?): Int {
    s?.let { return it.length }
    return 0
}

fun longOf(s: String?): Int {
    s?.let { it.length.toLong() }
    return 1
}

fun twice(a: String?, b: String?): Int {
    a?.let { it.length }
    b?.let { it.trim() }
    return 2
}

fun main() {
    lengthOf("a")
    lengthOf(null)
    println(early("abc"))
    println(early(null))
    println(longOf("x"))
    println(longOf(null))
    println(twice("q", null))
    println(twice(null, "r"))
}
