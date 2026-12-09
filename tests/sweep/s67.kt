class Grid { private val d = IntArray(4); operator fun get(i: Int) = d[i]; operator fun set(i: Int, v: Int) { d[i] = v } }
fun main() { val g = Grid(); g[2] = 7; println(g[2] + g[0]) }
