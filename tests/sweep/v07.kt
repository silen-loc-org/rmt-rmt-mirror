fun describe(x: Int) = when (x) { in 0..9 -> "digit"; in 10..99 -> "two"; !in 100..999 -> "big"; else -> "three" }
fun main() { println(listOf(5, 42, 500, 5000).map { describe(it) }) }
