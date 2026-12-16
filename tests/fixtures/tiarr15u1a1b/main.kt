inline fun ti2(i: Int): Int = i * 2 + 1

fun main() {
    val a = Array(3, ::ti2)
    println(a.joinToString())
}
