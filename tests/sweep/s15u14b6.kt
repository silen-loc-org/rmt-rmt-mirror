fun main() {
    val l = listOf(1, 2)
    val (a, b) = l
    println(a + b)
    val p = Pair("k", 9)
    val x = p.second
    println(x)
    println("${p.second} ${p.first}")
    println(p.first + p.second)
}
