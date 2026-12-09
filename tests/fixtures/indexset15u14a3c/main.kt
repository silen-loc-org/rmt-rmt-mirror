fun count(s: String): Map<Char, Int> { val g = mutableMapOf<Char, Int>(); for (ch in s) g[ch] = (g[ch] ?: 0) + 1; return g }
fun fill(s: String): MutableMap<Char, Int> { val g = mutableMapOf<Char, Int>(); for (ch in s) g[ch] = 1; return g }
fun show(s: String) { for (ch in s) println(ch) }
fun main() { println(count("banana")); println(fill("ab")); show("xy") }
