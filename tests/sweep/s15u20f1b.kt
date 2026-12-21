// Sweep of row 15u20f1b: a default value of an inner class's secondary constructor reads the outer instance,
// and a delegation argument and a body read it too.
class Outer(val base: String, val scale: Int) {
    inner class In(val a: String, val n: Int) {
        constructor(a: String = base.toString()) : this(a, a.length * 2)

        constructor(n: Int, b: String = base) : this(b, n * scale)

        constructor(f: Double, g: Long = scale.toLong()) : this("f$f", (f * g).toInt()) {
            println("body $base $scale")
        }

        fun show(): String = "$a/$n/${base.length}"
    }
}

fun main() {
    val o = Outer("hello", 3)
    println(o.In().show())
    println(o.In("xy", 1).show())
    println(o.In(7).show())
    println(o.In(2.5).show())
    println(o.In(2.0, 4L).show())
}
