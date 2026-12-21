@JvmInline
value class V(val x: Int)

class F(val a: V, val b: Int = 0) {
    companion object {
        val k = "k"
        fun make() = F(V(1))
        fun two() = F(V(2), 5)
    }
    fun show() = "${a.x} $b"
}

class E(val a: V, val b: Int) {
    companion object {
        val s: String = "s"
        fun make() = E(V(3), 4)
    }
    fun show() = "${a.x} $b"
}

fun main() {
    println(F.make().show())
    println(F.two().show())
    println(E.make().show())
    println(F.k + E.s)
}
