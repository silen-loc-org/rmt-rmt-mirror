class Box(private val k: Int) {
    fun scaled(xs: List<Int>): List<Int> {
        fun f(x: Int): Int = x * k
        return xs.map { f(it) }
    }

    fun shifted(xs: List<Int>): List<Int> {
        val base = 1
        fun g(x: Int): Int = x + k + base
        val out = ArrayList<Int>()
        xs.forEach { out.add(g(it)) }
        return out
    }
}

fun main() {
    println(Box(3).scaled(listOf(1, 2)))
    println(Box(3).shifted(listOf(1, 2)))
}
