// Type checks of array operands: `Array<IntArray>` subjects against `Array<*>`, and `Any?` against `IntArray`.
fun nested(items: Array<IntArray>?): String =
    if (items != null && items is Array<*>) "nested:${items.size}" else "none"

fun isArr(items: Array<IntArray>): Boolean = items is Array<*>

fun anyIsIntArray(x: Any?): Boolean = x is IntArray

fun anyIsArray(x: Any?): String = when (x) {
    is IntArray -> "ints:${x.size}"
    is Array<*> -> "objs:${x.size}"
    else -> "other"
}

fun main() {
    val a: Array<IntArray>? = arrayOf(intArrayOf(1, 2), intArrayOf(3))
    println(nested(a))
    println(nested(null))
    println(isArr(arrayOf(intArrayOf(4))))
    println(anyIsIntArray(intArrayOf(5)))
    println(anyIsIntArray("s"))
    println(anyIsArray(intArrayOf(6, 7, 8)))
    println(anyIsArray(arrayOf("x", "y")))
    println(anyIsArray(3))
}
