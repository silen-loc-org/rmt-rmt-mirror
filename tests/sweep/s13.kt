fun g(n: Int): Int = try { if (n > 0) n else throw RuntimeException() } catch (e: RuntimeException) { -1 }
fun main() { println(g(3)); println(g(-3)) }
