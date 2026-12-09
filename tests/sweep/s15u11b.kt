fun f(e: Map.Entry<Int, String>) {
    val (k, v) = e
    println("$k=$v")
}

fun g(e: Map.Entry<Int, String>) {
    println(e.key)
}

fun main() {
    f(mapOf(1 to "a").entries.first())
    g(mapOf(1 to "a").entries.first())
}
