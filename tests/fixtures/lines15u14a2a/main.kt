data class P(val x: Int, val y: String)
fun main() { val p = P(1, "a"); val q = p.copy(x = 2); println(p); println(q == P(2, "a")); val (a, b) = q; println("$a$b") }
