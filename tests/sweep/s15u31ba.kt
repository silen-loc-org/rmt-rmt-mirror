fun h(memo: HashMap<Int, Long>, n: Int): Long = if (n < 2) n.toLong() else memo.getOrPut(n) { h(memo, n - 1) + 3L }

fun main() {
    println(h(HashMap(), 30))
}
