fun main() {
    val memo = HashMap<Int, Long>()
    fun f(n: Int): Long = if (n < 2) n.toLong() else memo.getOrPut(n) { f(1) + 2L }
    println(f(9))
    fun g(n: Int): Int {
        val base = n * 2
        fun h(m: Int): Int = m + base
        return h(3)
    }
    println(g(5))
}
