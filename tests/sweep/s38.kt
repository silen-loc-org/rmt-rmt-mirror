fun fact(n: Int): Long = if (n <= 1) 1 else n * fact(n - 1)
fun main() { println(fact(15)) }
