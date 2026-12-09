// Boxed Java Integer and Long values from java.lang: null checks, comparisons, and arithmetic.
fun boxedInt(s: String): Int? = Integer.getInteger(s)

fun sumDefined(a: Int?, b: Int?): Int {
    if (a == null || b == null) return -1
    return a + b
}

fun main() {
    val x: Int? = Integer.getInteger("rmt.sweep.absent.int")
    println(x == null)
    println(x)
    val y = boxedInt("rmt.sweep.absent.2")
    println(y == null)
    println(sumDefined(x, 5))
    println(sumDefined(2, 5))
    val big: Long? = java.lang.Long.valueOf(40L)
    println(big != null && big == 40L)
    val p: Int = Integer.valueOf(7)
    println(p * 6)
    val list: List<Int> = listOf(Integer.valueOf(1), Integer.valueOf(9))
    println(list.sum())
    println(list.first() == list.first())
    println(list.maxOf { it })
    val maybe = Integer.getInteger("rmt.sweep.absent.3") ?: Integer.valueOf(11)
    println(maybe + 1)
    val arr = arrayOfNulls<Int>(2)
    arr[0] = Integer.valueOf(3)
    println(arr[1] == null)
    println(arr[0]?.toInt())
    val fromProp: Int? = Integer.getInteger("rmt.sweep.absent.4")
    if (fromProp == null) println("no prop") else println(fromProp + 1)
}
