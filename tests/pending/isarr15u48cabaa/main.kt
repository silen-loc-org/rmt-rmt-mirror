fun h(items: Array<IntArray>?) = items?.isArrayOf<IntArray>()

fun main() {
    println(h(arrayOf(intArrayOf(1))))
    println(h(null))
}
