class Box(val payload: Any?, val any: Any)

fun fromNullable(x: Any?): Int = x as Int
fun fromAny(x: Any): Int = x as Int
fun fromNullableLong(x: Any?): Long = x as Long
fun fromNullableDouble(x: Any?): Double = x as Double
fun fromNullableBoolean(x: Any?): Boolean = x as Boolean
fun fromNullableChar(x: Any?): Char = x as Char
fun fromAnyLong(x: Any): Long = x as Long
fun fromAnyBoolean(x: Any): Boolean = x as Boolean
fun toIntOrNull(x: Any?): Int? = x as Int?
fun toStringCast(x: Any?): String = x as String
fun safeInt(x: Any?): Int? = x as? Int

fun main() {
    val b = Box(5, "s")
    println(b.payload as Int)
    println(b.any as String)
    println(fromNullable(3))
    println(fromAny(4))
    println(fromNullableLong(5L))
    println(fromNullableDouble(1.5))
    println(fromNullableBoolean(true))
    println(fromNullableChar('c'))
    println(fromAnyLong(6L))
    println(fromAnyBoolean(false))
    println(toIntOrNull(null))
    println(toStringCast("t"))
    println(safeInt("x"))
    println(safeInt(7))
    more()
}

class E(val payload: Any?)

fun smart(p: Any?): Int = if (p is Int && (p as Int) > 3) 1 else 0
fun smartProp(e: E): Boolean = e.payload is Int && (e.payload as Int) > 3
fun propCast(e: E): Int = e.payload as Int
fun callCast(x: Any?): Int = id(x) as Int
fun id(x: Any?): Any? = x

fun more() {
    println(smart(5))
    println(smartProp(E(5)))
    println(propCast(E(6)))
    println(callCast(7))
}
