fun safeLength(s: String?) {
    println(s?.let { it.length })
}

fun safeStringLet(s: String?) {
    println(s?.let { it + "x" })
}

fun safeListLet(list: List<Int>?) {
    println(list?.let { it })
}

fun main() {
    safeLength("abc")
    safeStringLet(null)
    safeListLet(listOf(1, 2))
}
