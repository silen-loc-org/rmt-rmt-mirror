fun classify(n: Int) = when { n < 0 -> -1; n > 0 -> 1; else -> 0 }
fun main() { println(listOf(-5, 0, 5).map(::classify)) }
