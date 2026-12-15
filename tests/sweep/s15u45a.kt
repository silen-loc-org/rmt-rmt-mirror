fun main() {
    val xs = IntArray(3) { it * 2 }
    val i = 1
    val y = xs.getOrElse(i + 4) { 1 }
    println(y)
    val z = xs.getOrElse(i - 1) { it + 7 }
    println(z)
    val s = listOf("a", "b").getOrElse(i + 3) { "z" }
    println(s)
}
