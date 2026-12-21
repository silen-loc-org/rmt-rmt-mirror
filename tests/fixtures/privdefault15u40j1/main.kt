@JvmInline
value class V(val x: Int)

class E private constructor(val a: V, val b: Int = 0) {
    companion object {
        fun make() = E(V(1))
        fun two() = E(V(2), 5)
    }
    fun show() = "${a.x} $b"
}

fun main() {
    println(E.make().show())
    println(E.two().show())
}
