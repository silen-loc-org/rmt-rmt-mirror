fun main() {
    val memo = HashMap<Int, Long>()
    fun f(n: Int): Long = if (n < 2) n.toLong() else memo.getOrPut(n) { f(n - 1) + f(n - 2) + 1L }
    println(f(40))
    val m2 = HashMap<Int, Long>()
    fun g(n: Int): Long = if (n < 2) n.toLong() else m2.getOrPut(n) { g(n - 1) * 2 }
    println(g(20))
    val k = 5L
    fun c(n: Int): Long = if (n < 2) k else m2.getOrPut(-n) { c(n - 1) + k }
    println(c(9))
}
