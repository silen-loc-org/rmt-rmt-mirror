fun pick(a: String?): Int {
    val x = a ?: error("missing")
    listOf(1, 2).let { it }
    return x.length
}

fun pick2(a: String?): Int {
    val x = a ?: error("missing")
    listOf(1, 2).map { it * 2 }
    return x.length
}

fun main() {
    println(pick("abc"))
    println(pick2("de"))
}
