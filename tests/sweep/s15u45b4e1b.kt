fun pick(a: String?): Int {
    val x = a ?: error("missing")
    listOf(1, 2).let { it }
    listOf(1, 2).let { 5 }
    return x.length
}

fun main() {
    println(pick("abc"))
    println(pick("de"))
}
