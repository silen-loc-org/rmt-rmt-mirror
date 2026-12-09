fun check(n: Int) { require(n >= 0) { "negative: $n" }; println("ok $n") }
fun main() { check(1); try { check(-1) } catch (e: IllegalArgumentException) { println(e.message) } }
