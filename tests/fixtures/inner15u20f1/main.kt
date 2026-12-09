// A secondary constructor of an inner class with default arguments: its `$default` constructor takes the outer
// instance first and passes it on (`Outer$In(Outer, String, int, DefaultConstructorMarker)`, derived from kotlinc output).
class Outer(val base: Int) {
    inner class In(val k: Int) {
        constructor(a: String = "abc") : this(a.length * 7)
        fun value(): Int = k + base
    }
}

fun main() {
    val o = Outer(10)
    println(o.In(3).value())
    println(o.In().value())
    println(o.In("xy").value())
}
