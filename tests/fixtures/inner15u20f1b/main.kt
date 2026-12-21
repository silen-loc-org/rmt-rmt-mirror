class Outer(val base: String, val scale: Int) {
    inner class In(val a: String, val n: Int) {
        constructor(a: String = base.toString()) : this(a, a.length * 2)

        constructor(n: Int, b: String = base) : this(b, n * scale)
    }
}

fun main() {
    val o = Outer("hello", 3)
    println(o.In().n)
    println(o.In("xy", 1).n)
    println(o.In(7).a)
    println(o.In(7).n)
}
