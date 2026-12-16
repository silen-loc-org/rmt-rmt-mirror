fun main() {
    val n: CharSequence = listOf("q").firstOrNull { it.isEmpty() || it.length == 1 }!!
    println(n.length)
}
