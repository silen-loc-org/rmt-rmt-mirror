fun h(items: Array<IntArray>?) = items?.isArrayOf<IntArray>()

fun g(items: Array<String>?) = items?.isArrayOf<String>()

fun k(s: String?): Boolean? = s?.let { it is String }

fun w(list: List<Int>?): Boolean = list != null && list is ArrayList<*>

fun main() {
    println(h(arrayOf(intArrayOf(1))))
    println(h(null))
    println(h(arrayOf(intArrayOf(2), intArrayOf(3))))
    println(g(arrayOf("a")))
    println(g(null))
    println(k("x"))
    println(k(null))
    println(w(arrayListOf(1)))
    println(w(null))
    println(w(listOf(1)))
}
