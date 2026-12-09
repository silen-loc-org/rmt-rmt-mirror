fun main() {
    val memo = HashMap<Int, Long>()
    fun f(n: Int): Long = if (n < 2) n.toLong() else memo.getOrPut(n) { f(n - 1) + f(n - 2) }
    println(f(60))
}
