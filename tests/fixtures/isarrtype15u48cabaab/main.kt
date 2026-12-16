fun h3(items: Array<IntArray>?): Boolean = items != null && items is Array<*>
fun h4(x: Any?): Boolean = x is IntArray
fun h5(x: Any?): Boolean = x is Array<*>
fun h6(items: Array<IntArray>): Boolean = items is Array<*>

fun main() {
    val a: Array<IntArray>? = arrayOf(intArrayOf(1))
    println(h3(a))
    println(h3(null))
    println(h4(intArrayOf(1)))
    println(h4("s"))
    println(h5(a))
    println(h5(1))
    println(h6(arrayOf(intArrayOf(2))))
}
