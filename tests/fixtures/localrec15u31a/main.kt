fun base(n: Int): Long = n.toLong()

fun h(memo: HashMap<Int, Long>, n: Int): Long = if (n < 2) n.toLong() else memo.getOrPut(n) { h(memo, n - 1) }

fun k(memo: HashMap<Int, Long>, n: Int): Long = if (n < 2) n.toLong() else memo.getOrPut(n) { base(n - 1) }

fun main() {
    val memo = HashMap<Int, Long>()
    fun f(n: Int): Long = if (n < 2) n.toLong() else memo.getOrPut(n) { f(n - 1) }
    fun g(n: Int): Long = if (n < 2) n.toLong() else memo.getOrPut(n) { f(1) }
    println(f(60) + g(60) + h(HashMap(), 60) + k(HashMap(), 60))
}
