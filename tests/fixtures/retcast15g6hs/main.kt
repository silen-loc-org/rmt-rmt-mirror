package p

open class Base(val s: String)
class Sub(s: String) : Base(s)

fun r1(): CharSequence { return "x" }
fun r2(): CharSequence = "x"
fun r3(x: String): Base { return Sub(x) }
fun r4(x: String): Base = Sub(x)
fun r5(x: String): Base {
    val o = Sub(x)
    return o
}
fun r7(x: String): Base = if (x.isEmpty()) object : Base(x) {} else Sub(x)
fun r8(x: String): Base {
    return object : Base(x) {}
}
fun r10(x: String): Any {
    return object : Base(x) {}
}
