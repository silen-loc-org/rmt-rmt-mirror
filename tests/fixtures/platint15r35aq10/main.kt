fun f(p: String): Boolean = Integer.getInteger(p) in 1..5
fun g(p: String): Int = Integer.getInteger(p) + 1
fun main() { println(f("p")); println(g("p")) }
