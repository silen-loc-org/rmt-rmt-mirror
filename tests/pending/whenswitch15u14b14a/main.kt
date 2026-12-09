fun pick(n: Int) { println(when { n == 1 -> "a"; n == 2 -> "b"; else -> "c" }) }
fun main() { pick(1); pick(2); pick(3) }
