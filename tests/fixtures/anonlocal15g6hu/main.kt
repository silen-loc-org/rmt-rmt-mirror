package p

open class Base(val s: String)
class Sub(s: String) : Base(s)

fun r6(x: String): Base {
    val o = object : Base(x) {}
    return o
}
fun r9(x: String): Any {
    val o = object : Base(x) {}
    return o
}
