fun fill(m: MutableMap<Char, Int>, s: String) { for (c in s) m[c] = (m[c] ?: 0) + 1 }
fun show(m: MutableMap<Char, Int>) { println(m) }
fun main() { val m = mutableMapOf<Char, Int>(); fill(m, "banana"); show(m) }
