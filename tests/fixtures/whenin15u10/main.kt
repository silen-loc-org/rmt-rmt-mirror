fun f(x: Int): String = when (x) { 1, 2 -> "low"; in 3..5 -> "mid"; !in 6..9 -> "other"; else -> "high" }

fun main() {
    println(f(2))
    println(f(4))
    println(f(7))
}
