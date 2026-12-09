private fun ii(i: Int): Int = i + 1

fun Int.twice(): Int = this * 2

fun main() {
    val a = Array(3, ::ii)
    println(a[2])
    val b = Array(3, Int::twice)
    println(b.joinToString())
}
