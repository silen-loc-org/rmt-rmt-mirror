// An inner class whose primary constructor has only defaults: no `()` constructor, which would need no outer instance
// (derived from kotlinc output: only the `$default` constructor is written).
class Outer(val base: Int) {
    inner class In(val k: Int = 4, val s: String = "z") {
        fun value(): Int = k + base + s.length
    }
}

fun main() {
    val o = Outer(10)
    println(o.In().value())
    println(o.In(1).value())
    println(o.In(2, "abc").value())
}
