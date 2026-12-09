fun main() { val g = mutableMapOf<Char, Int>(); for (ch in "banana") g[ch] = (g[ch] ?: 0) + 1; println(g) }
