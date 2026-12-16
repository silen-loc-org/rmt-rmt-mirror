fun firstShort(values: List<String>): CharSequence {
    val n: CharSequence = values.firstOrNull { it.isEmpty() || it.length == 1 }!!
    return n
}

fun firstLong(values: List<String>): Int {
    val n = values.firstOrNull { it.isEmpty() || it.length > 2 } ?: "none"
    return n.length
}

fun main() {
    println(firstShort(listOf("q")))
    println(firstShort(listOf("", "ab", "c")))
    println(firstLong(listOf("ab", "abc")))
    println(firstLong(listOf("", "x")))
    val n: CharSequence = listOf("q").firstOrNull { it.isEmpty() || it.length == 1 }!!
    println(n.length)
}
