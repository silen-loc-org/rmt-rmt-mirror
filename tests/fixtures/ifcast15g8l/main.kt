fun ret(items: List<String>, c: Boolean): String = if (c) items[0] else items[1]

fun local(items: List<String>, c: Boolean): Int {
    val s = if (c) items[0] else items[1]
    return s.length
}

fun arg(items: List<String>, c: Boolean) {
    println(if (c) items[0] else items[1])
}

fun main() {
    println(ret(listOf("a", "b"), true))
    println(local(listOf("a", "b"), false))
    arg(listOf("a", "b"), true)
}
