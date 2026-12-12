// Boolean.compareTo on primitives, wrappers and constants (row 15r44f3).
fun cmpBool(x: Boolean, y: Boolean): Int = x.compareTo(y)
fun cmpConst(): Int = true.compareTo(false) + false.compareTo(true) * 10 + true.compareTo(true) * 100
fun nullableCmp(v: Boolean?): Int? = v?.compareTo(false)
fun mapped(xs: List<Boolean?>): List<Int?> = xs.map { it?.compareTo(false) }
fun less(x: Boolean, y: Boolean): Boolean = x < y
fun greater(x: Boolean, y: Boolean): Boolean = x > y
fun branch(x: Boolean, y: Boolean): Int {
    if (x.compareTo(y) < 0) return 1
    return if (x.compareTo(y) >= 0) 2 else 3
}
fun atLeast(x: Boolean): Boolean = x.compareTo(true) >= 0

fun main() {
    println(cmpBool(true, false))
    println(cmpBool(false, true))
    println(cmpBool(true, true))
    println(cmpConst())
    println(nullableCmp(null))
    println(nullableCmp(true))
    println(nullableCmp(false))
    println(mapped(listOf(true, null, false)))
    println(less(false, true))
    println(less(true, false))
    println(greater(true, false))
    println(branch(false, true))
    println(branch(true, false))
    println(atLeast(false))
    println(listOf(true, false).map { it.compareTo(false) })
}
